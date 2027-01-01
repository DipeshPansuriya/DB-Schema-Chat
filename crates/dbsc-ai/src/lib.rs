//! Lane D: Ollama engine, `models.json`, settings, machine; the two cloud clients of ADR 0002.

mod cloud;
mod machine;
mod ollama;
mod outbound;
mod reply;
mod service;
mod settings;

pub use cloud::CloudClient;
pub use machine::SystemMachine;
pub use ollama::OllamaEngine;
pub use reply::{ShortReply, parse_json_reply, parse_reply, parse_sql_block};
pub use service::{AiService, AiStatus, EngineView, MachineView, ModelView, OTHERS_ADD_MODELS};
pub use settings::AiSettings;

/// The list inside the app (PLAN.md D12). Never read from the network or an upload.
pub mod catalog {
    use std::sync::LazyLock;

    use dbsc_core::ModelEntry;

    pub const MODELS_JSON: &str = include_str!("../models.json");

    static MODELS: LazyLock<Vec<ModelEntry>> =
        LazyLock::new(|| serde_json::from_str(MODELS_JSON).expect("the built-in model list is tested"));

    pub fn models() -> &'static [ModelEntry] {
        &MODELS
    }

    pub fn find(id: &str) -> Option<&'static ModelEntry> {
        models().iter().find(|m| m.id == id)
    }
}

/// The cloud models inside the app (ADR 0002, section 3). No name is typed by a user or fetched at run time.
pub mod cloud_catalog {
    use std::sync::LazyLock;

    use dbsc_core::{CloudModelEntry, CloudProvider};

    pub const CLOUD_MODELS_JSON: &str = include_str!("../cloud_models.json");

    static MODELS: LazyLock<Vec<CloudModelEntry>> =
        LazyLock::new(|| serde_json::from_str(CLOUD_MODELS_JSON).expect("the built-in cloud model list is tested"));

    pub fn models() -> &'static [CloudModelEntry] {
        &MODELS
    }

    pub fn find(provider: CloudProvider, model: &str) -> Option<&'static CloudModelEntry> {
        models().iter().find(|m| m.provider == provider && m.model == model)
    }
}
