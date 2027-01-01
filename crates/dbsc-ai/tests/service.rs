//! Settings, model states, selection, downloads and prewarm (the behaviour behind the reference's `AiTests`; the
//! HTTP side of those tests is the web lane's).

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dbsc_ai::{AiService, AiSettings, AiStatus, ModelView, SystemMachine, catalog};
use dbsc_core::*;
use tokio::sync::Semaphore;

const STANDARD: &str = "qwen3.5:2b-q4_K_M";
const LIGHT: &str = "qwen2.5-coder:1.5b";

#[derive(Default)]
struct Fake {
    stopped: AtomicBool,
    list_fails: AtomicBool,
    installed: Mutex<HashMap<String, String>>,
    downloads: Mutex<Vec<String>>,
    loads: Mutex<Vec<String>>,
    /// With a gate, a download stops at 50% and again while verifying until the gate is released.
    gate: Mutex<Option<Arc<Semaphore>>>,
    fails: Mutex<VecDeque<LlmError>>,
    panics: AtomicBool,
    cancelled: Arc<AtomicBool>,
}

impl Fake {
    fn install(&self, tag: &str, digest: Option<&str>) {
        let pinned = || catalog::models().iter().find(|m| m.ollama.tag == tag).unwrap().ollama.digest.clone();
        self.installed.lock().unwrap().insert(tag.into(), digest.map_or_else(pinned, String::from));
    }

    fn check(&self) -> Result<(), LlmError> {
        if self.stopped.load(Ordering::SeqCst) { Err(LlmError::EngineNotRunning) } else { Ok(()) }
    }
}

struct Unfinished(Arc<AtomicBool>, bool);

impl Drop for Unfinished {
    fn drop(&mut self) {
        if !self.1 {
            self.0.store(true, Ordering::SeqCst);
        }
    }
}

impl LocalEngine for Fake {
    fn id(&self) -> &'static str {
        "ollama"
    }

    fn status(&self) -> BoxFuture<'_, Result<EngineStatus, LlmError>> {
        let running = !self.stopped.load(Ordering::SeqCst);
        let version = running.then(|| "0.0-fake".to_string());
        Box::pin(async move { Ok(EngineStatus { running, version, loaded_model: None }) })
    }

    fn installed(&self) -> BoxFuture<'_, Result<Vec<InstalledModel>, LlmError>> {
        Box::pin(async {
            self.check()?;
            if self.list_fails.load(Ordering::SeqCst) {
                return Err(LlmError::Failed("broken".into()));
            }
            let installed = self.installed.lock().unwrap();
            Ok(installed.iter().map(|(tag, digest)| InstalledModel { tag: tag.clone(), digest: digest.clone() }).collect())
        })
    }

    fn download<'a>(&'a self, model: &'a ModelEntry, progress: DownloadReport) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(async move {
            self.check()?;
            self.downloads.lock().unwrap().push(model.ollama.tag.clone());
            let fail = self.fails.lock().unwrap().pop_front();
            if let Some(error) = fail {
                return Err(error);
            }
            assert!(!self.panics.load(Ordering::SeqCst), "boom");
            let total = model.ollama.bytes;
            progress(DownloadProgress { completed: total / 2, total, verifying: false });
            let gate = self.gate.lock().unwrap().clone();
            let mut unfinished = Unfinished(self.cancelled.clone(), false);
            if let Some(gate) = &gate {
                gate.acquire().await.unwrap().forget();
            }
            progress(DownloadProgress { completed: total, total, verifying: true });
            if let Some(gate) = &gate {
                gate.acquire().await.unwrap().forget();
            }
            unfinished.1 = true;
            self.install(&model.ollama.tag, None);
            Ok(())
        })
    }

    fn load<'a>(&'a self, model: &'a ModelEntry) -> BoxFuture<'a, Result<(), LlmError>> {
        Box::pin(async move {
            self.loads.lock().unwrap().push(model.ollama.tag.clone());
            let gate = self.gate.lock().unwrap().clone();
            if let Some(gate) = gate {
                gate.acquire().await.unwrap().forget();
            }
            self.check()
        })
    }

    fn generate<'a>(
        &'a self,
        _: &'a ModelEntry,
        _: &'a LlmRequest,
        _: Option<&'a serde_json::Value>,
    ) -> BoxFuture<'a, Result<LlmResult, LlmError>> {
        unimplemented!("the service never asks a question")
    }
}

struct FakeMachine(Mutex<MachineInfo>);

impl Machine for FakeMachine {
    fn read(&self) -> MachineInfo {
        *self.0.lock().unwrap()
    }
}

struct App {
    engine: Arc<Fake>,
    machine: Arc<FakeMachine>,
    settings: Arc<AiSettings>,
    ai: AiService,
    _data: tempfile::TempDir,
}

impl App {
    /// Both built-in models installed, on a 16 GB computer with 100 GB free.
    fn new() -> Self {
        let app = Self::empty();
        app.engine.install(STANDARD, None);
        app.engine.install(LIGHT, None);
        app
    }

    fn empty() -> Self {
        let data = tempfile::tempdir().unwrap();
        let engine = Arc::new(Fake::default());
        let info = MachineInfo { memory_gb: 16.0, cores: 8, free_disk_bytes: 100_000_000_000 };
        let machine = Arc::new(FakeMachine(Mutex::new(info)));
        let settings = Arc::new(AiSettings::new(Store::open(data.path()).unwrap()));
        let ai = AiService::new(engine.clone(), settings.clone(), machine.clone());
        Self { engine, machine, settings, ai, _data: data }
    }

    fn computer(&self, change: impl FnOnce(&mut MachineInfo)) {
        change(&mut self.machine.0.lock().unwrap());
    }

    async fn model(&self, id: &str) -> ModelView {
        self.ai.status().await.unwrap().models.into_iter().find(|m| m.id == id).unwrap()
    }

    async fn until(&self, done: impl Fn(&AiStatus) -> bool) -> AiStatus {
        for _ in 0..200 {
            let status = self.ai.status().await.unwrap();
            if done(&status) {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{:?}", self.ai.status().await.unwrap());
    }
}

fn state<'a>(status: &'a AiStatus, id: &str) -> &'a str {
    &status.models.iter().find(|m| m.id == id).unwrap().state
}

#[tokio::test]
async fn a_fresh_data_folder_shows_both_models_with_their_state() {
    let app = App::empty();
    app.engine.install(LIGHT, None);

    let status = app.ai.status().await.unwrap();

    assert_eq!(status.engine.state, "running");
    assert_eq!(status.engine.version.as_deref(), Some("0.0-fake"));
    assert_eq!(status.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["qwen25coder-15b", "qwen35-2b"]);
    assert_eq!(state(&status, "qwen35-2b"), "not_installed");
    assert_eq!(state(&status, "qwen25coder-15b"), "ready");
    assert_eq!(status.selected.as_deref(), Some("qwen25coder-15b")); // the only ready one
    assert_eq!((status.machine.memory_gb, status.machine.cores, status.machine.message.as_str()), (16, 8, "Good."));
    let json = serde_json::to_value(&status).unwrap();
    assert_eq!(json["machine"]["freeDiskGb"], 100.0);
    assert!(json["models"][0]["licenceUrl"].is_string() && json["models"][0]["doneBytes"] == 0);
}

#[tokio::test]
async fn a_stopped_engine_says_not_running_and_nothing_starts() {
    let app = App::new();
    app.engine.stopped.store(true, Ordering::SeqCst);

    let status = app.ai.status().await.unwrap();

    assert_eq!(status.engine.state, "engine_not_running");
    assert!(status.engine.message.contains("not running"));
    assert_eq!(status.selected, None);
    assert_eq!(app.ai.require().await.unwrap_err(), LlmError::EngineNotRunning);
    assert_eq!(app.ai.download("qwen35-2b").await.unwrap_err(), LlmError::EngineNotRunning);
    assert!(app.engine.downloads.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_engine_that_cannot_list_its_models_counts_as_not_running() {
    let app = App::new();
    app.engine.list_fails.store(true, Ordering::SeqCst);

    assert_eq!(app.ai.status().await.unwrap().engine.state, "engine_not_running");
}

#[tokio::test]
async fn with_nothing_ready_a_question_asks_for_ai_setup() {
    assert_eq!(App::empty().ai.require().await.unwrap_err(), LlmError::NoModel);
}

#[tokio::test]
async fn a_6_gb_computer_blocks_both() {
    let app = App::new();
    let needs = |status: &AiStatus, light: &str, standard: &str| {
        assert_eq!((status.models[0].message.as_str(), status.models[1].message.as_str()), (light, standard));
    };
    for (memory, has) in [(3.9, 4), (5.8, 6)] {
        app.computer(|m| m.memory_gb = memory);
        let status = app.ai.status().await.unwrap();
        assert_eq!(state(&status, "qwen25coder-15b"), "too_little_memory");
        assert_eq!(state(&status, "qwen35-2b"), "too_little_memory");
        needs(
            &status,
            &format!("Needs 8 GB of memory; this computer has {has} GB."),
            &format!("Needs 12 GB of memory; this computer has {has} GB."),
        );
        assert_eq!(status.selected, None);
    }
    let message = "Needs 12 GB of memory; this computer has 6 GB.";
    assert!(!app.ai.select("qwen35-2b").await.unwrap());
    assert_eq!(app.ai.download("qwen35-2b").await.unwrap().as_deref(), Some(message));
    assert_eq!(app.ai.require().await.unwrap_err(), LlmError::NoModel);

    app.computer(|m| m.memory_gb = 7.7); // an "8 GB" PC reports a little less
    let status = app.ai.status().await.unwrap();
    assert_eq!(state(&status, "qwen25coder-15b"), "ready");
    assert_eq!(state(&status, "qwen35-2b"), "too_little_memory");
    needs(&status, "", "Needs 12 GB of memory; this computer has 8 GB.");
    assert_eq!(status.selected.as_deref(), Some("qwen25coder-15b"));

    app.computer(|m| m.memory_gb = 11.7);
    let status = app.ai.status().await.unwrap();
    assert_eq!(state(&status, "qwen25coder-15b"), "ready");
    assert_eq!(state(&status, "qwen35-2b"), "ready");
}

#[tokio::test]
async fn the_machine_line_warns_below_16_gb() {
    let app = App::new();
    let none = "This computer has too little memory for the built-in AI.";
    let light = "Only Light fits this computer, with little to spare. The AI uses more memory the longer you use it: \
                 close other large programs.";
    let grows = "The AI uses more memory the longer you use it. Close other large programs.";
    let lines = [(5.8, none), (7.4, none), (7.5, light), (11.4, light), (11.5, grows), (15.4, grows), (15.5, "Good.")];
    for (memory, line) in lines {
        app.computer(|m| m.memory_gb = memory);
        assert_eq!(app.ai.status().await.unwrap().machine.message, line, "{memory} GB");
    }

    for (memory, line) in [(7.7, light), (11.7, grows), (16.0, "Good.")] {
        app.computer(|m| (m.memory_gb, m.cores) = (memory, 2));
        let message = app.ai.status().await.unwrap().machine.message;
        assert_eq!(message, format!("{line} Answers will be slow."), "{memory} GB, 2 cores");
    }
}

#[tokio::test]
async fn too_little_disk_blocks_the_download_with_the_number_needed() {
    let app = App::empty();
    app.computer(|m| (m.free_disk_bytes, m.cores) = (1_200_000_000, 2));

    let status = app.ai.status().await.unwrap();

    assert_eq!(state(&status, "qwen35-2b"), "not_enough_disk");
    assert_eq!(status.models[1].message, "Needs 3 GB free; 1.2 GB is free.");
    assert!(status.machine.message.contains("slow"));
    assert_eq!(app.ai.download("qwen35-2b").await.unwrap().as_deref(), Some("Needs 3 GB free; 1.2 GB is free."));
    assert!(app.engine.downloads.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_selected_model_is_used_by_the_next_question_and_is_prewarmed() {
    let app = App::new();
    assert_eq!(app.ai.require().await.unwrap().ollama.tag, LIGHT); // nothing chosen yet: the first ready one

    assert!(app.ai.select("qwen35-2b").await.unwrap());

    assert_eq!(app.ai.require().await.unwrap().ollama.tag, STANDARD);
    assert_eq!(app.settings.selected().unwrap().as_deref(), Some("qwen35-2b"));
    app.until(|_| *app.engine.loads.lock().unwrap() == [STANDARD]).await;
}

#[tokio::test]
async fn a_fresh_data_folder_uses_the_first_entry_and_a_stored_choice_is_kept() {
    let app = App::new();
    assert_eq!(app.settings.selected().unwrap(), None);
    assert_eq!(app.ai.status().await.unwrap().selected.as_deref(), Some(catalog::models()[0].id.as_str()));
    assert_eq!(app.ai.require().await.unwrap().ollama.tag, LIGHT);

    // A data folder from before the reorder, with Standard chosen.
    app.settings.select("qwen35-2b").unwrap();

    assert_eq!(app.ai.status().await.unwrap().selected.as_deref(), Some("qwen35-2b"));
    assert_eq!(app.ai.require().await.unwrap().ollama.tag, STANDARD);
}

#[tokio::test]
async fn a_model_that_is_loading_is_not_loaded_twice() {
    let app = App::new();
    let gate = Arc::new(Semaphore::new(0));
    *app.engine.gate.lock().unwrap() = Some(gate.clone());
    let model = catalog::find("qwen35-2b").unwrap();
    let loads = || app.engine.loads.lock().unwrap().len();

    app.ai.warm(model);
    app.ai.warm(model);
    app.until(|_| loads() == 1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(loads(), 1);

    gate.add_permits(1);
    tokio::time::sleep(Duration::from_millis(50)).await;
    app.ai.warm(model); // the first load is over
    app.until(|_| loads() == 2).await;
}

#[tokio::test]
async fn a_selected_model_that_went_away_is_not_silently_replaced() {
    let app = App::new();
    assert!(app.ai.select("qwen25coder-15b").await.unwrap());
    app.engine.installed.lock().unwrap().remove(LIGHT);

    assert_eq!(app.ai.require().await.unwrap_err(), LlmError::NoModel);
}

#[tokio::test]
async fn only_catalog_ids_can_be_selected_or_downloaded() {
    let app = App::empty();
    for id in ["nope", STANDARD, "gpt-oss:120b-cloud", ""] {
        assert!(!app.ai.select(id).await.unwrap(), "{id}");
        assert_eq!(app.ai.download(id).await.unwrap().as_deref(), Some("Unknown model."), "{id}");
        app.ai.stop(id);
    }
    assert!(app.engine.downloads.lock().unwrap().is_empty());
    assert_eq!(app.settings.selected().unwrap(), None);
}

#[tokio::test]
async fn download_shows_progress_then_verifying_then_ready_and_goes_on_without_the_caller() {
    let app = App::empty();
    let gate = Arc::new(Semaphore::new(0));
    *app.engine.gate.lock().unwrap() = Some(gate.clone());

    assert_eq!(app.ai.download("qwen25coder-15b").await.unwrap(), None);
    assert_eq!(app.ai.download("qwen25coder-15b").await.unwrap(), None);

    let status = app.until(|s| s.models[0].percent == 49).await;
    assert_eq!(status.models[0].state, "downloading");
    assert_eq!(status.models[0].done_bytes, 493_031_044);
    gate.add_permits(1);
    app.until(|s| state(s, "qwen25coder-15b") == "verifying").await;
    gate.add_permits(1);
    let status = app.until(|s| state(s, "qwen25coder-15b") == "ready").await;

    assert_eq!(*app.engine.downloads.lock().unwrap(), [LIGHT]); // asked once, pulled once
    assert_eq!(status.selected.as_deref(), Some("qwen25coder-15b"));
    assert_eq!(app.ai.download("qwen25coder-15b").await.unwrap(), None); // ready: nothing to do
    assert_eq!(app.engine.downloads.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_stopped_download_goes_back_to_not_installed_and_a_failed_one_says_why() {
    let app = App::empty();
    *app.engine.gate.lock().unwrap() = Some(Arc::new(Semaphore::new(0)));

    app.ai.download("qwen35-2b").await.unwrap();
    app.until(|s| s.models[1].percent == 50).await;
    app.ai.stop("qwen35-2b");
    app.until(|s| state(s, "qwen35-2b") == "not_installed").await;
    assert!(app.engine.cancelled.load(Ordering::SeqCst));

    *app.engine.gate.lock().unwrap() = None;
    let reason = "The download failed. Check the internet connection and try again.";
    app.engine.fails.lock().unwrap().push_back(LlmError::Failed(reason.into()));
    app.ai.download("qwen35-2b").await.unwrap();
    let status = app.until(|s| state(s, "qwen35-2b") == "failed").await;
    assert_eq!(status.models[1].message, reason);

    // A failed one can be tried again.
    app.ai.download("qwen35-2b").await.unwrap();
    app.until(|s| state(s, "qwen35-2b") == "ready").await;
}

#[tokio::test]
async fn a_download_that_breaks_inside_the_app_does_not_hang_as_downloading() {
    let app = App::empty();
    app.engine.panics.store(true, Ordering::SeqCst);

    app.ai.download("qwen35-2b").await.unwrap();

    let status = app.until(|s| state(s, "qwen35-2b") == "failed").await;
    assert_eq!(status.models[1].message, "The download failed.");
}

#[tokio::test]
async fn a_different_digest_is_usable_and_noted() {
    let app = App::empty();
    app.engine.install(STANDARD, Some("0000"));

    let model = app.model("qwen35-2b").await;

    assert_eq!((model.state.as_str(), model.message.as_str()), ("ready", "Not the version that was tested."));
}

#[test]
fn options_and_the_chosen_model_are_app_wide_and_survive_a_restart() {
    let data = tempfile::tempdir().unwrap();
    let first = AiSettings::new(Store::open(data.path()).unwrap());
    assert_eq!(first.options().unwrap(), AiOptions::default());
    assert_eq!(first.selected().unwrap(), None);
    let options = AiOptions {
        context_tokens: 4096,
        max_output_tokens: 700,
        keep_alive: "5m".into(),
        gpu_layers: Some(0),
        threads: Some(2),
        model_timeout_seconds: 600,
        max_repairs: 0,
        think: false,
    };

    first.save(&options).unwrap();
    first.save(&options).unwrap();
    first.select("qwen35-2b").unwrap();

    let again = AiSettings::new(Store::open(data.path()).unwrap());
    assert_eq!(again.options().unwrap(), options);
    assert_eq!(again.selected().unwrap().as_deref(), Some("qwen35-2b"));
}

#[test]
fn options_stored_by_the_reference_read_back() {
    let data = tempfile::tempdir().unwrap();
    let store = Store::open(data.path()).unwrap();
    let json = r#"{"contextTokens":4096,"maxOutputTokens":700,"keepAlive":"5m","think":true,"gpuLayers":null,"threads":4,"modelTimeoutSeconds":600,"maxRepairs":2,"enginePort":12000}"#;
    store.connect().unwrap().execute("INSERT INTO app_settings(key, value) VALUES('ai.options', ?1)", [json]).unwrap();
    let settings = AiSettings::new(store.clone());

    let options = settings.options().unwrap();
    assert_eq!((options.context_tokens, options.think, options.threads, options.gpu_layers), (4096, true, Some(4), None));
    // Written back in the same form, without the port: that is `EnginePort` now (ADR 0004, N1).
    settings.save(&options).unwrap();
    let written: String =
        store.connect().unwrap().query_row("SELECT value FROM app_settings WHERE key='ai.options'", [], |r| r.get(0)).unwrap();
    assert_eq!(written, json.replace(r#","enginePort":12000"#, ""));
}

#[test]
fn this_computer_is_read() {
    let info = SystemMachine.read();
    assert!(info.memory_gb > 0.5 && info.memory_gb < 100_000.0, "{info:?}");
    assert!(info.cores >= 1);
    assert!(info.free_disk_bytes > 0 && info.free_disk_bytes < u64::MAX, "{info:?}");
}
