use dbsc_ai::catalog::{self, MODELS_JSON};
use dbsc_core::{ModelEntry, ReplyProfile, SendTables};

#[test]
fn the_built_in_list_reads_into_the_shared_type() {
    let models: Vec<ModelEntry> = serde_json::from_str(MODELS_JSON).unwrap();
    assert!(!models.is_empty());
    for model in models {
        assert!(!model.id.is_empty() && !model.ollama.tag.is_empty() && !model.licence_url.is_empty());
        assert!(model.ollama.bytes > 0 && model.memory_mb > 0 && model.min_machine_gb > 0);
    }
}

#[test]
fn the_built_in_list_is_the_two_approved_models_with_pinned_digests() {
    let models = catalog::models();
    let named: Vec<_> = models.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.ollama.tag.as_str())).collect();
    assert_eq!(named, [("qwen25coder-15b", "Light", "qwen2.5-coder:1.5b"), ("qwen35-2b", "Standard", "qwen3.5:2b-q4_K_M")]);
    for model in models {
        assert!(model.ollama.digest.len() == 64 && model.ollama.digest.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
        assert!(model.ollama.bytes > 900_000_000 && model.memory_mb > 0 && model.min_machine_gb > 0);
        assert!(model.licence_url.starts_with("https://"));
    }
    // the winners of the measurement (PLAN.md 11.3, step 1): the first is the default
    assert_eq!(models.iter().map(|m| m.profile).collect::<Vec<_>>(), [ReplyProfile::SqlBlock, ReplyProfile::Json]);
    assert_eq!(catalog::find("qwen25coder-15b"), Some(&models[0]));
    assert_eq!(catalog::find("qwen3.5:2b-q4_K_M"), None);
}

#[test]
fn the_model_list_states_the_measured_memory() {
    // PLAN.md 11.8, "Memory": the highest peak measured, rounded up, and the computer it fits on.
    let memory = |id| catalog::find(id).map(|m| (m.memory_mb, m.min_machine_gb)).unwrap();
    assert_eq!(memory("qwen25coder-15b"), (3700, 8));
    assert_eq!(memory("qwen35-2b"), (4400, 12));
}

#[test]
fn the_built_in_models_name_how_tables_are_sent() {
    let send = |id| catalog::find(id).unwrap().send_tables;
    assert_eq!((send("qwen25coder-15b"), send("qwen35-2b")), (SendTables::Wide, SendTables::Strict));
}

#[test]
fn no_built_in_model_sends_views() {
    assert!(!catalog::models().is_empty());
    assert!(catalog::models().iter().all(|m| !m.send_views), "PLAN.md 11.3, step 4");
    let list: serde_json::Value = serde_json::from_str(include_str!("../models.json")).unwrap();
    assert!(list.as_array().unwrap().iter().all(|m| m["sendViews"] == false), "written, not left to the default");
}

#[test]
fn an_absent_send_views_is_false() {
    let mut list: serde_json::Value = serde_json::from_str(include_str!("../models.json")).unwrap();
    list[0].as_object_mut().unwrap().remove("sendViews");
    let read = |list: &serde_json::Value| serde_json::from_value::<ModelEntry>(list[0].clone()).unwrap().send_views;
    assert!(!read(&list));
    list[0]["sendViews"] = true.into();
    assert!(read(&list));
}

#[test]
fn an_absent_send_tables_is_wide() {
    let mut list: serde_json::Value = serde_json::from_str(MODELS_JSON).unwrap();
    list[0].as_object_mut().unwrap().remove("sendTables");
    let read = |list: &serde_json::Value| serde_json::from_value::<ModelEntry>(list[0].clone()).unwrap().send_tables;
    assert_eq!(read(&list), SendTables::Wide);
    list[0]["sendTables"] = "whole".into();
    assert_eq!(read(&list), SendTables::Whole);
}
