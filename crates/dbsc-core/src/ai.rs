//! The model engine and this computer, as the rest of the app sees them (PLAN.md 9.3, ADR 0001).

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::BoxFuture;

/// How the model runs, for the whole computer (PLAN.md 9.9). Safety checks and the address are never settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AiOptions {
    pub context_tokens: i32,
    pub max_output_tokens: i32,
    pub keep_alive: String,
    pub think: bool,
    pub gpu_layers: Option<i32>,
    pub threads: Option<i32>,
    pub model_timeout_seconds: i32,
    pub max_repairs: i32,
}

impl Default for AiOptions {
    fn default() -> Self {
        Self {
            context_tokens: 8192,
            max_output_tokens: 512,
            keep_alive: "10m".into(),
            think: false,
            gpu_layers: None,
            threads: None,
            model_timeout_seconds: 300,
            max_repairs: 0,
        }
    }
}

impl AiOptions {
    /// `None` when every value is usable, else the plain reason.
    pub fn problem(&self) -> Option<&'static str> {
        let within = |v: i32, min: i32, max: i32| (min..=max).contains(&v);
        Some(if !within(self.context_tokens, 2048, 262_144) {
            "Context size is 2048 to 262144."
        } else if !within(self.max_output_tokens, 128, 32_768) {
            "Longest answer is 128 to 32768 tokens."
        } else if !is_duration(&self.keep_alive) {
            "Keep the model loaded for 0, or a time such as 30s, 10m or 1h."
        } else if self.gpu_layers.is_some_and(|v| !within(v, 0, 999)) {
            "GPU layers is 0 to 999, or empty."
        } else if self.threads.is_some_and(|v| !within(v, 1, 256)) {
            "Threads is 1 to 256, or empty."
        } else if !within(self.model_timeout_seconds, 10, 3600) {
            "AI time limit is 10 to 3600 seconds."
        } else if !within(self.max_repairs, 0, 3) {
            "Repair attempts is 0 to 3."
        } else {
            return None;
        })
    }
}

/// The most each option may be where strangers ask questions of a small engine (public mode): a model of about 1.5
/// billion parameters peaks near 1.55 GB at this context size (docs/analysis/hosted-memory.md), on one processor.
const PUBLIC_CONTEXT_TOKENS: i32 = 8192;
const PUBLIC_OUTPUT_TOKENS: i32 = 2048;
const PUBLIC_THREADS: i32 = 2;
const PUBLIC_TIMEOUT_SECONDS: i32 = 120;
const PUBLIC_KEEP_ALIVE: &str = "30m";
const PUBLIC_KEEP_ALIVE_SECONDS: u32 = 30 * 60;

impl AiOptions {
    /// `None` when every value is within the bounds of public mode, else the plain reason.
    pub fn public_problem(&self) -> Option<&'static str> {
        Some(if self.context_tokens > PUBLIC_CONTEXT_TOKENS {
            "In this demo the context size is at most 8192."
        } else if self.max_output_tokens > PUBLIC_OUTPUT_TOKENS {
            "In this demo the longest answer is at most 2048 tokens."
        } else if self.threads.is_some_and(|v| v > PUBLIC_THREADS) {
            "Threads is at most 2 in this demo, or empty."
        } else if self.model_timeout_seconds > PUBLIC_TIMEOUT_SECONDS {
            "In this demo the AI time limit is at most 120 seconds."
        } else if seconds(&self.keep_alive).is_none_or(|s| s > PUBLIC_KEEP_ALIVE_SECONDS) {
            "In this demo the model loaded time is at most 30m."
        } else {
            return None;
        })
    }

    /// These options with every value above its public bound brought down to it.
    pub fn within_public_limits(mut self) -> Self {
        self.context_tokens = self.context_tokens.min(PUBLIC_CONTEXT_TOKENS);
        self.max_output_tokens = self.max_output_tokens.min(PUBLIC_OUTPUT_TOKENS);
        self.threads = self.threads.map(|v| v.min(PUBLIC_THREADS));
        self.model_timeout_seconds = self.model_timeout_seconds.min(PUBLIC_TIMEOUT_SECONDS);
        if seconds(&self.keep_alive).is_none_or(|s| s > PUBLIC_KEEP_ALIVE_SECONDS) {
            self.keep_alive = PUBLIC_KEEP_ALIVE.into();
        }
        self
    }
}

/// A duration of `is_duration` in seconds; `None` for any other text.
fn seconds(text: &str) -> Option<u32> {
    if !is_duration(text) {
        return None;
    }
    let (number, unit) = match text.strip_suffix(['s', 'm', 'h']) {
        Some(number) => (number, &text[number.len()..]),
        None => (text, "s"),
    };
    let unit = match unit {
        "h" => 3600,
        "m" => 60,
        _ => 1,
    };
    number.parse::<u32>().ok()?.checked_mul(unit)
}

/// `0`, or 1 to 9999 (no leading zero) followed by s, m or h.
fn is_duration(text: &str) -> bool {
    text == "0"
        || text
            .strip_suffix(['s', 'm', 'h'])
            .is_some_and(|n| (1..=4).contains(&n.len()) && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OllamaBuild {
    pub tag: String,
    pub digest: String,
    pub bytes: u64,
}

/// The reply form a model is asked for (PLAN.md 11.3, step 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReplyProfile {
    /// One fenced SQL block, or a `CANNOT:` line; no engine `format`.
    SqlBlock,
    /// An object with `sql` and `cannot`, forced by the engine's `format`.
    Json,
}

/// How many of a large schema's tables a model is sent (PLAN.md 11.3, step 2b).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SendTables {
    /// The picked tables, the joins between them, their parents and code tables.
    Strict,
    /// `Strict`, the tables a written rule names, and more while there is room.
    #[default]
    Wide,
    /// The whole schema up to `schema_prompt::WHOLE`; above that as `Wide`.
    Whole,
}

/// One built-in model. `memory_mb` is what it takes while loaded; `min_machine_gb` the smallest computer it is
/// offered on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    pub model: String,
    pub about: String,
    pub licence: String,
    pub licence_url: String,
    pub ollama: OllamaBuild,
    pub memory_mb: u32,
    pub min_machine_gb: u32,
    pub profile: ReplyProfile,
    #[serde(default)]
    pub send_tables: SendTables,
    /// Whether confirmed virtual views are offered to this model (PLAN.md 11.3, step 4).
    #[serde(default)]
    pub send_views: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineStatus {
    pub running: bool,
    pub version: Option<String>,
    pub loaded_model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledModel {
    pub tag: String,
    pub digest: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DownloadProgress {
    pub completed: u64,
    pub total: u64,
    pub verifying: bool,
}

pub type DownloadReport = Arc<dyn Fn(DownloadProgress) + Send + Sync>;

/// `system` blocks are stable (cacheable); `user` changes on every call. `progress` gets the characters received
/// so far.
#[derive(Clone)]
pub struct LlmRequest {
    pub system: Vec<String>,
    pub user: String,
    pub options: AiOptions,
    pub progress: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

/// What the engine itself reports; `None` where it says nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LlmUsage {
    pub prompt_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub load_ms: Option<i64>,
    pub prompt_ms: Option<i64>,
    pub output_ms: Option<i64>,
    /// Millionths of a US dollar, as a cloud provider reports it (ADR 0002, section 6).
    pub cost_micro_usd: Option<i64>,
}

/// `text` is untrusted: the caller parses and checks it.
#[derive(Debug, Clone)]
pub struct LlmResult {
    pub text: String,
    pub model: String,
    pub usage: Option<LlmUsage>,
    /// The engine stopped at the length limit: `text` may be incomplete.
    pub cut_off: bool,
}

/// A model problem; every message is safe to show.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LlmError {
    #[error("{0}")]
    Failed(String),
    /// The model answered, but not in the expected form. Worth one retry.
    #[error("{0}")]
    BadReply(String),
    #[error("The AI engine is not running. Start Ollama, then try again.")]
    EngineNotRunning,
    #[error("The AI is not set up yet. Choose a model in AI setup.")]
    NoModel,
}

/// The model engine on this computer. Nothing else knows which engine runs.
pub trait LocalEngine: Send + Sync {
    fn id(&self) -> &'static str;

    fn status(&self) -> BoxFuture<'_, Result<EngineStatus, LlmError>>;

    /// The engine runs on another host, and someone else adds its models and keeps it running (ADR 0005, 4).
    fn remote(&self) -> bool {
        false
    }

    fn installed(&self) -> BoxFuture<'_, Result<Vec<InstalledModel>, LlmError>>;

    /// Dropping the future stops the download; what arrived is kept.
    fn download<'a>(&'a self, model: &'a ModelEntry, progress: DownloadReport) -> BoxFuture<'a, Result<(), LlmError>>;

    /// Loads the model ahead of the first question; another built-in model is unloaded first.
    fn load<'a>(&'a self, model: &'a ModelEntry) -> BoxFuture<'a, Result<(), LlmError>>;

    fn generate<'a>(
        &'a self,
        model: &'a ModelEntry,
        request: &'a LlmRequest,
        schema: Option<&'a serde_json::Value>,
    ) -> BoxFuture<'a, Result<LlmResult, LlmError>>;
}

/// The two cloud services of ADR 0002. The only ones: nothing outside the code names a host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
pub enum CloudProvider {
    #[serde(rename = "openrouter")]
    OpenRouter,
    #[serde(rename = "ollama-cloud")]
    OllamaCloud,
}

impl CloudProvider {
    pub const ALL: [Self; 2] = [Self::OpenRouter, Self::OllamaCloud];

    /// As stored and as written in `cloud_models.json`.
    pub fn id(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter",
            Self::OllamaCloud => "ollama-cloud",
        }
    }

    /// As shown to the user.
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenRouter => "OpenRouter",
            Self::OllamaCloud => "Ollama Cloud",
        }
    }
}

/// One cloud model of the built-in list. Nothing is offered before it is measured (ADR 0002, section 7).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloudModelEntry {
    pub provider: CloudProvider,
    pub model: String,
    pub name: String,
    pub profile: ReplyProfile,
    pub send_tables: SendTables,
    pub send_views: bool,
    pub offered: bool,
}

/// The two cloud services, apart from the engine on this computer. The key is passed with each call and not kept.
pub trait CloudEngine: Send + Sync {
    /// Sends the key and no prompt.
    fn check_key<'a>(&'a self, provider: CloudProvider, key: &'a str) -> BoxFuture<'a, Result<(), LlmError>>;

    /// One call, no retry. `request.options` and `request.progress` are not used: the limits are fixed in code.
    fn generate<'a>(
        &'a self,
        entry: &'a CloudModelEntry,
        key: &'a str,
        request: &'a LlmRequest,
    ) -> BoxFuture<'a, Result<LlmResult, LlmError>>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineInfo {
    pub memory_gb: f64,
    pub cores: u32,
    /// Free space where the user's folder is, which is where the engine keeps its models.
    pub free_disk_bytes: u64,
}

pub trait Machine: Send + Sync {
    fn read(&self) -> MachineInfo;
}
