//! The routes of the virtual views (PLAN.md 11.3, step 4). The only place where a view is checked and confirmed:
//! `PUT knowledge` keeps the stored views, and an upload is never confirmed.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::response::IntoResponse;
use dbsc_core::{KnowledgeModel, ViewColumn, ViewInfo};
use dbsc_knowledge::views::{self, MAX_COLUMNS, MAX_STORED_VIEWS};
use serde::Deserialize;
use serde_json::json;

use crate::ask::{self, Target};
use crate::connection::{self, no_connection};
use crate::http::{Body, Fail, Owned, Reply, bad_request};
use crate::workspaces::WorkspaceSettings;
use crate::{App, Shared, sources};

/// What a person says about a view. Everything else of a stored view comes from the check.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct ViewInput {
    version: i64,
    meaning: String,
    sql: String,
    notes: Vec<String>,
    /// Only the meanings are read, by column name.
    columns: Vec<ViewColumn>,
    confirmed: bool,
}

#[derive(Deserialize)]
pub(crate) struct Version {
    version: i64,
}

fn invalid(reason: impl Into<String>) -> Fail {
    Fail::unprocessable("VIEW_INVALID", reason)
}

fn stale() -> Fail {
    Fail::conflict("STALE", "Someone saved a newer version. Reload and try again.")
}

/// Why each confirmed view that no question can use is not: the guard and the names only, nothing is run. Empty
/// before a database is connected and its schema read.
pub(crate) fn problems(app: &App, wid: i64, doc: &KnowledgeModel) -> Result<BTreeMap<String, String>, Fail> {
    if !doc.views.iter().any(|view| view.confirmed) || !sources::has_catalog(app, wid)? {
        return Ok(BTreeMap::new());
    }
    let Some(database) = connection::database_of(app, wid)? else { return Ok(BTreeMap::new()) };
    let catalog = sources::catalog(app, wid)?;
    let allowed = ask::allowed_objects(app, wid, doc, &catalog)?;
    Ok(views::usable(doc, &catalog, |sql| database.guard(sql, &allowed)).1)
}

/// The check of PLAN.md 11.3, step 4; the first failure is the answer. `view` comes with the request's columns and
/// leaves with those of the result, under their meanings, and with what the guard printed.
async fn check(target: &Target<'_>, view: &mut ViewInfo) -> Result<(), Fail> {
    let names = KnowledgeModel { tables: target.catalog.tables.clone(), views: target.doc.views.clone(), ..Default::default() };
    let sql = view.sql.trim();
    view.sql = sql.strip_suffix(';').unwrap_or(sql).trim_end().to_string();
    let said = std::mem::take(&mut view.columns);
    if let Some(problem) = views::definition_problem(&names, view) {
        return Err(invalid(problem));
    }
    // Alone first: it proves the SQL is one query and cannot close the bracket of the wrapped text early.
    if let Err(rejection) = target.database.guard(&view.sql, &target.allowed()?) {
        target.log_refused(&view.sql, &rejection.reason)?;
        return Err(invalid(rejection.reason));
    }
    let (checked, columns) = target.check_run(&views::wrap(&view.name, &view.sql)).await?.map_err(invalid)?;
    view.checked = checked;
    view.columns = columns
        .into_iter()
        .map(|column| {
            let meaning = said.iter().find(|c| c.name == column.name).map(|c| c.meaning.clone()).unwrap_or_default();
            ViewColumn { name: column.name, type_name: column.type_name, meaning }
        })
        .collect();
    if !(1..=MAX_COLUMNS).contains(&view.columns.len()) {
        return Err(invalid(format!("A view needs 1 to {MAX_COLUMNS} columns.")));
    }
    views::definition_problem(&names, view).map_or(Ok(()), |problem| Err(invalid(problem)))
}

/// A new or changed view: checked every time, and confirmed only when the check is good and the request asks for it.
pub(crate) async fn save_view(
    State(app): State<Shared>,
    Owned { user, wid, session }: Owned,
    Path((_, name)): Path<(String, String)>,
    Body(input): Body<ViewInput>,
) -> Reply {
    // Taken before the connection is loaded: no delete runs beside what follows.
    let claim = app.busy.claim(user, wid).ok_or_else(ask::user_is_busy)?;
    let (database, secret) = connection::open(&app, wid)?.ok_or_else(no_connection)?;
    let catalog = sources::catalog(&app, wid)?;
    let (version, mut doc) = sources::load(&app, wid)?;
    if input.version != version {
        return Err(stale());
    }
    let at = doc.views.iter().position(|v| v.name == name);
    if at.is_none() && doc.views.len() >= MAX_STORED_VIEWS {
        return Err(invalid(format!("At most {MAX_STORED_VIEWS} views are kept. Delete one first.")));
    }
    let mut view = ViewInfo {
        name,
        meaning: input.meaning,
        sql: input.sql,
        columns: input.columns,
        notes: input.notes,
        confirmed: false,
        origin: "user".into(),
        checked: String::new(),
    };
    // One row is enough to read the columns; the time limit is the workspace's.
    let settings = WorkspaceSettings { max_rows: 1, ..WorkspaceSettings::load(&app.store.connect()?, wid)? };
    claim.in_database();
    let secret = Some(secret);
    let target = Target { app: &app, user, session, wid, database, secret, doc: &doc, catalog: &catalog, settings };
    check(&target, &mut view).await?;
    view.confirmed = input.confirmed;
    match at {
        Some(at) => doc.views[at] = view.clone(),
        None => doc.views.push(view.clone()),
    }
    let version = sources::save(&app, wid, version, &doc, 0)?.ok_or_else(stale)?;
    Ok(Json(json!({ "version": version, "view": view })).into_response())
}

pub(crate) async fn delete_view(
    State(app): State<Shared>,
    Owned { wid, .. }: Owned,
    Path((_, name)): Path<(String, String)>,
    query: Result<Query<Version>, QueryRejection>,
) -> Reply {
    let Query(Version { version: expected }) = query.map_err(|_| bad_request())?;
    let (version, mut doc) = sources::load(&app, wid)?;
    if expected != version {
        return Err(stale());
    }
    let stored = doc.views.len();
    doc.views.retain(|v| v.name != name);
    if doc.views.len() == stored {
        return Err(Fail::not_found());
    }
    let version = sources::save(&app, wid, version, &doc, 0)?.ok_or_else(stale)?;
    Ok(Json(json!({ "version": version })).into_response())
}
