//! PLAN.md 11.3, step 2: a question is sent only the tables it needs, with no model call.

mod common;

use common::samples::{Question, questions, sample, tables_named};
use common::{table, unwrap_sent};
use dbsc_core::{ColumnInfo, GlossaryTerm, JoinInfo, KnowledgeModel, ReplyProfile, SendTables, TableInfo};
use dbsc_knowledge::{prompts, schema_prompt};
use schema_prompt::{BUDGET, Choice, FILL, MAX_PICKED, RULE_TABLES, WHOLE};

fn join(from: &str, to: &str) -> JoinInfo {
    JoinInfo { from: from.into(), to: to.into(), ..Default::default() }
}

fn named(doc: &KnowledgeModel, questions: &[&str], budget: usize) -> Vec<String> {
    named_for(doc, questions, budget, SendTables::Wide)
}

fn named_for(doc: &KnowledgeModel, questions: &[&str], budget: usize, send: SendTables) -> Vec<String> {
    unwrap_sent(schema_prompt::select(doc, &[], questions, false, budget, send))
        .tables
        .iter()
        .map(|t| schema_prompt::table_name(t))
        .collect()
}

/// Sorted names, without the schema.
fn sent(doc: &KnowledgeModel, question: &str) -> Vec<String> {
    let mut names: Vec<String> = named(doc, &[question], 1).iter().map(|n| n.trim_start_matches("s.").to_string()).collect();
    names.sort();
    names
}

fn text_column(table: &mut TableInfo, name: &str, pk: bool) {
    table.columns.push(ColumnInfo { name: name.into(), type_name: "text".into(), pk, ..Default::default() });
}

#[test]
fn a_small_schema_is_sent_whole() {
    let doc = sample("shop");
    assert_eq!(doc.tables.len(), 6);
    let all: Vec<&TableInfo> = doc.tables.iter().collect();

    let chosen = unwrap_sent(schema_prompt::select(&doc, &[], &["qqq nothing matches this"], false, BUDGET, SendTables::Wide));

    assert_eq!(chosen.tables.len(), 6);
    assert_eq!(chosen.knowledge, schema_prompt::build(&doc, &all));
    // What the app sent for `shop` before step 2, as recorded (samples/prompt-parity).
    let recorded: serde_json::Value =
        serde_json::from_str(include_str!("../../../samples/prompt-parity/d26fabc.json")).expect("a recording");
    let request = recorded["requests"].as_array().unwrap().iter().find(|r| r["key"] == "shop/Q1#1").expect("shop Q1");
    let body: serde_json::Value = serde_json::from_str(request["body"].as_str().unwrap()).unwrap();
    let system = body["messages"][0]["content"].as_str().unwrap();
    assert!(system.ends_with(&format!("\n\n{}", chosen.knowledge)), "{system}\n---\n{}", chosen.knowledge);
}

#[test]
fn narrowing_keeps_the_join_path() {
    let mut doc = KnowledgeModel {
        tables: ["customer", "order_line", "order_head", "product", "shortcut", "unrelated", "too_far", "f1", "f2", "f3"]
            .iter()
            .map(|name| table("s", name, &["id", "a", "b"]))
            .collect(),
        ..Default::default()
    };
    // customer <- order_head <- order_line -> product, and a shorter way through `shortcut` that may be left out
    doc.joins = vec![
        join("s.order_head.a", "s.customer.id"),
        join("s.order_line.a", "s.order_head.id"),
        join("s.order_line.b", "s.product.id"),
        join("s.customer.a", "s.shortcut.id"),
        join("s.shortcut.a", "s.product.id"),
        join("s.too_far.a", "s.f1.id"),
        join("s.f1.a", "s.f2.id"),
        join("s.f2.a", "s.f3.id"),
        join("s.f3.a", "s.customer.id"),
    ];

    // two joins, through `shortcut`
    assert_eq!(sent(&doc, "customer product"), ["customer", "product", "shortcut"]);
    // four joins are too many: nothing on the way is added
    assert_eq!(sent(&doc, "customer too_far"), ["customer", "too_far"]);
    // an excluded table is on no path: three joins the other way
    doc.tables[4].excluded = true;
    assert_eq!(sent(&doc, "customer product"), ["customer", "order_head", "order_line", "product"]);
    // nor is a join on an excluded column, whichever end it is
    doc.tables[4].excluded = false;
    doc.tables[4].columns[1].excluded = true;
    assert_eq!(sent(&doc, "customer product"), ["customer", "order_head", "order_line", "product"]);
    // and an excluded table is not picked, however well it matches
    doc.tables[4].excluded = true;
    assert_eq!(sent(&doc, "shortcut customer"), ["customer"]);
}

#[test]
fn the_best_four_are_picked_and_an_excluded_column_does_not_count() {
    let mut doc =
        KnowledgeModel { tables: (1..=6).map(|i| table("s", &format!("t{i}"), &["id", "a"])).collect(), ..Default::default() };
    doc.tables[0].columns[1].meaning = "harbour".into(); // a column word: 1
    doc.tables[1].meaning = "harbour".into(); // a meaning word: 2
    doc.tables[2].usage = "harbour".into(); // 2
    doc.tables[3].meaning = "harbour".into(); // 2
    doc.tables[4].name = "harbour".into(); // a name word: 3
    doc.tables[5].columns[1].values.insert("H".into(), "Harbour".into()); // a value label: 1

    let picked: Vec<String> = named(&doc, &["harbour"], 1);
    assert_eq!(MAX_PICKED, 4);
    assert_eq!(picked, ["s.harbour", "s.t2", "s.t3", "s.t4"]);

    for i in [1, 2, 3] {
        doc.tables[i].excluded = true;
    }
    assert_eq!(named(&doc, &["harbour"], 1), ["s.harbour", "s.t1", "s.t6"]);
    doc.tables[0].columns[1].excluded = true;
    doc.tables[5].columns[1].excluded = true;
    assert_eq!(named(&doc, &["harbour"], 1), ["s.harbour"]);
}

#[test]
fn parents_of_picked_tables_are_added_while_the_budget_lasts() {
    let mut doc = KnowledgeModel {
        tables: ["child", "mum", "dad", "gran"].iter().map(|n| table("s", n, &["id", "a", "b"])).collect(),
        ..Default::default()
    };
    doc.joins = vec![join("s.child.a", "s.mum.id"), join("s.child.b", "s.dad.id"), join("s.mum.a", "s.gran.id")];
    let all: Vec<&TableInfo> = doc.tables.iter().collect();
    let full = schema_prompt::build(&doc, &all).len();

    // only the direct parents, never `gran`
    assert_eq!(named(&doc, &["child"], full - 1), ["s.child", "s.dad", "s.mum"]);
    // no room for any: the picked table is still sent
    assert_eq!(named(&doc, &["child"], 1), ["s.child"]);
}

#[test]
fn a_code_table_follows_a_code_column() {
    let mut doc = KnowledgeModel {
        tables: vec![table("s", "ticket", &["id", "sts_cd"]), table("s", "lookup", &[]), table("s", "other", &["id"])],
        ..Default::default()
    };
    for (name, pk) in [("kind", true), ("code", true), ("label", false)] {
        text_column(&mut doc.tables[1], name, pk);
    }
    let room = 10_000;
    let padding = "word ".repeat(3000);
    doc.tables[2].meaning = padding; // the whole schema no longer fits

    assert_eq!(named(&doc, &["ticket"], room), ["s.ticket", "s.lookup"]);
    // a `_cd` column that has its join needs no code table
    doc.joins = vec![join("s.ticket.sts_cd", "s.other.id")];
    assert!(!named(&doc, &["ticket"], room).contains(&"s.lookup".to_string()));
    // an excluded code table, or an excluded `_cd` column, adds nothing
    doc.joins.clear();
    doc.tables[1].excluded = true;
    assert_eq!(named(&doc, &["ticket"], room), ["s.ticket"]);
    doc.tables[1].excluded = false;
    doc.tables[0].columns[1].excluded = true;
    assert_eq!(named(&doc, &["ticket"], room), ["s.ticket"]);
}

#[test]
fn a_follow_up_keeps_the_earlier_tables() {
    let doc = KnowledgeModel {
        tables: vec![table("s", "invoice", &["id"]), table("s", "supplier", &["id"]), table("s", "zebra", &["id"])],
        ..Default::default()
    };
    assert_eq!(named(&doc, &["only the supplier ones"], 1), ["s.supplier"]);
    assert_eq!(named(&doc, &["invoice total", "only the supplier ones"], 1), ["s.invoice", "s.supplier"]);
    assert_eq!(named(&doc, &["invoice total", "and in march"], 1), ["s.invoice"]);
}

#[test]
fn nothing_matching_asks_what_it_is_about_without_a_model() {
    let mut doc = KnowledgeModel {
        tables: (1..=6).map(|i| table("s", &format!("t{i}"), &["id", "a", "b"])).collect(),
        ..Default::default()
    };
    doc.joins = vec![join("s.t5.a", "s.t6.id"), join("s.t5.b", "s.t2.id"), join("s.t3.a", "s.t6.id")];
    doc.tables[4].meaning = "Orders".into();

    let Choice::Ask(options) = schema_prompt::select(&doc, &[], &["qqq"], false, 1, SendTables::Wide) else { panic!("asked") };
    assert_eq!(options, ["Orders", "t6", "t2", "t3"]);

    // asked once already: those four, and their parents, are sent
    let chosen = unwrap_sent(schema_prompt::select(&doc, &[], &["qqq", "zzz"], true, 100_000 - 1, SendTables::Wide));
    assert_eq!(chosen.tables.len(), 6, "all fits");
    let chosen = unwrap_sent(schema_prompt::select(&doc, &[], &["qqq", "zzz"], true, 1, SendTables::Wide));
    // with no table left there is nothing to ask about
    let mut none = doc.clone();
    none.tables.iter_mut().for_each(|t| t.excluded = true);
    none.description = "word ".repeat(10);
    assert!(unwrap_sent(schema_prompt::select(&none, &[], &["qqq"], false, 1, SendTables::Wide)).tables.is_empty());
    let mut names: Vec<&str> = chosen.tables.iter().map(|t| t.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["t2", "t3", "t5", "t6"]);
}

#[test]
fn over_the_budget_unmatched_meanings_and_then_values_are_left_out() {
    let mut doc = KnowledgeModel {
        tables: vec![table("s", "parcel", &["id", "weight", "colour", "owner_id"]), table("s", "owner", &["id"])],
        ..Default::default()
    };
    doc.joins = vec![join("s.parcel.owner_id", "s.owner.id")];
    for column in &mut doc.tables[0].columns {
        column.meaning = format!("meaning of {}", column.name);
        column.values.insert("V".into(), format!("label of {}", column.name));
    }
    let text =
        |budget| unwrap_sent(schema_prompt::select(&doc, &[], &["parcel weight"], false, budget, SendTables::Wide)).knowledge;
    let full = text(100_000);
    for column in ["id", "weight", "colour", "owner_id"] {
        assert!(full.contains(&format!("meaning of {column}")) && full.contains(&format!("label of {column}")), "{full}");
    }

    // one unit too many for the picked table: the meaning goes, the value list stays
    let alone = schema_prompt::build(&doc, &[&doc.tables[0]]).len();
    let kept = text(alone - 1);
    assert!(!kept.contains("meaning of colour") && kept.contains("label of colour"), "{kept}");
    // a column that matches a word, and a key, keep theirs
    for column in ["id", "weight", "owner_id"] {
        assert!(kept.contains(&format!("meaning of {column}")), "{kept}");
    }
    // still too long: the value list goes too, and it is sent all the same
    let least = text(1);
    assert!(!least.contains("label of colour") && least.contains("label of weight") && least.contains("colour int"), "{least}");
}

#[test]
fn a_long_description_and_glossary_are_cut_to_the_question() {
    let mut doc = KnowledgeModel { tables: vec![table("s", "parcel", &["id"])], ..Default::default() };
    doc.description = format!("A parcel is sent once.\n{}", "Nothing to do with it.\n".repeat(100));
    let term = |term: &str, meaning: &str| GlossaryTerm {
        term: term.into(),
        meaning: meaning.into(),
        origin: String::new(),
        ..Default::default()
    };
    doc.glossary = vec![term("box", "a parcel"), term("van", "a vehicle")];
    let text = |doc: &KnowledgeModel| {
        unwrap_sent(schema_prompt::select(doc, &[], &["box weight"], false, 1, SendTables::Wide)).knowledge
    };

    // short enough: whole, however small the budget
    assert!(doc.description.len() > 2000, "{}", doc.description.len());
    let cut = text(&doc);
    assert!(cut.contains("A parcel is sent once.") && !cut.contains("Nothing to do"), "{cut}");
    assert!(cut.contains("van: a vehicle"), "a short glossary is whole: {cut}");
    doc.glossary.push(term("crane", &"long ".repeat(200)));
    let cut = text(&doc);
    assert!(cut.contains("box: a parcel") && !cut.contains("van:") && !cut.contains("crane"), "{cut}");
    doc.description = "Short, and about nothing asked.".into();
    assert!(text(&doc).contains("Short, and about nothing asked."));
}

/// `t1`..`tN`, each with the meaning "harbour", and after them `zz_big`: a table nothing asks for, so large that the
/// whole schema does not fit and it cannot be filled in either.
fn harbour(tables: usize) -> KnowledgeModel {
    let mut doc = KnowledgeModel {
        tables: (1..=tables).map(|i| table("s", &format!("t{i}"), &["id", "a", "b"])).collect(),
        ..Default::default()
    };
    doc.tables.iter_mut().for_each(|t| t.meaning = "harbour".into());
    doc.tables.push(table("s", "zz_big", &["id"]));
    doc.tables[tables].meaning = "x".repeat(40_000);
    doc
}

fn lengthen(table: &mut TableInfo, by: usize) {
    table.meaning = format!("harbour {}", "x".repeat(by));
}

#[test]
fn other_scoring_tables_fill_the_room_left() {
    let mut doc = harbour(6);
    doc.tables.push(table("s", "zz_other", &["id"])); // no score, no link
    doc.tables[5].name = "harbour".into(); // the best, so filled tables are not just the next by name
    doc.tables[5].columns[1].meaning = "quay".into();
    doc.tables[4].columns[1].meaning = "quay".into();

    // four picked, then every other table with a score: highest first
    assert_eq!(named(&doc, &["harbour quay"], BUDGET), ["s.harbour", "s.t5", "s.t1", "s.t2", "s.t3", "s.t4"]);
}

#[test]
fn then_neighbours_fill_it_most_linked_first() {
    let mut doc = harbour(2);
    for name in ["u_one", "v_two", "w_far"] {
        doc.tables.push(table("s", name, &["id", "a", "b"]));
    }
    // v_two is linked to both picked tables, u_one to one; w_far only to a neighbour
    doc.joins = vec![
        join("s.t1.a", "s.t2.id"),
        join("s.u_one.a", "s.t1.id"),
        join("s.v_two.a", "s.t1.id"),
        join("s.v_two.b", "s.t2.id"),
        join("s.w_far.a", "s.u_one.id"),
    ];

    assert_eq!(named(&doc, &["harbour"], BUDGET), ["s.t1", "s.t2", "s.v_two", "s.u_one"]);
}

#[test]
fn filling_stops_at_the_fill_limit() {
    let mut doc = harbour(7);
    for i in [4, 5, 6] {
        lengthen(&mut doc.tables[i], 3000);
    }
    let text = |budget| unwrap_sent(schema_prompt::select(&doc, &[], &["harbour"], false, budget, SendTables::Wide)).knowledge;

    assert_eq!(FILL, 8_000);
    // a budget with far more room is not filled past `FILL`
    assert_eq!(named(&doc, &["harbour"], 30_000), ["s.t1", "s.t2", "s.t3", "s.t4", "s.t5", "s.t6"]);
    assert!(text(30_000).len() <= FILL);
    // and a budget under it is the limit
    assert_eq!(named(&doc, &["harbour"], 5_000), ["s.t1", "s.t2", "s.t3", "s.t4", "s.t5"]);
    assert!(text(5_000).len() <= 5_000);
}

#[test]
fn filling_never_adds_an_excluded_table_or_follows_an_excluded_join() {
    let mut doc = harbour(1);
    doc.tables.push(table("s", "left_out", &["id"]));
    doc.tables[2].meaning = "harbour".into(); // would score
    doc.tables[2].excluded = true;
    for name in ["behind_it", "by_column"] {
        doc.tables.push(table("s", name, &["id", "a"]));
    }
    doc.joins = vec![join("s.left_out.id", "s.t1.id"), join("s.behind_it.a", "s.left_out.id"), join("s.by_column.a", "s.t1.id")];
    doc.tables[4].columns[1].excluded = true;

    assert_eq!(named(&doc, &["harbour"], BUDGET), ["s.t1"]);
}

#[test]
fn a_block_too_big_is_skipped_and_a_smaller_one_sent() {
    let mut doc = harbour(6);
    lengthen(&mut doc.tables[4], 8_500);

    assert_eq!(named(&doc, &["harbour"], BUDGET), ["s.t1", "s.t2", "s.t3", "s.t4", "s.t6"]);
}

/// `parcel`, which the question names, its parent `depot`, the tables given, and `zz_big` so the whole does not fit.
/// Nothing asks for the given tables and no join reaches them: only a written rule can bring one in.
fn ruled(description: &str, others: &[(&str, &str)]) -> KnowledgeModel {
    let mut doc = KnowledgeModel {
        tables: vec![table("s", "parcel", &["id", "a"]), table("s", "depot", &["id"])],
        description: description.into(),
        ..Default::default()
    };
    for (name, meaning) in others {
        let mut other = table("s", name, &["id"]);
        other.meaning = (*meaning).into();
        doc.tables.push(other);
    }
    doc.tables.push(table("s", "zz_big", &["id"]));
    doc.tables.last_mut().unwrap().meaning = "x".repeat(40_000);
    doc.joins = vec![join("s.parcel.a", "s.depot.id")];
    doc.joins[0].kind = "many-to-one".into();
    doc
}

#[test]
fn a_table_a_rule_names_by_phrase_is_sent() {
    let others = [("kurs", "Exchange rates on a date"), ("freight_charge", "")];
    // the second line belongs to the item of the first
    let rules = "## Money\n- The value of a parcel is converted\n  with the exchange rate of its date.";
    let mut doc = ruled(rules, &others);
    // after the picked table, before its parent
    assert_eq!(named(&doc, &["parcel value"], BUDGET), ["s.parcel", "s.kurs", "s.depot"]);

    // a glossary entry is a rule too, and a name names a table as a meaning does
    doc.description.clear();
    doc.glossary = vec![GlossaryTerm {
        term: "carriage".into(),
        meaning: "a parcel value with the freight charge".into(),
        origin: String::new(),
        ..Default::default()
    }];
    assert_eq!(named(&doc, &["parcel value"], BUDGET), ["s.parcel", "s.freight_charge", "s.depot"]);

    // only while the budget lasts
    assert_eq!(named(&doc, &["parcel value"], 1), ["s.parcel"]);
}

#[test]
fn a_rule_sharing_one_word_names_nothing() {
    // the words of two items, of a heading and of a paragraph after a blank line are not put together
    let rules = "Value\n\n- A parcel has an exchange rate.\n- Value is in an exchange rate.\n2. A parcel: exchange rate.\n# Value\nA parcel parcel exchange rate.";
    let doc = ruled(rules, &[("kurs", "Exchange rate")]);

    assert_eq!(named(&doc, &["parcel value"], BUDGET), ["s.parcel", "s.depot"]);
}

#[test]
fn at_most_three_tables_come_from_rules() {
    let others = [
        ("k_one", "Tariff"),         // one word: after every phrase, however much its rule shares
        ("m_two", "Harbour dues"),   // its rule shares two
        ("n_three", "Customs duty"), // shares three
        ("p_four", "Port levy"),     // shares two
        ("q_five", "Storage fee"),   // shares two: the last by name
    ];
    let rules = "- parcel value tariff weight origin\n- parcel value harbour dues\n- parcel value weight customs duty\n\
                 - parcel value port levy\n- parcel value storage fee";
    let doc = ruled(rules, &others);

    assert_eq!(RULE_TABLES, 3);
    assert_eq!(named(&doc, &["parcel value weight origin"], BUDGET), ["s.parcel", "s.n_three", "s.m_two", "s.p_four", "s.depot"]);
}

#[test]
fn an_excluded_table_named_by_a_rule_is_not_sent() {
    let mut doc = ruled("- The value of a parcel uses the exchange rate.", &[("kurs", "Exchange rate")]);
    doc.tables[2].excluded = true;

    assert_eq!(named(&doc, &["parcel value"], BUDGET), ["s.parcel", "s.depot"]);
}

#[test]
fn strict_sends_no_rule_named_or_filled_table() {
    let doc = ruled("- The value of a parcel uses the exchange rate.", &[("kurs", "Exchange rate")]);
    assert_eq!(named_for(&doc, &["parcel value"], BUDGET, SendTables::Strict), ["s.parcel", "s.depot"]);

    // no fifth scoring table, and no neighbour
    let mut doc = harbour(5);
    doc.tables.push(table("s", "u_one", &["id", "a"]));
    doc.joins = vec![join("s.u_one.a", "s.t1.id")];
    assert_eq!(named_for(&doc, &["harbour"], BUDGET, SendTables::Strict), ["s.t1", "s.t2", "s.t3", "s.t4"]);
}

#[test]
fn wide_sends_rule_named_and_filled_tables() {
    let doc = ruled("- The value of a parcel uses the exchange rate.", &[("kurs", "Exchange rate")]);
    assert_eq!(named_for(&doc, &["parcel value"], BUDGET, SendTables::Wide), ["s.parcel", "s.kurs", "s.depot"]);

    let mut doc = harbour(5);
    doc.tables.push(table("s", "u_one", &["id", "a"]));
    doc.joins = vec![join("s.u_one.a", "s.t1.id")];
    let all = ["s.t1", "s.t2", "s.t3", "s.t4", "s.t5", "s.u_one"];
    assert_eq!(named_for(&doc, &["harbour"], BUDGET, SendTables::Wide), all);
}

#[test]
fn whole_sends_a_large_schema_whole_up_to_its_limit() {
    assert_eq!(WHOLE, 18_000);
    let mut doc = harbour(6);
    let size = |doc: &KnowledgeModel| schema_prompt::build(doc, &doc.tables.iter().collect::<Vec<_>>()).len();
    doc.tables[6].meaning = "x".into();
    doc.tables[6].meaning = "x".repeat(WHOLE - size(&doc) + 1);
    assert_eq!(size(&doc), WHOLE);
    let chosen = |doc: &KnowledgeModel, send| {
        let sent = unwrap_sent(schema_prompt::select(doc, &[], &["harbour"], false, BUDGET, send));
        (sent.tables.len(), sent.knowledge)
    };

    let (tables, knowledge) = chosen(&doc, SendTables::Whole);
    assert_eq!((tables, knowledge.len()), (7, WHOLE));
    // the others still narrow it
    assert_eq!(chosen(&doc, SendTables::Wide).0, 6);
    assert_eq!(chosen(&doc, SendTables::Strict).0, 4);

    // one character over, it is what `wide` sends
    doc.tables[6].meaning.push('x');
    assert_eq!(chosen(&doc, SendTables::Whole), chosen(&doc, SendTables::Wide));
}

#[test]
fn shop_is_the_same_bytes_for_every_value() {
    let doc = sample("shop");
    for Question { id, text, .. } in questions("shop", "questions.md") {
        let knowledge = |send| unwrap_sent(schema_prompt::select(&doc, &[], &[&text], false, BUDGET, send)).knowledge;
        let wide = knowledge(SendTables::Wide);
        assert_eq!(knowledge(SendTables::Strict), wide, "{id}");
        assert_eq!(knowledge(SendTables::Whole), wide, "{id}");
    }
}

#[derive(Default)]
struct Score {
    hit: usize,
    of: usize,
    misses: Vec<String>,
}

/// Without a model: every table a reference query names is sent. The numbers are printed (`--nocapture`), for every
/// value of `SendTables`; the limits are on `wide`.
#[test]
fn hard_questions_keep_their_tables() {
    let sets = [("bigshop", "questions.md", 34), ("bigshop", "questions-easy.md", 22), ("shop", "questions.md", 12)];
    let mut scores = Vec::new();
    let mut easy_median = 0;
    // `wide` is judged; `strict` and `whole` are printed only
    for send in [SendTables::Wide, SendTables::Strict, SendTables::Whole] {
        for (name, file, least) in sets {
            let doc = sample(name);
            assert_eq!(doc.tables.len(), if name == "shop" { 6 } else { 69 });
            let all: Vec<&TableInfo> = doc.tables.iter().collect();
            let rules = prompts::rules("PostgreSQL", dbsc_core::DbKind::Postgres.prompt_rules(), ReplyProfile::SqlBlock, false);
            // as `details.promptChars` counts, for a first question with no date word
            let chars = |knowledge: &str, question: &str| {
                format!("{rules}\n\n{knowledge}").encode_utf16().count() + format!("Question: {question}").encode_utf16().count()
            };
            let mut score = Score::default();
            let (mut before, mut after, mut blocks) = (Vec::new(), Vec::new(), Vec::new());
            for Question { id, text, sql } in questions(name, file) {
                let needed = tables_named(&doc, &sql);
                // `shop` Q12 asks what the data cannot say and has no SQL
                assert!(sql.is_empty() == needed.is_empty(), "{id}");
                score.of += 1;
                let chosen = schema_prompt::select(&doc, &[], &[&text], false, BUDGET, send);
                let Choice::Send(chosen) = chosen else {
                    score.misses.push(format!("{id}: asked"));
                    continue;
                };
                let missing: Vec<&str> = needed.into_iter().filter(|n| !chosen.tables.iter().any(|t| t.name == *n)).collect();
                if missing.is_empty() {
                    score.hit += 1;
                } else {
                    score.misses.push(format!("{id}: {}", missing.join(" ")));
                }
                let block = chosen.knowledge.encode_utf16().count();
                // rule 7: only picked and path tables may take it past the budget
                if block > BUDGET {
                    println!("{file} {id}: {block} characters, {} tables", chosen.tables.len());
                }
                blocks.push(block);
                before.push(chars(&schema_prompt::build(&doc, &all), &text));
                after.push(chars(&chosen.knowledge, &text));
            }
            let spread = |values: &mut Vec<usize>| {
                values.sort_unstable();
                let middle = (values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2;
                format!("median {middle}, largest {}", values[values.len() - 1])
            };
            println!("{send:?} {name} {file}: {} of {}, misses {:?}", score.hit, score.of, score.misses);
            println!("  prompt characters before: {}; after: {}", spread(&mut before), spread(&mut after));
            if file == "questions-easy.md" {
                // `spread` has sorted them
                if send == SendTables::Wide {
                    easy_median = (after[(after.len() - 1) / 2] + after[after.len() / 2]) / 2;
                }
            }
            println!("  knowledge block after: {}", spread(&mut blocks));
            if send == SendTables::Wide {
                assert!(blocks.iter().all(|b| *b <= BUDGET), "a block is over the budget (rule 7 only)");
            }
            if send == SendTables::Wide {
                scores.push((file, score, least));
            }
        }
    }
    assert_eq!(scores.iter().map(|(_, s, _)| s.of).collect::<Vec<_>>(), [36, 22, 12]);
    // About 2,800 tokens: a simple question on a large schema stays small. Size wins over recall.
    assert!(easy_median <= 9_200, "bigshop-easy median prompt is {easy_median} characters");
    for (file, score, least) in scores {
        assert!(score.hit >= least, "{file}: {} of {}, {least} needed; misses {:?}", score.hit, score.of, score.misses);
    }
}
