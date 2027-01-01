//! The built-in models on this computer: their state, downloads, the one in use (PLAN.md 9.3).

use std::collections::HashMap;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use dbsc_core::{DownloadProgress, InstalledModel, LlmError, LocalEngine, Machine, MachineInfo, ModelEntry, rusqlite};
use futures_util::FutureExt;
use futures_util::future::{Either, select};
use serde::Serialize;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::{AiSettings, catalog};

// ponytail: one reading rule for "8 GB" computers that report a little less; widen if a real PC is refused.
const MEMORY_TOLERANCE: f64 = 0.5;
// PLAN.md 11.8, "Memory": below the first no model fits, below the second only Light, below the third all fit but
// the engine's memory grows with use.
const SMALLEST_MACHINE_GB: f64 = 8.0;
const ALL_MODELS_MACHINE_GB: f64 = 12.0;
const ROOMY_MACHINE_GB: f64 = 16.0;
const SPARE_DISK: u64 = 1_000_000_000;
/// What is said in place of a download or a stop when the engine is remote.
pub const OTHERS_ADD_MODELS: &str = "The person who runs the server adds models.";

#[derive(Debug, Clone, Serialize)]
pub struct EngineView {
    pub id: String,
    pub state: String,
    pub version: Option<String>,
    pub message: String,
    /// Left out for the engine on this computer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub remote: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MachineView {
    pub memory_gb: u32,
    pub cores: u32,
    pub free_disk_gb: f64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    pub id: String,
    pub name: String,
    pub model: String,
    pub about: String,
    pub licence: String,
    pub licence_url: String,
    pub download_bytes: u64,
    pub memory_mb: u32,
    pub state: String,
    pub percent: u32,
    pub done_bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiStatus {
    pub engine: EngineView,
    pub machine: MachineView,
    pub selected: Option<String>,
    pub models: Vec<ModelView>,
}

#[derive(Default)]
struct Job {
    progress: Mutex<DownloadProgress>,
    failed: Mutex<Option<String>>,
    cancel: Mutex<Option<oneshot::Sender<()>>>,
}

type Jobs = Arc<Mutex<HashMap<&'static str, Arc<Job>>>>;

/// Nothing is left half written under these locks, so a panic elsewhere does not make them unusable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn store(error: rusqlite::Error) -> LlmError {
    tracing::warn!("AI settings: {error}");
    LlmError::Failed("The app's own store could not be read or written.".into())
}

/// The built-in models on this computer: their state, downloads, the one in use. Held in an `Arc`; downloads and
/// loading go on after the request that started them.
pub struct AiService {
    engine: Arc<dyn LocalEngine>,
    settings: Arc<AiSettings>,
    machine: Arc<dyn Machine>,
    jobs: Jobs,
    warming: Mutex<Option<(&'static str, JoinHandle<()>)>>,
}

impl AiService {
    pub fn new(engine: Arc<dyn LocalEngine>, settings: Arc<AiSettings>, machine: Arc<dyn Machine>) -> Self {
        Self { engine, settings, machine, jobs: Jobs::default(), warming: Mutex::new(None) }
    }

    pub async fn status(&self) -> Result<AiStatus, LlmError> {
        let mut status = self.engine.status().await?;
        let mut installed = Vec::new();
        if status.running {
            match self.engine.installed().await {
                Ok(found) => installed = found,
                Err(_) => status.running = false,
            }
        }
        let info = self.machine.read();
        let models: Vec<_> = catalog::models().iter().map(|m| self.view(m, &installed, &info)).collect();
        let chosen = self.settings.selected().map_err(store)?;
        // Nothing chosen yet: the first ready one. A chosen model that went away is not replaced behind the user's back.
        let selected =
            models.iter().find(|m| m.state == "ready" && chosen.as_ref().is_none_or(|id| &m.id == id)).map(|m| m.id.clone());
        let below = |gb: f64| info.memory_gb < gb - MEMORY_TOLERANCE;
        let mut note = String::from(if below(SMALLEST_MACHINE_GB) {
            "This computer has too little memory for the built-in AI."
        } else if below(ALL_MODELS_MACHINE_GB) {
            "Only Light fits this computer, with little to spare. The AI uses more memory the longer you use it: \
             close other large programs."
        } else if below(ROOMY_MACHINE_GB) {
            "The AI uses more memory the longer you use it. Close other large programs."
        } else {
            "Good."
        });
        if info.cores < 4 {
            note.push_str(" Answers will be slow.");
        }
        Ok(AiStatus {
            engine: EngineView {
                id: self.engine.id().into(),
                state: if status.running { "running" } else { "engine_not_running" }.into(),
                version: status.version,
                message: if status.running { "" } else { "The AI engine is not running." }.into(),
                remote: self.remote(),
            },
            machine: MachineView {
                memory_gb: info.memory_gb.round_ties_even() as u32,
                cores: info.cores,
                free_disk_gb: gigabytes(info.free_disk_bytes),
                message: note,
            },
            selected,
            models,
        })
    }

    pub fn remote(&self) -> bool {
        self.engine.remote()
    }

    fn view(&self, model: &'static ModelEntry, installed: &[InstalledModel], info: &MachineInfo) -> ModelView {
        let found = installed.iter().find(|i| i.tag == model.ollama.tag);
        let job = lock(&self.jobs).get(model.id.as_str()).cloned();
        let need = model.ollama.bytes + SPARE_DISK;
        let progress = job.as_ref().map(|j| *lock(&j.progress)).unwrap_or_default();
        let failed = job.as_ref().and_then(|j| lock(&j.failed).clone());
        // A remote engine: the memory and disk read here are not the engine's, so they decide nothing, and only the
        // lightest model of the list is offered.
        let lightest = catalog::models().iter().min_by_key(|m| m.memory_mb);
        let (state, message) = if self.remote() {
            match (lightest.filter(|light| light.id != model.id), found) {
                (Some(light), _) => ("not_offered", format!("This server offers only the {} model.", light.name)),
                (None, Some(found)) => ready(found, model),
                (None, None) => ("not_installed", OTHERS_ADD_MODELS.into()),
            }
        } else if job.is_some() && failed.is_none() {
            (if progress.verifying { "verifying" } else { "downloading" }, String::new())
        } else if info.memory_gb < f64::from(model.min_machine_gb) - MEMORY_TOLERANCE {
            let has = info.memory_gb.round_ties_even();
            ("too_little_memory", format!("Needs {} GB of memory; this computer has {has} GB.", model.min_machine_gb))
        } else if let Some(found) = found {
            ready(found, model)
        } else if let Some(reason) = failed {
            ("failed", reason)
        } else if info.free_disk_bytes < need {
            let free = gigabytes(info.free_disk_bytes);
            ("not_enough_disk", format!("Needs {} GB free; {free} GB is free.", (need as f64 / 1e9).ceil()))
        } else {
            ("not_installed", String::new())
        };
        let percent = (u128::from(progress.completed) * 100).checked_div(u128::from(progress.total)).unwrap_or(0);
        ModelView {
            id: model.id.clone(),
            name: model.name.clone(),
            model: model.model.clone(),
            about: model.about.clone(),
            licence: model.licence.clone(),
            licence_url: model.licence_url.clone(),
            download_bytes: model.ollama.bytes,
            memory_mb: model.memory_mb,
            state: state.into(),
            percent: u32::try_from(percent).unwrap_or(u32::MAX),
            done_bytes: progress.completed,
            message,
        }
    }

    /// The model the next question goes to.
    pub async fn require(&self) -> Result<&'static ModelEntry, LlmError> {
        let status = self.status().await?;
        if status.engine.state != "running" {
            return Err(LlmError::EngineNotRunning);
        }
        status.selected.and_then(|id| catalog::find(&id)).ok_or(LlmError::NoModel)
    }

    /// False when the model cannot be chosen: unknown, or not ready.
    pub async fn select(&self, model_id: &str) -> Result<bool, LlmError> {
        let Some(model) = catalog::find(model_id) else { return Ok(false) };
        if !self.status().await?.models.iter().any(|m| m.id == model.id && m.state == "ready") {
            return Ok(false);
        }
        self.settings.select(&model.id).map_err(store)?;
        self.warm(model);
        Ok(true)
    }

    /// Loads in the background, so the first question does not wait for it. A failure shows on that question.
    pub fn warm(&self, model: &'static ModelEntry) {
        let mut warming = lock(&self.warming);
        if warming.as_ref().is_some_and(|(id, task)| *id == model.id && !task.is_finished()) {
            return;
        }
        let engine = self.engine.clone();
        let task = tokio::spawn(async move {
            if let Err(error) = engine.load(model).await {
                tracing::warn!("Could not load {} ahead: {error}", model.id);
            }
        });
        *warming = Some((&model.id, task));
    }

    /// `Ok(None)` when a download runs (now or already) or nothing is needed; `Ok(Some(reason))` when it cannot.
    pub async fn download(&self, model_id: &str) -> Result<Option<String>, LlmError> {
        if self.remote() {
            return Ok(Some(OTHERS_ADD_MODELS.into()));
        }
        let status = self.status().await?;
        let (Some(view), Some(model)) = (status.models.iter().find(|m| m.id == model_id), catalog::find(model_id)) else {
            return Ok(Some("Unknown model.".into()));
        };
        if status.engine.state != "running" {
            return Err(LlmError::EngineNotRunning);
        }
        match view.state.as_str() {
            "too_little_memory" | "not_enough_disk" => return Ok(Some(view.message.clone())),
            "ready" => return Ok(None),
            _ => {}
        }
        let mut jobs = lock(&self.jobs);
        if jobs.get(model.id.as_str()).is_some_and(|job| lock(&job.failed).is_none()) {
            return Ok(None);
        }
        let (cancel, cancelled) = oneshot::channel();
        let job = Arc::new(Job { cancel: Mutex::new(Some(cancel)), ..Job::default() });
        jobs.insert(&model.id, job.clone());
        // Its own life: leaving the screen does not stop it.
        tokio::spawn(pull(self.engine.clone(), self.jobs.clone(), model, job, cancelled));
        Ok(None)
    }

    /// The engine keeps the partial file, so a new download goes on from there.
    pub fn stop(&self, model_id: &str) {
        let job = lock(&self.jobs).get(model_id).cloned();
        if let Some(cancel) = job.and_then(|job| lock(&job.cancel).take()) {
            // Nobody listens when the download is already over.
            let _ = cancel.send(());
        }
    }
}

/// An installed model can be chosen, also when it is not the version that was tried.
fn ready(found: &InstalledModel, model: &ModelEntry) -> (&'static str, String) {
    let tested = found.digest == model.ollama.digest;
    ("ready", if tested { String::new() } else { "Not the version that was tested.".into() })
}

fn gigabytes(bytes: u64) -> f64 {
    (bytes as f64 / 1e9 * 10.0).round_ties_even() / 10.0
}

async fn pull(
    engine: Arc<dyn LocalEngine>,
    jobs: Jobs,
    model: &'static ModelEntry,
    job: Arc<Job>,
    cancelled: oneshot::Receiver<()>,
) {
    let seen = job.clone();
    let download = engine.download(model, Arc::new(move |progress| *lock(&seen.progress) = progress));
    // Dropping the download, when the other side wins, is what stops it.
    let reason = match select(AssertUnwindSafe(download).catch_unwind(), cancelled).await {
        Either::Left((Ok(Err(error)), _)) => Some(error.to_string()),
        Either::Left((Err(_), _)) => {
            tracing::warn!("Download of {} failed unexpectedly", model.id);
            Some("The download failed.".into())
        }
        Either::Left((Ok(Ok(())), _)) | Either::Right(_) => None,
    };
    match reason {
        Some(reason) => *lock(&job.failed) = Some(reason),
        None => {
            lock(&jobs).remove(model.id.as_str());
        }
    }
}
