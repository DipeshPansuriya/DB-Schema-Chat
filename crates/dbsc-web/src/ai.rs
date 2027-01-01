//! `/ai`: the built-in models and how they run. The logic is `dbsc_ai`'s. Reading is for everyone signed in;
//! choosing, downloading and changing are the owner's (ADR 0004, N1). The cloud part of `GET /ai` is `cloud.rs`'s.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use dbsc_core::AiOptions;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ask::{engine_fail, for_account};
use crate::http::{Body, Fail, Owner, Reply, User, is_owner, parse};
use crate::{Shared, cloud};

fn store_failed<T>(_: T) -> Fail {
    Fail::Internal("AI settings")
}

pub(crate) async fn status(State(app): State<Shared>, User(user): User) -> Reply {
    let owner = is_owner(&app, user.user)?;
    let found = app.ai.status().await.map_err(|error| for_account(error, owner))?;
    let unusable = found.engine.state != "running" || found.selected.is_none();
    let mut status = serde_json::to_value(found)?;
    if let Some(away) = app.model_away().filter(|_| unusable) {
        status["engine"]["message"] = away.into();
    }
    // A visitor of a public installation learns nothing about the machine behind it.
    if app.public_host.is_some() && !owner {
        status["engine"]["version"] = Value::Null;
        status["machine"] = Value::Null;
    }
    status["cloud"] = cloud::view(&app, owner)?;
    Ok(Json(status).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SelectedModel {
    model_id: Option<String>,
}

pub(crate) async fn select(State(app): State<Shared>, _: Owner, Body(body): Body<SelectedModel>) -> Reply {
    if !app.ai.select(body.model_id.as_deref().unwrap_or_default()).await? {
        return Err(Fail::unprocessable("MODEL_NOT_READY", format!("That model is not ready on {}.", app.place())));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(crate) async fn download(State(app): State<Shared>, _: Owner, Path(id): Path<String>) -> Reply {
    match app.ai.download(&id).await? {
        Some(problem) => Err(Fail::unprocessable("CANNOT_DOWNLOAD", problem)),
        None => Ok(StatusCode::ACCEPTED.into_response()),
    }
}

pub(crate) async fn stop(State(app): State<Shared>, _: Owner, Path(id): Path<String>) -> Reply {
    if app.ai.remote() {
        return Err(Fail::unprocessable("CANNOT_DOWNLOAD", dbsc_ai::OTHERS_ADD_MODELS));
    }
    app.ai.stop(&id);
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(crate) async fn load(State(app): State<Shared>, User(user): User) -> Reply {
    let owner = is_owner(&app, user.user)?;
    let model = app.ai.require().await.map_err(|error| engine_fail(&app, error, owner))?;
    // In public mode any account may call this: a model that is loaded is not loaded, and so kept, again.
    let loaded = match app.public_host {
        Some(_) => app.engine.status().await.map_err(|error| engine_fail(&app, error, owner))?.loaded_model,
        None => None,
    };
    if loaded.as_deref() != Some(model.ollama.tag.as_str()) {
        app.ai.warm(model);
    }
    Ok(StatusCode::ACCEPTED.into_response())
}

pub(crate) async fn options(State(app): State<Shared>, User(user): User) -> Reply {
    let options = app.ai_settings.options().map_err(store_failed)?;
    // `canChange` only tells the screen what to offer; `Owner` is what refuses.
    let can_change = is_owner(&app, user.user)?;
    let defaults = app.ai_settings.bounded(AiOptions::default());
    Ok(Json(json!({ "options": options, "defaults": defaults, "canChange": can_change })).into_response())
}

pub(crate) async fn save_options(State(app): State<Shared>, _: Owner, Body(mut body): Body<Value>) -> Reply {
    // A null time is a value that cannot be used (400 INVALID), not a malformed request.
    if body.get("keepAlive").is_some_and(Value::is_null) {
        body["keepAlive"] = "".into();
    }
    let options: AiOptions = parse(body)?;
    let public = app.public_host.is_some();
    if let Some(problem) = options.problem().or_else(|| options.public_problem().filter(|_| public)) {
        return Err(Fail::invalid(problem));
    }
    app.ai_settings.save(&options).map_err(store_failed)?;
    Ok(Json(options).into_response())
}
