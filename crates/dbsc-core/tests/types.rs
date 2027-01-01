use dbsc_core::{
    AiOptions, ConnectionSecret, DbKind, JoinInfo, KnowledgeModel, LlmError, PrivilegeReport, QueryColumn, QueryResult,
    Rejection, SafeSql, TargetDbError,
};

#[test]
fn database_kinds_have_the_stored_ids() {
    assert_eq!((DbKind::Postgres.id(), DbKind::SqlServer.id()), ("postgres", "sqlserver"));
    assert_eq!(DbKind::from_id("sqlserver"), Some(DbKind::SqlServer));
    assert_eq!(DbKind::from_id("mysql"), None);
    assert!(DbKind::SqlServer.prompt_rules().contains("(there is no LIMIT)"));
}

#[test]
fn a_password_is_never_printed() {
    let secret = ConnectionSecret {
        host: "db".into(),
        port: 1433,
        database: "shop".into(),
        username: "reader".into(),
        password: "hunter2".into(),
        use_tls: true,
        trust_cert: false,
    };
    let shown = format!("{secret} {secret:?} {secret:#?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert_eq!(secret.to_string(), "db:1433/shop");
}

#[test]
fn database_error_detail_is_not_in_logs() {
    let error = TargetDbError {
        message: "The query could not be run.".into(),
        detail: Some("value 'card 4111' is not a date".into()),
        code: "22007".into(),
        retryable: true,
    };
    assert_eq!(error.to_string(), "The query could not be run.");
    assert!(!format!("{error:?}").contains("4111"));
}

#[test]
fn guard_outcomes() {
    assert!(!Rejection::new("no").fixable);
    assert!(Rejection::fixable("typo").fixable);
    assert_eq!(SafeSql::from_guard("SELECT 1".into(), Vec::new()).as_str(), "SELECT 1");
    assert!(PrivilegeReport::default().read_only());
    assert!(!PrivilegeReport { write_rights: vec!["INSERT on dbo.t".into()], ..Default::default() }.read_only());
}

#[test]
fn knowledge_json_keeps_the_stored_names_and_the_order_of_values() {
    let stored = r#"{"dialect":"postgres","description":"","tables":[{"schema":"public","name":"t","meaning":"","usage":"","excluded":false,"origin":"","columns":[{"name":"s","type":"text","pk":true,"meaning":"","values":{"z":"last","a":"first"},"excluded":false,"origin":"user"}]}],"joins":[{"from":"a","to":"b","kind":"many-to-one","origin":"fk","confirmed":true}],"glossary":[{"term":"x","meaning":"y","origin":"document"}]}"#;
    let model: KnowledgeModel = serde_json::from_str(stored).unwrap();
    assert_eq!(model.tables[0].columns[0].values.get("a"), Some("first"));
    assert_eq!(serde_json::to_string(&model).unwrap(), stored);
}

#[test]
fn missing_knowledge_fields_take_the_reference_defaults() {
    let model: KnowledgeModel = serde_json::from_str(r#"{"joins":[{"from":"a","to":"b"}]}"#).unwrap();
    assert_eq!(model.joins[0], JoinInfo { from: "a".into(), to: "b".into(), ..JoinInfo::default() });
    assert_eq!(model.joins[0].kind, "many-to-one");
    assert!(model.tables.is_empty());
}

#[test]
fn values_replace_in_place() {
    let mut values = dbsc_core::Values::default();
    values.insert("n".into(), "no".into());
    values.insert("y".into(), "yes".into());
    values.insert("n".into(), "never".into());
    assert_eq!(values.iter().collect::<Vec<_>>(), [("n", "never"), ("y", "yes")]);
    assert_eq!(values.len(), 2);
}

#[test]
fn results_serialize_as_the_api_shows_them() {
    let result = QueryResult {
        columns: vec![QueryColumn { name: "n".into(), type_name: "int4".into() }],
        rows: vec![vec![Some("1".into()), None]],
        truncated: false,
        ms: 3,
    };
    assert_eq!(
        serde_json::to_string(&result).unwrap(),
        r#"{"columns":[{"name":"n","type":"int4"}],"rows":[["1",null]],"truncated":false,"ms":3}"#
    );
}

#[test]
fn ai_options_defaults_and_stored_form() {
    let stored = r#"{"contextTokens":8192,"maxOutputTokens":512,"keepAlive":"10m","think":false,"gpuLayers":null,"threads":null,"modelTimeoutSeconds":300,"maxRepairs":0}"#;
    assert_eq!(serde_json::to_string(&AiOptions::default()).unwrap(), stored);
    assert_eq!(serde_json::from_str::<AiOptions>("{}").unwrap(), AiOptions::default());
    // A port stored before it became `EnginePort` is read past (ADR 0004, N1).
    assert_eq!(serde_json::from_str::<AiOptions>(r#"{"enginePort":12000}"#).unwrap(), AiOptions::default());
    assert_eq!(AiOptions::default().problem(), None);
    // Options saved while the default was 1 keep their value.
    assert_eq!(serde_json::from_str::<AiOptions>(r#"{"maxRepairs":1}"#).unwrap().max_repairs, 1);
}

#[test]
fn ai_options_out_of_range_say_why() {
    let bad = |change: fn(&mut AiOptions)| {
        let mut options = AiOptions::default();
        change(&mut options);
        options.problem().unwrap()
    };
    assert_eq!(bad(|o| o.context_tokens = 2047), "Context size is 2048 to 262144.");
    assert_eq!(bad(|o| o.max_output_tokens = 32_769), "Longest answer is 128 to 32768 tokens.");
    assert_eq!(bad(|o| o.gpu_layers = Some(-1)), "GPU layers is 0 to 999, or empty.");
    assert_eq!(bad(|o| o.threads = Some(0)), "Threads is 1 to 256, or empty.");
    assert_eq!(bad(|o| o.model_timeout_seconds = 9), "AI time limit is 10 to 3600 seconds.");
    assert_eq!(bad(|o| o.max_repairs = 4), "Repair attempts is 0 to 3.");
    for keep in ["", "05m", "10", "10d", "12345s", "-1s", "1.5h"] {
        let mut options = AiOptions { keep_alive: keep.into(), ..AiOptions::default() };
        assert_eq!(options.problem().unwrap(), "Keep the model loaded for 0, or a time such as 30s, 10m or 1h.", "{keep}");
        options.keep_alive = "0".into();
        assert_eq!(options.problem(), None);
    }
}

#[test]
fn model_errors_carry_safe_messages() {
    assert_eq!(LlmError::EngineNotRunning.to_string(), "The AI engine is not running. Start Ollama, then try again.");
    assert_eq!(LlmError::NoModel.to_string(), "The AI is not set up yet. Choose a model in AI setup.");
    assert_eq!(LlmError::Failed("x".into()).to_string(), "x");
    assert_eq!(LlmError::BadReply("y".into()).to_string(), "y");
}

#[test]
fn an_account_that_can_write_or_call_row_functions_is_refused_with_the_reason() {
    assert_eq!(PrivilegeReport::default().refusal(), None);
    let writer = PrivilegeReport { write_rights: vec!["INSERT on dbo.t".into()], ..Default::default() };
    assert_eq!(
        writer.refusal().unwrap(),
        "This account can change data. Connect with a read-only account. Rights: INSERT on dbo.t"
    );
    let caller = PrivilegeReport { row_functions: vec!["public.f(record)".into()], ..Default::default() };
    assert!(!caller.read_only());
    assert_eq!(
        caller.refusal().unwrap(),
        "This account can run functions that take a whole row: public.f(record). \
         Revoke EXECUTE on them from this account, also from PUBLIC."
    );
    let behind = "public.g(integer,text) behind the operator public.+(integer,text)";
    let operator = PrivilegeReport { row_functions: vec![behind.into()], ..Default::default() };
    let sentence = format!(
        "This account can run functions that an operator or a cast calls with their owner's rights (SECURITY DEFINER): \
         {behind}. Revoke EXECUTE on them from this account and from PUBLIC, or ask the database owner."
    );
    assert_eq!(operator.refusal().unwrap(), sentence);
    let both = PrivilegeReport { row_functions: vec!["public.f(record)".into(), behind.into()], ..Default::default() };
    assert_eq!(both.refusal().unwrap(), format!("{} {sentence}", caller.refusal().unwrap()));
}
