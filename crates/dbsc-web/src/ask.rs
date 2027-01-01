//! The question flow: knowledge, then the model, then its views in front, then the guard, then the database. A
//! question marked correct takes its stored SQL in place of the model's.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use axum::Json;
use axum::extract::State;
use axum::response::IntoResponse;
use dbsc_ai::{ShortReply, parse_json_reply, parse_sql_block};
use dbsc_core::rusqlite::types::Value;
use dbsc_core::rusqlite::{OptionalExtension, TransactionBehavior};
use dbsc_core::{
    AllowedObjects, CloudModelEntry, CloudProvider, ConnectionSecret, KnowledgeModel, LlmError, LlmRequest, LlmUsage, ModelEntry,
    QueryColumn, QueryLimits, ReadTable, ReplyProfile, SendTables, Store, TargetDatabase, TargetDbError, ViewInfo,
};
use dbsc_knowledge::choices::needs_today;
use dbsc_knowledge::{error_for_model, prompts, schema_prompt, typed_literal_hint, views};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

use crate::connection::{self, no_connection};
use crate::history::{self, Attempt};
use crate::http::{Body, Fail, Owned, Reply, is_owner, still_signed_in};
use crate::workspaces::WorkspaceSettings;
use crate::{App, Shared, caps, cloud, examples, sources};

/// UTF-16 units of the earlier SQL sent with a follow-up.
const EARLIER_SQL: usize = 1000;
/// UTF-16 units of a reply that could not be used, shown with the failure and not stored.
const SHOWN_REPLY: usize = 500;
const CUT_OFF: &str = "The model did not give a usable answer: it ran to the length limit. Ask a shorter or more specific \
                       question, or choose the other model.";
const UNREADABLE: &str = "The model did not give a usable answer. Try again or choose the other model.";
const MAX_QUESTION: usize = 2000;
/// Asked by the app, not by a model, when a question matches no table (PLAN.md 11.3, step 2).
const ABOUT: &str = "What is this about?";
/// The status of an answer, and the verdict in the log, of SQL that was checked and could not be run: no connection.
const NOT_RUN: &str = "not_run";
/// The `model` of an answer that came from a saved query.
const SAVED: &str = "saved";
const AS_SAVED: &str = "The query is exactly as saved. Nothing in it was updated for today.";
const NO_LONGER: &str = "A saved query for this question no longer works.";
const TITLE: usize = 80;
/// How the check starts its refusal of a `LIMIT`, and what a repair for SQL Server is then told.
const LIMIT_REFUSED: &str = "Not allowed in a query: LIMIT";
const WRITE_TOP: &str = "SQL Server has no LIMIT. Write SELECT TOP (10) ... , not LIMIT 10.\n";
/// Database runs at once in the whole app (ADR 0004, M2).
const DATABASE_RUNS: usize = 4;

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[derive(Default)]
pub(crate) struct AskInput {
    conversation_id: Option<i64>,
    question: Option<String>,
    reply_to: Option<i64>,
    /// Sent only when the screen said the question goes to the cloud: the notice it showed, the model it named and
    /// whether it said that sample values go too.
    notice: Option<String>,
    cloud_model: Option<String>,
    cloud_values: Option<bool>,
    /// The tables the person picked, as "schema.table": 1 to `schema_prompt::MAX_PICKED` of them.
    tables: Option<Vec<String>>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct RunInput {
    message_id: i64,
    sql: Option<String>,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct AskResponse {
    conversation_id: i64,
    message_id: i64,
    status: &'static str,
    sql: String,
    /// The checker's printed text of `sql`, of an answer that ran or is not run: what a person can run elsewhere. `sql`
    /// is the model's own text, which the database may refuse where this one runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    checked_sql: Option<String>,
    explanation: String,
    assumptions: Vec<String>,
    question: String,
    options: Vec<String>,
    columns: Vec<QueryColumn>,
    rows: Vec<Vec<Option<String>>>,
    truncated: bool,
    ms: u64,
    model: String,
    reason: String,
    repairs: i32,
    details: Option<AskDetails>,
    /// The start of a reply that could not be used. Never stored, and outside `details`.
    #[serde(skip_serializing_if = "Option::is_none")]
    model_reply: Option<String>,
}

/// What was sent and how long it took. `None` where the engine reports nothing.
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct AskDetails {
    prompt_chars: usize,
    table_count: usize,
    tables: Vec<String>,
    /// The views sent.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    views: Vec<String>,
    /// The model's own SQL, when a view was added in front of it: what a follow-up is told.
    #[serde(skip_serializing_if = "Option::is_none")]
    model_sql: Option<String>,
    model_calls: u32,
    model_ms: u64,
    db_ms: Option<u64>,
    prompt_tokens: Option<i64>,
    output_tokens: Option<i64>,
    load_ms: Option<i64>,
    prompt_ms: Option<i64>,
    output_ms: Option<i64>,
    /// As a cloud provider reports it.
    #[serde(skip_serializing_if = "Option::is_none")]
    cost_micro_usd: Option<i64>,
}

impl AskDetails {
    fn add(&mut self, usage: LlmUsage) {
        let sum = |total: &mut Option<i64>, more: Option<i64>| {
            if let Some(more) = more {
                *total = Some(total.unwrap_or(0).saturating_add(more));
            }
        };
        sum(&mut self.prompt_tokens, usage.prompt_tokens);
        sum(&mut self.output_tokens, usage.output_tokens);
        sum(&mut self.load_ms, usage.load_ms);
        sum(&mut self.prompt_ms, usage.prompt_ms);
        sum(&mut self.output_ms, usage.output_ms);
        sum(&mut self.cost_micro_usd, usage.cost_micro_usd);
    }
}

/// A question that is running.
struct Live {
    workspace: i64,
    started: Instant,
    /// In line for the model.
    waiting: AtomicBool,
    typical_seconds: AtomicU64,
    in_database: AtomicBool,
    chars: AtomicUsize,
    attempt: AtomicU32,
}

/// One running question or run per user; in the whole app one question at the model on this computer, one at a cloud
/// model and a few database runs. A user
/// whose statement still works, also after the request went away, gets no other.
pub(crate) struct Busy {
    users: Mutex<HashMap<i64, Arc<Live>>>,
    database: Arc<Semaphore>,
    /// The users whose statement has not ended.
    statements: Arc<Mutex<HashSet<i64>>>,
    /// Fair: first come, first served. A request that goes away leaves the line.
    model: Semaphore,
    /// The cloud model's own line: waiting on a provider never holds the place of the model on this computer.
    cloud: Semaphore,
}

impl Default for Busy {
    fn default() -> Self {
        Self {
            users: Mutex::default(),
            database: Arc::new(Semaphore::new(DATABASE_RUNS)),
            statements: Arc::default(),
            model: Semaphore::new(1),
            cloud: Semaphore::new(1),
        }
    }
}

impl Busy {
    fn lock(&self) -> MutexGuard<'_, HashMap<i64, Arc<Live>>> {
        self.users.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `None` while the user's previous question or run goes on. Dropping the claim, also on a cancelled request, frees the user.
    pub(crate) fn claim(&self, user: i64, workspace: i64) -> Option<Claim<'_>> {
        let mut running = self.lock();
        if running.contains_key(&user) {
            return None;
        }
        let live = Arc::new(Live {
            workspace,
            started: Instant::now(),
            waiting: AtomicBool::new(false),
            typical_seconds: AtomicU64::new(0),
            in_database: AtomicBool::new(false),
            chars: AtomicUsize::new(0),
            attempt: AtomicU32::new(1),
        });
        running.insert(user, live.clone());
        Some(Claim { busy: self, user, live })
    }

    /// A statement of this user still works on the database, also one whose request has gone.
    pub(crate) fn still_runs(&self, user: i64) -> bool {
        self.statements.lock().unwrap_or_else(PoisonError::into_inner).contains(&user)
    }

    /// `None` while the user's earlier statement still works. Kept with the run place, and so as long as it.
    fn statement_of(&self, user: i64) -> Option<RunningStatement> {
        let users = self.statements.clone();
        let new = users.lock().unwrap_or_else(PoisonError::into_inner).insert(user);
        new.then(|| RunningStatement { users, user })
    }
}

struct RunningStatement {
    users: Arc<Mutex<HashSet<i64>>>,
    user: i64,
}

impl Drop for RunningStatement {
    fn drop(&mut self) {
        self.users.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.user);
    }
}

pub(crate) fn user_is_busy() -> Fail {
    Fail::conflict("BUSY", "Wait for the previous question to finish.")
}

pub(crate) struct Claim<'a> {
    busy: &'a Busy,
    user: i64,
    live: Arc<Live>,
}

impl Claim<'_> {
    /// Progress then says that the database works.
    pub(crate) fn in_database(&self) {
        self.live.in_database.store(true, Relaxed);
    }
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        self.busy.lock().remove(&self.user);
    }
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Progress {
    running: bool,
    stage: &'static str,
    chars: usize,
    seconds: u64,
    attempt: u32,
    typical_seconds: u64,
}

pub(crate) async fn progress(State(app): State<Shared>, Owned { user, wid, .. }: Owned) -> Reply {
    let progress = match app.busy.lock().get(&user).filter(|live| live.workspace == wid) {
        Some(live) => Progress {
            running: true,
            stage: match (live.in_database.load(Relaxed), live.waiting.load(Relaxed)) {
                (true, _) => "database",
                (_, true) => "waiting",
                _ => "model",
            },
            chars: live.chars.load(Relaxed),
            seconds: live.started.elapsed().as_secs(),
            attempt: live.attempt.load(Relaxed),
            typical_seconds: live.typical_seconds.load(Relaxed),
        },
        None => Progress::default(),
    };
    Ok(Json(progress).into_response())
}

/// How long an answer of `model` usually takes: the middle one of its last 10, over all workspaces, of which only the
/// duration is read. 0 with fewer than 3.
fn typical_seconds(app: &App, model: &str) -> Result<u64, Fail> {
    let db = app.store.connect()?;
    let mut query = db.prepare(
        "SELECT json_extract(details_json, '$.modelMs') + COALESCE(json_extract(details_json, '$.dbMs'), 0) FROM messages
         WHERE model=?1 AND status IN ('answered', 'not_run') AND json_extract(details_json, '$.modelMs') IS NOT NULL
         ORDER BY id DESC LIMIT 10",
    )?;
    let mut took = query.query_map([model], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?;
    took.sort_unstable();
    let middle = took.get(took.len() / 2).filter(|_| took.len() >= 3);
    Ok(middle.map_or(0, |&ms| u64::try_from(ms).unwrap_or(0).div_ceil(1000)))
}

/// Question and SQL of the last turn of the conversation that has SQL: the model's own where a view was added to it, so
/// that no view's SQL goes to the model.
/// For a cloud model, only a turn that the same provider answered: nothing asked or written here, and no saved or
/// hand-made SQL, leaves later (ADR 0002, rule 13).
fn last_query(app: &App, cid: i64, to: Option<CloudProvider>, but: Option<&str>) -> Result<Option<(String, String)>, Fail> {
    let found: Option<(Option<String>, String, Option<String>)> = app
        .store
        .connect()?
        .query_row(
            "SELECT question, COALESCE(json_extract(details_json, '$.modelSql'), sql), model FROM messages
             WHERE conversation_id=?1 AND sql<>'' AND (?2 IS NULL OR question IS NOT ?2) ORDER BY id DESC LIMIT 1",
            (cid, but),
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    Ok(found.filter(|(_, _, model)| may_go(model.as_deref(), to)).map(|(question, sql, _)| (question.unwrap_or_default(), sql)))
}

/// Whether text of an earlier turn, stored with `model`, may go along to `to`: everything stays on this computer, and a
/// provider gets only the turns that went to it.
fn may_go(model: Option<&str>, to: Option<CloudProvider>) -> bool {
    to.is_none_or(|to| model.and_then(|m| m.split_once(':')).is_some_and(|(by, _)| by == to.id()))
}

struct Turn {
    question: String,
    status: String,
    model: String,
}

/// Every turn of the conversation, oldest first.
fn turns(app: &App, cid: i64) -> Result<Vec<Turn>, Fail> {
    let db = app.store.connect()?;
    let mut query = db.prepare("SELECT question, status, model FROM messages WHERE conversation_id=?1 ORDER BY id")?;
    let row = |r: &dbsc_core::rusqlite::Row| {
        let text = |column| r.get::<_, Option<String>>(column).map(Option::unwrap_or_default);
        Ok(Turn { question: text(0)?, status: text(1)?, model: text(2)? })
    };
    Ok(query.query_map([cid], row)?.collect::<Result<_, _>>()?)
}

/// `asked_back` is the question the app answered with a question of its own; `question` is then the choice made.
fn user_message(earlier: Option<&(String, String)>, asked_back: Option<&str>, question: &str) -> String {
    let mut text = String::new();
    // A date nobody asked about ends up as a filter (PLAN.md 11.3, step 1b, A1).
    if needs_today(question) || asked_back.is_some_and(needs_today) || earlier.is_some_and(|(asked, _)| needs_today(asked)) {
        text = format!("Today is {}.\n", chrono::Local::now().format("%Y-%m-%d"));
    }
    if let Some((asked, sql)) = earlier {
        text += &format!("Earlier question: {asked}\nEarlier SQL: {}\n", cut(sql, EARLIER_SQL));
    }
    match asked_back {
        Some(first) => text + &format!("Question: {first}\nThe user chose: {question}"),
        None => text + &format!("Question: {question}"),
    }
}

/// A table with a \"Do not use\" column is read through a sub-query, which has no key: PostgreSQL then wants every
/// selected column in GROUP BY (ADR 0004, M3 b). Names no column.
fn grouping_hint(error: &TargetDbError, read: &[ReadTable], allowed: &AllowedObjects) -> &'static str {
    let offered = |table: &ReadTable| {
        let name = format!("{}.{}", table.schema, table.name);
        allowed.columns.as_ref().and_then(|all| all.get(&name)).map_or(0, Vec::len)
    };
    if error.code == "42803" && read.iter().any(|table| offered(table) < table.columns.len()) {
        ". Write every selected column in GROUP BY; grouping by the key alone does not work for this table."
    } else {
        ""
    }
}

fn utf16(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Up to `limit` UTF-16 units, without cutting a character.
fn cut(text: &str, limit: usize) -> &str {
    let mut units = 0;
    let end = text.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > limit
    });
    &text[..end.map_or(text.len(), |(at, _)| at)]
}

/// What came of asking the model, with the second try for an unreadable reply.
struct Generated {
    /// `Err` is why the reply cannot be used, with its text.
    answer: Result<ShortReply, (&'static str, String)>,
    calls: u32,
    usage: Vec<LlmUsage>,
}

/// Where a workspace's questions go: the cloud only while the cloud is on and the workspace's owner has set
/// `localOnly` to false. `None` is this computer. The gate in `cloud.rs` reads both again before each call.
fn source(app: &App, settings: &WorkspaceSettings) -> Result<Option<CloudModelEntry>, Fail> {
    Ok(if settings.local_only { None } else { cloud::model(app)? })
}

/// The model of one question, fixed once: there is no fallback from one source to another.
struct Answerer {
    /// As stored with the answer and written in the log.
    name: String,
    profile: ReplyProfile,
    send_tables: SendTables,
    send_views: bool,
    by: By,
}

enum By {
    Local(&'static ModelEntry),
    Cloud(CloudModelEntry),
}

/// The engine on this computer is not asked for a question that goes to the cloud.
async fn answerer(app: &App, cloud: Option<CloudModelEntry>) -> Result<Answerer, LlmError> {
    Ok(match cloud {
        Some(entry) => Answerer {
            name: format!("{}:{}", entry.provider.id(), entry.model),
            profile: entry.profile,
            send_tables: entry.send_tables,
            send_views: entry.send_views,
            by: By::Cloud(entry),
        },
        None => {
            let model = app.ai.require().await?;
            Answerer {
                name: model.ollama.tag.clone(),
                profile: model.profile,
                send_tables: model.send_tables,
                send_views: model.send_views,
                by: By::Local(model),
            }
        }
    })
}

/// Only the first account can change the AI settings, the key and the cloud: another is told whom to ask, not to
/// change them. The words on the left are those of `dbsc_ai` and of `cloud.rs`.
pub(crate) fn told(said: &str, owner: bool) -> String {
    const ASK: &str = "Ask the person who installed the app to";
    const LIGHT: &str = "Close other programs or choose the Light model";
    if owner {
        return said.into();
    }
    said.replace("Raise the AI time limit in Settings, Advanced", &format!("{ASK} raise the AI time limit"))
        .replace("Raise the longest answer in Settings, Advanced", &format!("{ASK} raise the longest answer"))
        .replace("Raise Context size in Settings, Advanced", &format!("{ASK} raise Context size"))
        .replace(LIGHT, "Close other programs or ask the person who installed the app to choose the Light model")
        .replace(", or choose the Light model", " or choose the Light model")
        .replace("Type it again in AI setup.", &format!("{ASK} type it again."))
        .replace("Type it again.", &format!("{ASK} type it again."))
        .replace("no credit left.", &format!("no credit left. {ASK} add some."))
        .replace("Check the account.", &format!("{ASK} check the account."))
        .replace("Choose another in AI setup.", &format!("{ASK} choose another."))
        .replace("Choose another.", &format!("{ASK} choose another."))
        .replace("Turn it on again to go on.", &format!("{ASK} turn it on again."))
}

pub(crate) fn for_account(error: LlmError, owner: bool) -> LlmError {
    match error {
        LlmError::Failed(said) => LlmError::Failed(told(&said, owner)),
        other => other,
    }
}

/// `for_account` as the answer of a request. Where the person cannot start or add a model, and in public mode cannot
/// act on advice about the machine either, they read what still works instead.
pub(crate) fn engine_fail(app: &App, error: LlmError, owner: bool) -> Fail {
    let missing = matches!(error, LlmError::EngineNotRunning | LlmError::NoModel);
    let mut fail = Fail::from(for_account(error, owner));
    if let (Some(away), Fail::Api(_, _, message)) = (app.model_away(), &mut fail) {
        let visitor = app.public_host.is_some() && !owner;
        let machine = ["Close other programs", "The AI engine returned HTTP", "connection to the AI engine broke"];
        if missing || (visitor && machine.iter().any(|said| message.contains(said))) {
            *message = away.into();
        } else if visitor && message.contains("did not finish within") {
            *message = "The AI did not finish in time. Ask a shorter question, or try again later.".into();
        }
    }
    fail
}

/// An unreadable reply is asked again with one more line. A reply cut at the length limit is not: at temperature 0 it
/// would come out the same.
async fn generate(app: &Shared, model: &Answerer, asker: &cloud::Asker<'_>, request: &LlmRequest) -> Result<Generated, Fail> {
    let (schema, again) = match model.profile {
        ReplyProfile::SqlBlock => (None, "Reply with the SQL block only."),
        ReplyProfile::Json => (Some(prompts::answer_schema()), "Reply with the JSON object only."),
    };
    let mut request = request.clone();
    let mut usage = Vec::new();
    let mut calls = 0;
    loop {
        calls += 1;
        let result = match &model.by {
            By::Local(local) => match app.engine.generate(local, &request, schema.as_ref()).await {
                Ok(result) => result,
                Err(error) => return Err(engine_fail(app, error, is_owner(app, asker.user)?)),
            },
            By::Cloud(entry) => cloud::send(app, asker, entry, &request).await?,
        };
        usage.extend(result.usage);
        let read = match &schema {
            None => parse_sql_block(&result.text, result.cut_off),
            Some(schema) => parse_json_reply(&result.text, schema),
        };
        let answer = match read {
            Some(reply) => Ok(reply),
            None if result.cut_off => Err((CUT_OFF, result.text)),
            None if calls == 1 => {
                request.user = format!("{}\n{again}", request.user);
                continue;
            }
            None => Err((UNREADABLE, result.text)),
        };
        return Ok(Generated { answer, calls, usage });
    }
}

/// The explanation the app writes: the views that were added, by their meanings, and the tables the guard says the
/// statement reads.
fn read_from(views: &[&ViewInfo], tables: &[ReadTable]) -> String {
    let mut seen = HashSet::new();
    let names: Vec<String> =
        tables.iter().map(|t| format!("{}.{}", t.schema, t.name)).filter(|name| seen.insert(name.clone())).collect();
    let names = names.join(", ");
    let said = |view: &&ViewInfo| {
        let meaning = view.meaning.trim().trim_end_matches('.');
        if meaning.is_empty() { view.name.clone() } else { meaning.to_string() }
    };
    let about = views.iter().map(said).collect::<Vec<_>>().join("; ");
    match (about.is_empty(), names.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("Read from: {names}."),
        (false, true) => format!("Read from: {about}."),
        (false, false) => format!("Read from: {about}. Tables: {names}."),
    }
}

/// The notes of the views that were added, each once.
fn notes(views: &[&ViewInfo]) -> Vec<String> {
    let mut seen = HashSet::new();
    views.iter().flat_map(|view| &view.notes).filter(|note| seen.insert(note.as_str())).cloned().collect()
}

/// The catalog of the last schema read, minus what the knowledge document excludes or does not list. The document
/// can only narrow. `catalog` keeps every column, for the comparison before a run.
pub(crate) fn allowed_objects(app: &App, wid: i64, doc: &KnowledgeModel, read: &KnowledgeModel) -> Result<AllowedObjects, Fail> {
    let mut tables = Vec::new();
    let mut columns = HashMap::new();
    let mut catalog = HashMap::new();
    let mut types = HashMap::new();
    for real in &read.tables {
        let said: Vec<_> = doc.tables.iter().filter(|t| t.schema == real.schema && t.name == real.name).collect();
        if said.is_empty() || said.iter().any(|t| t.excluded) {
            continue;
        }
        let offered = |name: &str| {
            let mut entries = said.iter().flat_map(|t| &t.columns).filter(|c| c.name == name).peekable();
            entries.peek().is_some() && entries.all(|c| !c.excluded)
        };
        let name = schema_prompt::table_name(real);
        let every: Vec<String> = real.columns.iter().map(|c| c.name.clone()).collect();
        columns.insert(name.clone(), every.iter().filter(|c| offered(c)).cloned().collect());
        catalog.insert(name.clone(), every);
        let typed = real.columns.iter().map(|c| (c.name.clone(), c.type_name.clone())).collect();
        types.insert(name.clone(), typed);
        tables.push(name);
    }
    let case_sensitive = connection::case_rule(app, wid, &read.dialect)?;
    Ok(AllowedObjects { tables, columns: Some(columns), catalog, types, case_sensitive })
}

/// Everything one run of a query needs.
pub(crate) struct Target<'a> {
    pub(crate) app: &'a App,
    pub(crate) user: i64,
    /// Of the sign-in the request came with.
    pub(crate) session: i64,
    pub(crate) wid: i64,
    pub(crate) database: Arc<dyn TargetDatabase>,
    /// `None` without a saved connection: a statement is then checked and shown, and nothing can run it.
    pub(crate) secret: Option<ConnectionSecret>,
    pub(crate) doc: &'a KnowledgeModel,
    pub(crate) catalog: &'a KnowledgeModel,
    pub(crate) settings: WorkspaceSettings,
}

struct Ran {
    /// The tables the statement reads; `None` when the guard refused it.
    read: Option<Vec<ReadTable>>,
    /// What the guard printed and the database answered; `None` when nothing was answered.
    printed: Option<String>,
    /// Why it is worth asking the model again, in words that may go to it.
    fix: Option<String>,
    db_ms: Option<u64>,
}

impl Target<'_> {
    pub(crate) fn allowed(&self) -> Result<AllowedObjects, Fail> {
        allowed_objects(self.app, self.wid, self.doc, self.catalog)
    }

    /// The log line of a view the guard refused alone, before there is a statement to run.
    pub(crate) fn log_refused(&self, sql: &str, reason: &str) -> Result<(), Fail> {
        let (user, wid) = (self.user, self.wid);
        let line = Attempt { user, wid, sql, verdict: "blocked", reason: Some(reason), model: "" };
        history::record(self.app, &line).map(drop)
    }

    /// `run` for the check of a view: what the guard printed and the result's columns, or why nothing came back.
    pub(crate) async fn check_run(&self, sql: &str) -> Result<Result<(String, Vec<QueryColumn>), String>, Fail> {
        let mut response = AskResponse::default();
        let ran = self.run(sql, &mut response).await?;
        Ok(match ran.printed {
            Some(printed) => Ok((printed, response.columns)),
            None => Err(response.reason),
        })
    }

    /// Guards and runs `sql`, fills `response` and writes the log: before the statement is sent, and again when it ends.
    async fn run(&self, sql: &str, response: &mut AskResponse) -> Result<Ran, Fail> {
        (response.sql, response.checked_sql) = (sql.to_string(), None);
        let allowed = self.allowed()?;
        let safe = match self.database.guard(sql, &allowed) {
            Ok(safe) => safe,
            Err(rejection) => {
                (response.status, response.reason) = ("blocked", rejection.reason.clone());
                let line = Attempt {
                    user: self.user,
                    wid: self.wid,
                    sql,
                    verdict: "blocked",
                    reason: Some(&rejection.reason),
                    model: &response.model,
                };
                history::record(self.app, &line)?;
                return Ok(Ran { read: None, printed: None, fix: rejection.fixable.then_some(rejection.reason), db_ms: None });
            }
        };
        let Some(secret) = &self.secret else {
            still_signed_in(self.app, self.user, self.session)?;
            (response.status, response.reason) = (NOT_RUN, String::new());
            response.checked_sql = Some(safe.as_str().to_string());
            let line = Attempt { user: self.user, wid: self.wid, sql, verdict: NOT_RUN, reason: None, model: &response.model };
            history::record(self.app, &line)?;
            return Ok(Ran { read: Some(safe.tables().to_vec()), printed: None, fix: None, db_ms: None });
        };
        let limits = QueryLimits {
            max_rows: usize::try_from(self.settings.max_rows).unwrap_or(1),
            timeout_seconds: u64::try_from(caps::timeout(self.app, self.settings.timeout_seconds)).unwrap_or(1),
        };
        // Held only while the database works. `execute` keeps it: a dropped request stops the statement, and the place
        // is free only when the statement has ended (ADR 0004, section 18). The user is busy for just as long.
        let running = self.app.busy.statement_of(self.user).ok_or_else(user_is_busy)?;
        let place = self
            .app
            .busy
            .database
            .clone()
            .try_acquire_owned()
            .map_err(|_| Fail::conflict("BUSY", "The database is busy with other questions. Try again in a moment."))?;
        let read = Some(safe.tables().to_vec());
        // Here, at the one place SQL is sent from: the sign-in may have ended since the request arrived.
        still_signed_in(self.app, self.user, self.session)?;
        // A request that goes away below still leaves its line (`OpenLine`).
        let line = history::open(self.app, self.user, self.wid, sql, &response.model)?;
        let watch = Instant::now();
        let outcome = self.database.execute(secret, &safe, limits, Box::new((place, running))).await;
        let db_ms = Some(watch.elapsed().as_millis() as u64);
        match outcome {
            Ok(result) => {
                line.close("allowed", "", Some(result.rows.len() as i64), Some(result.ms as i64))?;
                (response.status, response.reason) = ("answered", String::new());
                response.checked_sql = Some(safe.as_str().to_string());
                (response.columns, response.rows) = (result.columns, result.rows);
                (response.truncated, response.ms) = (result.truncated, result.ms);
                Ok(Ran { read, printed: Some(safe.as_str().to_string()), fix: None, db_ms })
            }
            Err(e) => {
                // The log keeps no database text (it can quote row values); the person asking sees it.
                line.close("error", &e.message, None, None)?;
                response.status = "failed";
                let detail = e.detail.as_deref().unwrap_or_default();
                let hint = typed_literal_hint(&e, self.database.kind());
                let grouping = grouping_hint(&e, safe.tables(), &allowed);
                response.reason = format!("{} {detail}{hint}{grouping}", e.message).trim().to_string();
                Ok(Ran {
                    read,
                    printed: None,
                    fix: e.retryable.then(|| error_for_model(&e, self.database.kind()) + grouping),
                    db_ms,
                })
            }
        }
    }
}

fn store_failed<T>(_: T) -> Fail {
    Fail::Internal("AI settings")
}

/// The answer to a question whose ground has moved.
pub(crate) fn stale() -> Fail {
    Fail::conflict("STALE", "The workspace changed while the question was being answered, so nothing was run. Ask it again.")
}

/// Everything stored that the run of a question depends on: connection, catalog, knowledge and settings, as one read.
/// 404 when the workspace is gone.
pub(crate) fn run_state(app: &App, wid: i64) -> Result<Vec<Value>, Fail> {
    app.store
        .connect()?
        .query_row(
            "SELECT w.settings_json, c.kind, c.host, c.port, c.\"database\", c.username, c.secret, c.use_tls, c.trust_cert,
                    c.audit_json, s.doc_json, k.doc_json
             FROM workspaces w LEFT JOIN connections c ON c.workspace_id=w.id
             LEFT JOIN catalog s ON s.workspace_id=w.id LEFT JOIN knowledge k ON k.workspace_id=w.id
             WHERE w.id=?1",
            [wid],
            |r| (0..r.as_ref().column_count()).map(|column| r.get(column)).collect(),
        )
        .optional()?
        .ok_or_else(Fail::not_found)
}

/// Picked tables must be tables of the stored knowledge that are in use; else nothing is sent.
fn check_picked(doc: &KnowledgeModel, names: &[String]) -> Result<(), Fail> {
    if !(1..=schema_prompt::MAX_PICKED).contains(&names.len()) {
        return Err(Fail::invalid("Choose 1 to 4 tables."));
    }
    let in_use = |name: &String| doc.tables.iter().any(|t| !t.excluded && schema_prompt::table_name(t) == *name);
    if !names.iter().all(in_use) {
        return Err(Fail::invalid("These tables changed. Reload the page."));
    }
    Ok(())
}

/// A question as it is kept: trimmed. The one rule for its length, asked or typed in with its SQL.
pub(crate) fn typed_question(question: &str) -> Result<&str, Fail> {
    let question = question.trim();
    if !(1..=MAX_QUESTION).contains(&utf16(question)) {
        return Err(Fail::invalid("Type a question (2000 characters at most)."));
    }
    Ok(question)
}

pub(crate) async fn ask(State(app): State<Shared>, Owned { user, wid, session }: Owned, Body(input): Body<AskInput>) -> Reply {
    let question = typed_question(input.question.as_deref().unwrap_or_default())?;
    if let Some(cid) = input.conversation_id
        && !history::owns_conversation(&app, wid, cid)?
    {
        return Err(Fail::not_found());
    }
    if let Some(reply) = input.reply_to {
        let found: i64 = app.store.connect()?.query_row(
            "SELECT COUNT(*) FROM messages WHERE id=?1 AND conversation_id=?2",
            (reply, input.conversation_id),
            |r| r.get(0),
        )?;
        if found == 0 {
            return Err(Fail::not_found());
        }
    }
    caps::turn(&app, user)?;
    // The user's one question-or-run place, taken before the connection is loaded: no delete runs beside what follows.
    let claim = app.busy.claim(user, wid).ok_or_else(user_is_busy)?;
    // Read before the rest, so that no change after it goes unseen.
    let read_as = run_state(&app, wid)?;
    let (database, secret) = connection::for_question(&app, wid)?
        .ok_or_else(|| Fail::unprocessable("NO_CONNECTION", "Connect a database, or add a schema file, first."))?;
    let catalog = sources::catalog(&app, wid)?;
    let (_, mut doc) = sources::load(&app, wid)?;
    // The model is told of nothing the guard would not know.
    sources::narrow(&mut doc, &catalog);
    let picked = input.tables.as_deref();
    if let Some(names) = picked {
        check_picked(&doc, names)?;
    }
    let settings = WorkspaceSettings::load(&app.store.connect()?, wid)?;
    let to_cloud = source(&app, &settings)?;
    let values = settings.share_data_values && (to_cloud.is_none() || settings.share_data_values_cloud);
    if !values {
        schema_prompt::leave_out_values(&mut doc);
    }
    let target = Target { app: &app, user, session, wid, database, secret, doc: &doc, catalog: &catalog, settings };
    // Every usable view can be added to a query, also one that is not sent for this question.
    let usable = {
        let allowed = target.allowed()?;
        views::usable(&doc, &catalog, |sql| target.database.guard(sql, &allowed)).0
    };
    let turns = match input.conversation_id {
        Some(cid) => turns(&app, cid)?,
        None => Vec::new(),
    };
    let questions: Vec<&str> = turns.iter().map(|turn| turn.question.as_str()).chain([question]).collect();
    let asked_before = turns.iter().any(|turn| turn.status == "clarify");
    // A saved question needs no engine. A reply to the app's own question is a choice, and is not looked up; nor is a
    // question with picked tables, which asks the model.
    let mut saved_broken = false;
    if picked.is_none()
        && turns.last().is_none_or(|turn| turn.status != "clarify")
        && let Some(found) = examples::find(&app, wid, question)?
    {
        match saved_answer(&target, &claim, input.conversation_id, question, found).await? {
            Some(response) => return Ok(Json(response).into_response()),
            None => saved_broken = true,
        }
    }
    // The screen's words and the question's way agree, or nothing is asked. A screen that did not say the question
    // leaves sends nothing to a provider; one that did is not answered here.
    if let Some(entry) = &to_cloud {
        cloud::check_notice(&app, input.notice.as_deref())?;
        if input.cloud_model.as_deref() != Some(entry.model.as_str()) || input.cloud_values != Some(values) {
            return Err(cloud::changed());
        }
    } else if input.notice.is_some() || input.cloud_model.is_some() || input.cloud_values.is_some() {
        return Err(cloud::changed());
    }
    let provider = to_cloud.as_ref().map(|entry| entry.provider);
    // Read first for its `send_tables` and `send_views`; its error waits, so asking back needs no engine.
    // The engine can also fail while it is asked how it is, before any model call.
    let owner = is_owner(&app, user)?;
    let model = answerer(&app, to_cloud).await.map_err(|error| engine_fail(&app, error, owner));
    let send = model.as_ref().map(|m| m.send_tables).unwrap_or_default();
    let offered = if app.offer_views || model.as_ref().is_ok_and(|m| m.send_views) { usable.as_slice() } else { &[] };
    let choice = match picked {
        Some(names) => schema_prompt::select_picked(&doc, offered, &questions, names, schema_prompt::BUDGET, send),
        None => schema_prompt::select(&doc, offered, &questions, asked_before, schema_prompt::BUDGET, send),
    };
    let chosen = match choice {
        schema_prompt::Choice::Send(chosen) => chosen,
        schema_prompt::Choice::Ask(options) => {
            let mut response = AskResponse { status: "clarify", question: ABOUT.into(), options, ..Default::default() };
            // Stored with the turn and not told to the screen, which it was not written by: where the reply may take
            // this question.
            if provider.is_some()
                && let Ok(model) = &model
            {
                response.model = model.name.clone();
            }
            save_turn(&app, wid, input.conversation_id, question, &mut response)?;
            response.model.clear();
            return Ok(Json(response).into_response());
        }
    };
    let schema_prompt::Sent { tables, views: sent, knowledge } = chosen;
    if tables.is_empty() && sent.is_empty() {
        return Err(Fail::unprocessable("NO_SCHEMA", "No usable tables. Read the schema again, or untick some exclusions."));
    }
    let model = model?;
    if matches!(model.by, By::Local(_)) {
        caps::question(&app, user)?;
    }
    let options = app.ai_settings.options().map_err(store_failed)?;
    let live = claim.live.clone();
    live.typical_seconds.store(typical_seconds(&app, &model.name)?, Relaxed);

    // Asked again with picked tables, the same question is not its own earlier one: its answer used other tables.
    let again = picked.map(|_| question);
    let earlier = match input.conversation_id {
        Some(cid) => last_query(&app, cid, provider, again)?,
        None => None,
    };
    // The question the app asked back about goes to a provider only when it was asked for that provider.
    let asked_back = turns
        .last()
        .filter(|turn| turn.status == "clarify" && may_go(Some(&turn.model), provider))
        .filter(|turn| again != Some(turn.question.as_str()))
        .map(|turn| turn.question.as_str());
    let kind = target.database.kind();
    let dialect = match kind {
        dbsc_core::DbKind::Postgres => "PostgreSQL",
        dbsc_core::DbKind::SqlServer => "SQL Server",
    };
    let max_repairs = options.max_repairs;
    let progress = live.clone();
    let request = LlmRequest {
        system: vec![prompts::rules(dialect, kind.prompt_rules(), model.profile, !sent.is_empty()), knowledge],
        user: user_message(earlier.as_ref(), asked_back, question),
        options,
        progress: Some(Arc::new(move |chars| progress.chars.store(chars, Relaxed))),
    };
    let mut details = AskDetails {
        prompt_chars: utf16(&request.system.join("\n\n")) + utf16(&request.user),
        table_count: tables.len(),
        tables: tables.iter().map(|t| schema_prompt::table_name(t)).collect(),
        views: sent.iter().map(|v| v.name.clone()).collect(),
        ..Default::default()
    };
    let mut response = AskResponse { status: "failed", model: model.name.clone(), ..Default::default() };
    let mut attempt = request.clone();
    let asker = cloud::Asker { user, session, wid, read_as: &read_as, values_sent: values };
    for repairs in 0.. {
        live.in_database.store(false, Relaxed);
        live.chars.store(0, Relaxed);
        live.attempt.store(repairs as u32 + 1, Relaxed);
        // One question at a model at a time, so that no wait runs against the model's time limit. Given back before
        // the database is asked for.
        live.waiting.store(true, Relaxed);
        let line = match model.by {
            By::Local(_) => &app.busy.model,
            By::Cloud(_) => &app.busy.cloud,
        };
        let turn = line.acquire().await.map_err(|_| Fail::Internal("model queue"))?;
        live.waiting.store(false, Relaxed);
        // No model turn for a sign-in that ended while the question was in line.
        still_signed_in(&app, user, session)?;
        let watch = Instant::now();
        let generated = generate(&app, &model, &asker, &attempt).await;
        drop(turn);
        let generated = generated?;
        generated.usage.into_iter().for_each(|u| details.add(u));
        details.model_calls += generated.calls;
        details.model_ms += watch.elapsed().as_millis() as u64;

        response.repairs = repairs;
        response.reason = String::new();
        response.explanation = String::new();
        response.assumptions = Vec::new();
        let sql = match generated.answer {
            Ok(ShortReply::Sql(sql)) => sql,
            Ok(ShortReply::Cannot(why)) => {
                response.status = "cannot_answer";
                response.explanation = why;
                break;
            }
            Err((reason, reply)) => {
                response.status = "failed";
                // Choosing a model is the first account's too.
                response.reason = if is_owner(&app, user)? {
                    reason.into()
                } else {
                    reason.replace("choose the other model", "ask the person who installed the app to choose the other model")
                };
                response.model_reply = Some(cut(&reply, SHOWN_REPLY).to_string());
                break;
            }
        };
        // The wait and the model can be long: nothing runs for a sign-in that has ended meanwhile, or on what the owner
        // has since changed or deleted.
        still_signed_in(&app, user, session)?;
        if run_state(&app, wid)? != read_as {
            return Err(stale());
        }
        // Nor on a server the first account has stopped using meanwhile.
        if let Some(to) = &target.secret {
            connection::may_reach(&app, wid, &to.host, to.port, &to.database, &to.username)?;
            live.in_database.store(true, Relaxed);
        }
        // The views the model named go in front, and only then is the whole text guarded and run.
        let named = views::named_in(kind, &sql, &usable);
        details.model_sql = (!named.is_empty()).then(|| sql.clone());
        let ran = target.run(&views::expand(&sql, &named), &mut response).await?;
        if let Some(read) = &ran.read {
            response.explanation = read_from(&named, read);
            response.assumptions = notes(&named);
        }
        if let Some(ms) = ran.db_ms {
            details.db_ms = Some(details.db_ms.unwrap_or(0) + ms);
        }
        let Some(fix) = ran.fix.filter(|_| repairs < max_repairs) else { break };
        // Only the error goes back, never rows.
        attempt = request.clone();
        let mut known = schema_prompt::columns_for_repair(&doc, &tables, &sent, &sql);
        if !known.is_empty() {
            known = format!("Only these tables and columns exist:\n{known}\n");
        }
        let top = if kind == dbsc_core::DbKind::SqlServer && fix.starts_with(LIMIT_REFUSED) { WRITE_TOP } else { "" };
        attempt.user = format!(
            "{}\nYour query did not run.\nSQL: {sql}\nError: {fix}\n{top}{known}Reply with a corrected query.",
            request.user
        );
    }
    if saved_broken {
        response.assumptions.push(NO_LONGER.into());
    }
    response.details = Some(details);
    save_turn(&app, wid, input.conversation_id, question, &mut response)?;
    Ok(Json(response).into_response())
}

/// Runs the SQL of a saved question and stores the turn. `None` when the guard refuses it or the database says the SQL
/// is wrong: the question then goes to the model. Every other failure is the answer.
async fn saved_answer(
    target: &Target<'_>,
    claim: &Claim<'_>,
    cid: Option<i64>,
    question: &str,
    found: examples::Found,
) -> Result<Option<AskResponse>, Fail> {
    if target.secret.is_some() {
        claim.in_database();
    }
    let mut response = AskResponse { status: "failed", model: SAVED.into(), ..Default::default() };
    let ran = target.run(&found.filled.sql, &mut response).await?;
    if response.status == "blocked" || ran.fix.is_some() {
        return Ok(None);
    }
    if matches!(response.status, "answered" | NOT_RUN) {
        // Only what is true for any SQL (review 3272, F-1): when it was saved, and which dates were put in.
        let day = found.saved_on.format("%-d %b %Y");
        response.explanation = format!("Saved answer from {day}. The question then was: {}", found.question);
        response.assumptions = vec![match found.filled.range {
            Some((from, to)) => format!(
                "Dates filled in: {from} to {to}. Nothing else in the query was updated. \
                 Check the SQL. Any other date value in it is as it was on {day}."
            ),
            None => AS_SAVED.into(),
        }];
    }
    save_turn(target.app, target.wid, cid, question, &mut response)?;
    Ok(Some(response))
}

fn save_turn(app: &App, wid: i64, cid: Option<i64>, question: &str, response: &mut AskResponse) -> Result<(), Fail> {
    let mut db = app.store.connect()?;
    // The workspace or the chat may be gone by now, and a chat's number is given out again: looked at inside the write.
    let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let there: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspaces WHERE id=?1)
            AND (?2 IS NULL OR EXISTS(SELECT 1 FROM conversations WHERE id=?2 AND workspace_id=?1))",
        (wid, cid),
        |r| r.get(0),
    )?;
    if !there {
        return Err(Fail::not_found());
    }
    let cid = match cid {
        Some(cid) => cid,
        None => transaction.query_row(
            "INSERT INTO conversations(workspace_id, title, created_at) VALUES(?1, ?2, ?3) RETURNING id",
            (wid, cut(question, TITLE), Store::now()),
            |r| r.get(0),
        )?,
    };
    let id: i64 = transaction.query_row(
        "INSERT INTO messages(conversation_id, role, question, status, sql, explanation, assumptions_json, options_json, model, created_at, details_json, checked_sql)
         VALUES(?1, 'turn', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) RETURNING id",
        dbsc_core::rusqlite::params![
            cid,
            question,
            response.status,
            response.sql,
            // A clarify turn keeps the question it asked where the others keep the explanation (history.rs).
            if response.status == "clarify" { &response.question } else { &response.explanation },
            serde_json::to_string(&response.assumptions)?,
            serde_json::to_string(&response.options)?,
            response.model,
            Store::now(),
            serde_json::to_string(&response.details)?,
            response.checked_sql,
        ],
        |r| r.get(0),
    )?;
    transaction.commit()?;
    (response.conversation_id, response.message_id) = (cid, id);
    Ok(())
}

/// User-edited SQL, or a re-run: guarded and logged like the model's.
pub(crate) async fn run_edited(
    State(app): State<Shared>,
    Owned { user, wid, session }: Owned,
    Body(input): Body<RunInput>,
) -> Reply {
    let sql = input.sql.as_deref().unwrap_or_default().trim();
    if sql.is_empty() || utf16(sql) > app.limits.max_sql_length {
        return Err(Fail::invalid("Type the SQL to run."));
    }
    let found: Option<(i64, Option<String>)> = app
        .store
        .connect()?
        .query_row(
            "SELECT c.id, m.model FROM messages m JOIN conversations c ON c.id=m.conversation_id WHERE m.id=?1 AND c.workspace_id=?2",
            (input.message_id, wid),
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (cid, model) = found.ok_or_else(Fail::not_found)?;
    let claim = app.busy.claim(user, wid).ok_or_else(user_is_busy)?;
    claim.live.in_database.store(true, Relaxed);
    let (database, secret) = connection::open(&app, wid)?.ok_or_else(no_connection)?;
    let secret = Some(secret);
    let catalog = sources::catalog(&app, wid)?;
    let (_, doc) = sources::load(&app, wid)?;
    let settings = WorkspaceSettings::load(&app.store.connect()?, wid)?;
    let target = Target { app: &app, user, session, wid, database, secret, doc: &doc, catalog: &catalog, settings };
    let mut response = AskResponse {
        conversation_id: cid,
        message_id: input.message_id,
        status: "failed",
        model: model.unwrap_or_default(),
        ..Default::default()
    };
    target.run(sql, &mut response).await?;
    Ok(Json(response).into_response())
}

#[cfg(test)]
mod tests {
    use dbsc_core::{AllowedObjects, ReadTable, TargetDbError};

    use super::grouping_hint;

    /// ADR 0004, M3 (b): PostgreSQL cannot group a cut table by its key alone; the message says what to write.
    #[test]
    fn a_grouping_error_over_a_table_with_a_hidden_column_says_what_to_write() {
        let error = |code: &str| TargetDbError { message: "m".into(), detail: None, code: code.into(), retryable: true };
        let column = |name: &str| (name.to_string(), "text".to_string());
        let tables = [ReadTable { schema: "public".into(), name: "t".into(), columns: vec![column("id"), column("seg")] }];
        let offered = |columns: &[&str]| {
            let columns = columns.iter().map(|c| c.to_string()).collect();
            AllowedObjects { columns: Some([("public.t".to_string(), columns)].into()), ..Default::default() }
        };

        assert!(grouping_hint(&error("42803"), &tables, &offered(&["id"])).contains("GROUP BY"));
        assert_eq!(grouping_hint(&error("42803"), &tables, &offered(&["id", "seg"])), "");
        assert_eq!(grouping_hint(&error("42703"), &tables, &offered(&["id"])), "");
    }
}
