//! Model output is untrusted.

use dbsc_ai::{ShortReply, parse_json_reply, parse_reply, parse_sql_block};
use dbsc_core::LlmError;
use serde_json::{Value, json};

fn schema() -> Value {
    json!({"type": "object", "additionalProperties": false, "required": ["status", "sql"], "properties": {
        "status": {"type": "string", "enum": ["sql", "clarify"]},
        "sql": {"type": "string"},
        "n": {"type": "number"},
        "b": {"type": "boolean"},
        "tables": {"type": "array", "items": {"type": "string"}},
    }})
}

#[test]
fn a_reply_of_the_expected_form_is_accepted_fenced_or_not() {
    let plain = r#"{"status":"sql","sql":"SELECT 1","n":2,"b":true,"tables":["a"]}"#;
    let expected: Value = serde_json::from_str(plain).unwrap();
    for text in [plain.to_string(), format!("  {plain}\n"), format!("```json\n{plain}\n```"), format!("```\n{plain}```")] {
        assert_eq!(parse_reply(&text, &schema()).unwrap(), expected, "{text}");
    }
}

#[test]
fn any_other_form_is_a_bad_reply() {
    let bad = [
        "",
        "SELECT 1",
        "null",
        "[]",
        r#"```{"status":"sql","sql":"x"}```"#,
        r#"{"status":"sql"}"#,
        r#"{"status":"drop","sql":"x"}"#,
        r#"{"status":"sql","sql":1}"#,
        r#"{"status":"sql","sql":null}"#,
        r#"{"status":"sql","sql":"x","extra":1}"#,
        r#"{"status":"sql","sql":"x","tables":[1]}"#,
        r#"{"status":"sql","sql":"x","sql":"y"}"#,
        r#"{"status":"sql","sql":"x","tables":[],"b":"yes"}"#,
        r#"{"status":"sql","sql":"x"} trailing"#,
    ];
    for text in bad {
        let error = parse_reply(text, &schema()).unwrap_err();
        assert_eq!(error, LlmError::BadReply("The model reply did not have the expected form.".into()), "{text}");
    }
    assert!(parse_reply("1", &json!({"type": "integer"})).is_err(), "an unknown type fails");
}

#[test]
fn extra_properties_are_allowed_unless_the_schema_says_no() {
    assert!(parse_reply(r#"{"other":1}"#, &json!({"type": "object", "properties": {}})).is_ok());
}

fn sql(text: &str) -> Option<ShortReply> {
    Some(ShortReply::Sql(text.into()))
}

#[test]
fn sql_block_takes_the_first_fenced_block() {
    let reply = "Here it is:\n```sql\nSELECT a\nFROM t;\n```\nor\n```\nSELECT b\n```";
    assert_eq!(parse_sql_block(reply, false), sql("SELECT a\nFROM t"));
    assert_eq!(parse_sql_block("```\nSELECT 1;;\n```", false), sql("SELECT 1;"), "only one final ; is dropped");
    for unreadable in ["", "I do not know.", "```sql\nSELECT 1", "```sql\n\n```", "```SELECT 1```"] {
        assert_eq!(parse_sql_block(unreadable, false), None, "{unreadable}");
    }
}

#[test]
fn sql_block_accepts_a_bare_select() {
    assert_eq!(parse_sql_block("  SELECT 1;\n", false), sql("SELECT 1"));
    assert_eq!(parse_sql_block("with x as (select 1) select * from x", false), sql("with x as (select 1) select * from x"));
    for not_bare in ["DELETE FROM t", "Sure: SELECT 1", "SELECTED rows", "selection"] {
        assert_eq!(parse_sql_block(not_bare, false), None, "{not_bare}");
    }
}

#[test]
fn cannot_line_is_cannot_answer() {
    let cannot = |text: &str| Some(ShortReply::Cannot(text.into()));
    assert_eq!(parse_sql_block("CANNOT: no salary column", false), cannot("no salary column"));
    assert_eq!(parse_sql_block("Sorry.\nCANNOT: no salary column\nBye", false), cannot("no salary column"));
    assert_eq!(parse_sql_block("```sql\nCANNOT: no salary\n```", false), cannot("no salary"), "inside a block too");
    let long = format!("CANNOT: {}", "é".repeat(400));
    assert_eq!(parse_sql_block(&long, false), cannot(&"é".repeat(300)));
    assert_eq!(parse_sql_block("```sql\nSELECT 1\n```\nCANNOT: x", false), sql("SELECT 1"), "SQL wins");
}

#[test]
fn a_cut_reply_counts_only_a_closed_block() {
    assert_eq!(parse_sql_block("```sql\nSELECT 1\n```\nThis que", true), sql("SELECT 1"));
    for incomplete in ["```sql\nSELECT 1", "SELECT 1 FROM", "CANNOT: the tab"] {
        assert_eq!(parse_sql_block(incomplete, true), None, "{incomplete}");
    }
}

#[test]
fn json_reply_has_two_fields() {
    let schema = json!({"type": "object", "additionalProperties": false, "required": ["sql", "cannot"],
        "properties": {"sql": {"type": "string"}, "cannot": {"type": "string"}}});
    let read = |text: &str| parse_json_reply(text, &schema);
    assert_eq!(read(r#"{"sql":"SELECT 1","cannot":""}"#), sql("SELECT 1"));
    assert_eq!(read(r#"{"sql":"SELECT 1","cannot":"but"}"#), sql("SELECT 1"));
    assert_eq!(read(r#"{"sql":"  ","cannot":"no salary"}"#), Some(ShortReply::Cannot("no salary".into())));
    for unreadable in [r#"{"sql":"","cannot":""}"#, r#"{"sql":"SELECT 1"}"#, r#"{"sql":"SEL"#, "SELECT 1"] {
        assert_eq!(read(unreadable), None, "{unreadable}");
    }
}
