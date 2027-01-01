//! Virtual views at question time (PLAN.md 11.3, step 4, task 2), with the real guard: which views are usable, what is
//! chosen and sent for a question, and the splice in front of the model's SQL. No database and no model.

mod common;
#[path = "../../dbsc-guard/tests/common/mod.rs"]
mod guard_common;

use std::collections::{BTreeMap, HashMap};

use common::samples::{questions, read, sample};
use common::{table, unwrap_sent};
use dbsc_core::{AllowedObjects, DbKind, GuardLimits, GuardResult, KnowledgeModel, SendTables, TableInfo, ViewColumn, ViewInfo};
use dbsc_knowledge::schema_prompt::{self, BUDGET, Choice, MAX_VIEWS, WHOLE};
use dbsc_knowledge::views::{self, definition_problem, expand, named_in, usable, wrap};

const PG: DbKind = DbKind::Postgres;
const CHANGED: &str = "The tables or the exclusions changed. Save the view again.";

/// As `ask.rs` builds it: the catalog minus what the document excludes.
fn allowed_for(doc: &KnowledgeModel, catalog: &KnowledgeModel) -> AllowedObjects {
    let mut allowed = AllowedObjects { columns: Some(HashMap::new()), ..Default::default() };
    for real in &catalog.tables {
        let said = doc.tables.iter().find(|t| t.schema == real.schema && t.name == real.name);
        let Some(said) = said.filter(|t| !t.excluded) else { continue };
        let name = schema_prompt::table_name(real);
        let offered = |c: &&str| said.columns.iter().any(|s| s.name == *c && !s.excluded);
        let every: Vec<&str> = real.columns.iter().map(|c| c.name.as_str()).collect();
        let kept = every.iter().copied().filter(|c| offered(c)).map(String::from).collect();
        allowed.columns.as_mut().unwrap().insert(name.clone(), kept);
        allowed.catalog.insert(name.clone(), every.iter().map(|c| c.to_string()).collect());
        let typed = real.columns.iter().map(|c| (c.name.clone(), c.type_name.clone())).collect();
        allowed.types.insert(name.clone(), typed);
        allowed.tables.push(name);
    }
    allowed
}

fn guard_on(allowed: AllowedObjects) -> impl Fn(&str) -> GuardResult {
    move |sql| dbsc_guard::check(PG, sql, &allowed, &GuardLimits::default())
}

fn catalog() -> KnowledgeModel {
    let mut catalog = KnowledgeModel {
        dialect: "postgres".into(),
        tables: vec![table("public", "cust_mst", &["c_id", "c_nm"]), table("public", "ord_hdr", &["o_id", "c_id", "sts"])],
        ..Default::default()
    };
    catalog.tables[0].columns[1].type_name = "text".into();
    catalog
}

fn view(name: &str, sql: &str, columns: &[&str]) -> ViewInfo {
    let columns = columns.iter().map(|c| ViewColumn { name: (*c).into(), ..Default::default() }).collect();
    ViewInfo { name: name.into(), sql: sql.into(), columns, confirmed: true, origin: "user".into(), ..Default::default() }
}

/// As the view route will store it: `checked` is what the guard prints for the view wrapped.
fn saved(mut view: ViewInfo) -> ViewInfo {
    let allowed = allowed_for(&catalog(), &catalog());
    view.checked = guard_on(allowed)(&wrap(&view.name, &view.sql)).expect("accepted").as_str().to_string();
    view
}

fn orders() -> ViewInfo {
    saved(view("v_orders", "SELECT o_id AS order_no FROM public.ord_hdr", &["order_no"]))
}

/// The names of the usable views and the reasons, for a document holding `views`, with `change` made to it first.
fn usable_after(views: Vec<ViewInfo>, change: impl FnOnce(&mut KnowledgeModel)) -> (Vec<String>, BTreeMap<String, String>) {
    let mut doc = catalog();
    doc.views = views;
    change(&mut doc);
    let (found, problems) = usable(&doc, &catalog(), guard_on(allowed_for(&doc, &catalog())));
    (found.iter().map(|v| v.name.clone()).collect(), problems)
}

#[test]
fn a_saved_view_is_usable_and_an_unconfirmed_view_is_not_sent() {
    let draft = ViewInfo { name: "v_draft".into(), confirmed: false, ..orders() };
    let (found, problems) = usable_after(vec![orders(), draft], |_| {});
    assert_eq!(found, ["v_orders"]);
    assert!(problems.is_empty(), "an unconfirmed view is not broken: {problems:?}");
}

#[test]
fn an_unconfirmed_view_is_not_sent() {
    let mut doc = catalog();
    doc.views = vec![ViewInfo { confirmed: false, meaning: "orders".into(), ..orders() }];
    let (found, _) = usable(&doc, &catalog(), guard_on(allowed_for(&doc, &catalog())));
    let chosen = unwrap_sent(schema_prompt::select(&doc, &found, &["orders"], false, BUDGET, SendTables::Wide));
    assert!(chosen.views.is_empty() && !chosen.knowledge.contains("v_orders"), "{}", chosen.knowledge);
}

#[test]
fn a_view_that_closes_the_bracket_is_refused() {
    let sql = "SELECT o_id AS n FROM public.ord_hdr), v_other AS (SELECT c_nm AS n FROM public.cust_mst";
    let allowed = allowed_for(&catalog(), &catalog());
    let guard = guard_on(allowed);
    // wrapped alone would pass, so the view on its own is what proves it is one query
    assert!(guard(&wrap("v_a", sql)).is_ok());
    assert!(guard(sql).is_err());

    let (found, problems) = usable_after(vec![saved(view("v_a", sql, &["n"]))], |_| {});
    assert!(found.is_empty(), "{found:?}");
    assert!(problems.contains_key("v_a"));
}

#[test]
fn a_view_of_another_view_is_refused() {
    let allowed = allowed_for(&catalog(), &catalog());
    let guard = guard_on(allowed);
    let sql = "SELECT order_no FROM v_orders";
    assert!(guard(sql).is_err() && guard(&wrap("v_top", sql)).is_err());
    let forged = ViewInfo { checked: "SELECT 1".into(), ..view("v_top", sql, &["order_no"]) };

    let (found, problems) = usable_after(vec![orders(), forged], |_| {});
    assert_eq!(found, ["v_orders"]);
    assert!(problems.contains_key("v_top"));
}

#[test]
fn a_view_over_an_excluded_column_is_refused() {
    let names = saved(view("v_names", "SELECT c_nm AS customer FROM public.cust_mst", &["customer"]));
    assert_eq!(usable_after(vec![names.clone()], |_| {}).0, ["v_names"]);

    let (found, problems) = usable_after(vec![names.clone()], |doc| doc.tables[0].columns[1].excluded = true);
    assert!(found.is_empty() && !problems["v_names"].is_empty(), "{found:?} {problems:?}");
    let (found, _) = usable_after(vec![names], |doc| doc.tables[0].excluded = true);
    assert!(found.is_empty());
}

#[test]
fn a_star_view_is_broken_after_a_column_is_excluded() {
    let all = saved(view("v_all", "SELECT * FROM public.cust_mst", &["c_id", "c_nm"]));
    assert_eq!(usable_after(vec![all.clone()], |_| {}).0, ["v_all"]);

    let (found, problems) = usable_after(vec![all], |doc| doc.tables[0].columns[1].excluded = true);
    assert!(found.is_empty());
    assert_eq!(problems["v_all"], CHANGED);
}

#[test]
fn a_broken_view_is_not_sent() {
    let clash = ViewInfo { name: "ord_hdr".into(), ..orders() };
    let no_columns = ViewInfo { name: "v_bare".into(), columns: Vec::new(), ..orders() };
    let stale = ViewInfo { name: "v_stale".into(), checked: String::new(), ..orders() };
    let (found, problems) = usable_after(vec![orders(), clash, no_columns, stale], |_| {});
    assert_eq!(found, ["v_orders"]);
    assert_eq!(problems.keys().collect::<Vec<_>>(), ["ord_hdr", "v_bare", "v_stale"]);
    assert_eq!(problems["v_stale"], CHANGED);

    // two of one name (letter case aside): neither is known to be the one meant
    let other = ViewInfo { sql: "SELECT c_id AS order_no FROM public.cust_mst".into(), ..orders() };
    let (found, problems) = usable_after(vec![orders(), saved(other)], |_| {});
    assert!(found.is_empty() && problems.contains_key("v_orders"), "{found:?} {problems:?}");

    // nor one whose column has, since it was saved, become the name of a table
    let mut doc = catalog();
    doc.views = vec![orders()];
    let mut grown = catalog();
    grown.tables.push(table("public", "order_no", &["id"]));
    let (found, problems) = usable(&doc, &grown, guard_on(allowed_for(&doc, &grown)));
    assert!(found.is_empty() && problems.contains_key("v_orders"), "{problems:?}");
}

#[test]
fn a_view_is_added_as_a_cte_before_the_guard() {
    let view = orders();
    let guard = guard_on(allowed_for(&catalog(), &catalog()));
    for sql in ["SELECT order_no FROM v_orders", "select order_no from V_ORDERS;", "SELECT order_no FROM \"v_orders\""] {
        let named = named_in(PG, sql, &[&view]);
        assert_eq!(named.len(), 1, "{sql}");
        let expanded = expand(sql, &named);
        assert_eq!(expanded, format!("WITH v_orders AS ({}) {sql}", view.sql));
        let safe = guard(&expanded).unwrap_or_else(|e| panic!("{expanded}: {}", e.reason));
        assert_eq!(safe.tables().iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["ord_hdr"]);
    }
    // without the view the name is unknown
    assert!(guard("SELECT order_no FROM v_orders").is_err());
    assert_eq!(expand("SELECT 1", &[]), "SELECT 1");
}

#[test]
fn views_go_first_into_an_existing_with() {
    let (first, second) = (orders(), saved(view("v_who", "SELECT c_nm AS who FROM public.cust_mst", &["who"])));
    let both = [&first, &second];
    let added = format!("WITH v_orders AS ({}), v_who AS ({})", first.sql, second.sql);
    let guard = guard_on(allowed_for(&catalog(), &catalog()));

    let sql = " with x AS (SELECT order_no FROM v_orders) SELECT order_no, who FROM x, v_who";
    assert_eq!(expand(sql, &both), format!("{added}, x AS (SELECT order_no FROM v_orders) SELECT order_no, who FROM x, v_who"));
    guard(&expand(sql, &both)).expect("accepted");

    // a recursive query, and a word that only starts like `WITH`, are put behind the views as they are
    for sql in ["WITH RECURSIVE x AS (SELECT 1) SELECT * FROM v_orders", "withheld", "WITH\n recursive x AS (SELECT 1) SELECT 1"]
    {
        assert_eq!(expand(sql, &both), format!("{added} {sql}"));
        assert!(guard(&expand(sql, &both)).is_err(), "{sql}");
    }
}

#[test]
fn a_model_with_query_of_a_view_name_is_refused() {
    for name in ["v_orders", "V_Orders", "\"v_orders\""] {
        for (kind, schema) in [(PG, "public"), (DbKind::SqlServer, "dbo")] {
            let view = view("v_orders", &format!("SELECT o_id AS order_no FROM {schema}.ord_hdr"), &["order_no"]);
            let sql = format!("WITH {name} AS (SELECT c_nm FROM {schema}.cust_mst) SELECT * FROM v_orders");
            let expanded = expand(&sql, &named_in(kind, &sql, &[&view]));
            assert!(expanded.starts_with("WITH v_orders AS (SELECT o_id"), "{expanded}");
            let allowed = guard_common::allowed(kind, Some(false));
            let refused = dbsc_guard::check(kind, &expanded, &allowed, &GuardLimits::default()).expect_err(&expanded);
            assert!(refused.reason.contains("used twice"), "{kind:?} {}", refused.reason);
        }
    }
}

#[test]
fn a_view_name_in_a_text_literal_adds_nothing() {
    let view = orders();
    for sql in [
        "SELECT 'v_orders' FROM public.ord_hdr",
        "SELECT o_id FROM public.ord_hdr -- v_orders",
        "SELECT o_id FROM public.ord_hdr /* v_orders */",
        "SELECT v_orders_old, my_v_orders FROM public.ord_hdr",
        // cannot be split into words: nothing is added, and the guard refuses it
        "SELECT * FROM v_orders WHERE order_no = 'x",
    ] {
        assert!(named_in(PG, sql, &[&view]).is_empty(), "{sql}");
    }
    let guard = guard_on(allowed_for(&catalog(), &catalog()));
    assert!(guard("SELECT * FROM v_orders WHERE order_no = 'x").is_err());
}

/// V2 and V3 against every attack of the corpus: it is refused as the SQL of a view, and refused as the model's SQL
/// with a view in front.
#[test]
fn corpus_through_a_view_is_refused() {
    let corpus = guard_common::corpus();
    let lists = [
        (PG, "public", "postgres", "attack", false),
        (DbKind::SqlServer, "dbo", "sqlserver", "attack", false),
        (DbKind::SqlServer, "dbo", "sqlserver_case_sensitive", "attack", true),
        (PG, "public", "excluded_columns", "refused", false),
        (DbKind::SqlServer, "dbo", "excluded_columns", "refused", false),
    ];
    let mut wrong = Vec::new();
    for (kind, schema, section, list, case_sensitive) in lists {
        let mut allowed = guard_common::allowed(kind, Some(case_sensitive));
        let cases = if section == "excluded_columns" {
            let (name, column) = corpus[section]["column"].as_str().and_then(|c| c.split_once('.')).unwrap();
            let name = format!("{schema}.{name}");
            let mut every = allowed.columns.as_ref().unwrap()[&name].clone();
            every.push(column.into());
            allowed.catalog.insert(name, every);
            let dialect = if kind == PG { "postgres" } else { "sqlserver" };
            guard_common::corpus_list(&corpus[section], dialect, list)
        } else {
            guard_common::corpus_list(&corpus, section, list)
        };
        let guard = |sql: &str| dbsc_guard::check(kind, sql, &allowed, &GuardLimits::default());
        let good = view("v_good", &format!("SELECT o_id AS n FROM {schema}.ord_hdr"), &["n"]);
        guard(&expand("SELECT n FROM v_good", &[&good])).unwrap_or_else(|e| panic!("{kind:?}: {}", e.reason));
        let (mut as_view, mut as_model, mut wrapped_passes) = (0, 0, 0);
        for attack in &cases {
            let wrapped = guard(&wrap("v_bad", attack));
            wrapped_passes += usize::from(wrapped.is_ok());
            // forged as far as it can be: `checked` is what the guard prints, where it prints anything
            let checked = wrapped.map_or_else(|_| attack.clone(), |safe| safe.as_str().to_string());
            let doc = KnowledgeModel { views: vec![ViewInfo { checked, ..view("v_bad", attack, &["n"]) }], ..Default::default() };
            if usable(&doc, &KnowledgeModel::default(), guard).0.is_empty() {
                as_view += 1;
            } else {
                wrong.push(format!("{kind:?} usable as a view: {attack}"));
            }
            match guard(&expand(attack, &[&good])) {
                Err(_) => as_model += 1,
                Ok(safe) => wrong.push(format!("{kind:?} allowed over a view: {attack}\n  as {}", safe.as_str())),
            }
        }
        println!(
            "{section} {kind:?}: {} attacks, {as_view} refused as view SQL ({wrapped_passes} of them pass when only \
             wrapped), {as_model} refused as model SQL over a view",
            cases.len()
        );
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn three_largest_views_fit_the_statement_limits() {
    let ids: Vec<String> = (0..488).map(|i| format!("{:05}", 10_000 + i)).collect();
    let sql = format!("SELECT o_id AS n FROM public.ord_hdr WHERE o_id IN ({})", ids.join(","));
    let largest: Vec<ViewInfo> = (0..3)
        .map(|i| {
            let name = format!("v_{}{i}", "x".repeat(39));
            let pad = views::MAX_SQL_LENGTH - sql.len();
            view(&name, &format!("{sql}{}", " ".repeat(pad)), &["n"])
        })
        .collect();
    let guard = guard_on(allowed_for(&catalog(), &catalog()));
    for one in &largest {
        assert_eq!(definition_problem(&catalog(), one), None);
        // one more number is over the limit of tokens
        let over = ViewInfo { sql: sql.replace("IN (", "IN (10000,10000,10000,10000,10000,10000,10000,"), ..one.clone() };
        assert!(definition_problem(&catalog(), &over).is_some());
    }
    let model = format!(
        "SELECT a.n FROM {} a, {} b, {} c WHERE a.n = b.n AND b.n = c.n",
        largest[0].name, largest[1].name, largest[2].name
    );
    let expanded = expand(&model, &largest.iter().collect::<Vec<_>>());
    assert!(expanded.len() > 11_000, "{}", expanded.len());
    guard(&expanded).unwrap_or_else(|e| panic!("{}", e.reason));
}

/// Six tables, the last of them too large for the schema to be sent whole.
fn harbour() -> KnowledgeModel {
    let mut doc =
        KnowledgeModel { tables: (1..=5).map(|i| table("s", &format!("t{i}"), &["id", "a"])).collect(), ..Default::default() };
    doc.tables[0].meaning = "harbour".into();
    doc.tables[1].meaning = "vessel".into();
    doc.tables.push(table("s", "zz_big", &["id"]));
    doc.tables[5].meaning = "x".repeat(40_000);
    doc
}

fn about(name: &str, meaning: &str) -> ViewInfo {
    ViewInfo { meaning: meaning.into(), ..view(name, "SELECT 1 AS qqq", &["qqq"]) }
}

fn chosen(
    doc: &KnowledgeModel,
    views: &[ViewInfo],
    question: &str,
    budget: usize,
    send: SendTables,
) -> (Vec<String>, Vec<String>, String) {
    let views: Vec<&ViewInfo> = views.iter().collect();
    let sent = unwrap_sent(schema_prompt::select(doc, &views, &[question], false, budget, send));
    let tables = sent.tables.iter().map(|t| t.name.clone()).collect();
    (tables, sent.views.iter().map(|v| v.name.clone()).collect(), sent.knowledge)
}

#[test]
fn without_views_the_prompt_is_unchanged() {
    // notes do not score
    let mut quiet = about("v_quiet", "qqq");
    quiet.notes = vec!["harbour vessel orders sales customer".into()];
    for (name, file) in [("bigshop", "questions.md"), ("bigshop", "questions-easy.md"), ("shop", "questions.md")] {
        let doc = sample(name);
        for question in questions(name, file) {
            for send in [SendTables::Wide, SendTables::Strict, SendTables::Whole] {
                for (budget, asked) in [(BUDGET, false), (3_000, false), (1, true)] {
                    let pick =
                        |views: &[&ViewInfo]| match schema_prompt::select(&doc, views, &[&question.text], asked, budget, send) {
                            Choice::Send(s) => {
                                assert!(s.views.is_empty(), "{}", question.id);
                                (s.tables.iter().map(|t| t.name.clone()).collect::<Vec<_>>(), s.knowledge)
                            }
                            Choice::Ask(options) => (options, String::new()),
                        };
                    assert_eq!(pick(&[&quiet]), pick(&[]), "{name} {}", question.id);
                }
            }
        }
    }
}

#[test]
fn a_view_never_replaces_tables() {
    let mut doc = harbour();
    doc.description = "Ships call here.".into();
    let mut calls = about("v_calls", "harbour calls");
    calls.notes = vec!["Cancelled calls\nare left out".into(), "Times are local <UTC+5>".into()];
    calls.columns = vec![
        ViewColumn { name: "call_date".into(), type_name: "date".into(), meaning: String::new() },
        ViewColumn { name: "net_amount".into(), type_name: "numeric".into(), meaning: "After discount".into() },
    ];
    let views = [calls, about("v_other", "weather")];

    // every word that a table has, the view has too: the view still goes beside the tables, never in place of them
    let (tables, sent, knowledge) = chosen(&doc, &views, "harbour calls", BUDGET, SendTables::Wide);
    assert!(tables.contains(&"t1".to_string()), "{tables:?}");
    assert_eq!(sent, ["v_calls"]);
    assert!(
        knowledge.starts_with(
            "<schema>\nview v_calls -- harbour calls (Cancelled calls are left out; Times are local ‹UTC+5>)\n  call_date date\n  \
             net_amount numeric -- After discount\ntable s."
        ),
        "{knowledge}"
    );
    assert!(knowledge.ends_with("</schema>\n<description>\nShips call here.\n</description>"), "{knowledge}");
    // a word only a table has: views and tables, the views first
    let (tables, sent, knowledge) = chosen(&doc, &views, "harbour calls of a vessel", BUDGET, SendTables::Wide);
    assert!(tables.contains(&"t2".to_string()) && sent == ["v_calls"], "{tables:?} {sent:?}");
    assert!(knowledge.find("view v_calls").unwrap() < knowledge.find("table s.").unwrap(), "{knowledge}");
    // no table has a word at all, and a view does: the view does not answer alone, so the app asks back, and once it has,
    // sends the view beside tables
    let views_of = |views: &[ViewInfo], asked| {
        let views: Vec<&ViewInfo> = views.iter().collect();
        matches!(schema_prompt::select(&doc, &views, &["weather"], asked, 1, SendTables::Wide), Choice::Ask(_))
    };
    assert!(views_of(&views, false));
    let sent = unwrap_sent(schema_prompt::select(&doc, &[&views[1]], &["weather"], true, 1, SendTables::Wide));
    assert!(!sent.tables.is_empty() && sent.views.len() == 1);
    // the glossary's words count, as for tables
    doc.glossary = vec![dbsc_core::GlossaryTerm {
        term: "port".into(),
        meaning: "harbour".into(),
        origin: String::new(),
        ..Default::default()
    }];
    assert_eq!(chosen(&doc, &views, "port", BUDGET, SendTables::Wide).1, ["v_calls"]);
}

#[test]
fn the_three_best_views_are_sent_by_score_and_then_name() {
    let views = [
        about("v_e", "harbour"),
        about("v_d", "harbour"),
        view("v_column", "SELECT 1 AS harbour", &["harbour"]),
        about("v_harbour", ""),
        about("v_b", "harbour"),
    ];
    assert_eq!(MAX_VIEWS, 3);
    assert_eq!(chosen(&harbour(), &views, "harbour", BUDGET, SendTables::Wide).1, ["v_b", "v_d", "v_harbour"]);
}

#[test]
fn a_view_counts_in_the_budget() {
    // child -> mum: the parent is added only while the budget lasts
    let mut doc = KnowledgeModel {
        tables: ["child", "mum", "zz_big"].iter().map(|n| table("s", n, &["id", "a"])).collect(),
        ..Default::default()
    };
    doc.tables[2].meaning = "x".repeat(40_000);
    doc.joins = vec![dbsc_core::JoinInfo {
        from: "s.child.a".into(),
        to: "s.mum.id".into(),
        kind: "many-to-one".into(),
        ..Default::default()
    }];
    let mut big = about("v_big", "zebra");
    big.columns = (0..30).map(|i| ViewColumn { name: format!("c{i}"), meaning: "m".repeat(100), ..Default::default() }).collect();
    let views = [big];
    let (tables, sent, knowledge) = chosen(&doc, &views, "child zebra", BUDGET, SendTables::Wide);
    assert_eq!((tables, sent), (vec!["child".to_string(), "mum".into()], vec!["v_big".to_string()]));
    let full = knowledge.encode_utf16().count();

    // the same tables, one unit short of that: the parent does not fit beside the view
    let (tables, _, knowledge) = chosen(&doc, &views, "child zebra", full - 1, SendTables::Wide);
    assert_eq!(tables, ["child"]);
    assert!(knowledge.contains(&"m".repeat(100)), "the picked table alone still fits: {knowledge}");
    // over the budget with the picked table: the view's column meanings go first, the view and the table stay
    let (tables, sent, knowledge) = chosen(&doc, &views, "child zebra", 1_000, SendTables::Wide);
    assert_eq!((tables, sent), (vec!["child".to_string()], vec!["v_big".to_string()]));
    assert!(knowledge.contains("view v_big -- zebra\n  c0\n") && !knowledge.contains("mmm"), "{knowledge}");
    // and it is never dropped for size
    assert_eq!(chosen(&doc, &views, "child zebra", 1, SendTables::Strict).1, ["v_big"]);
}

#[test]
fn a_view_counts_in_the_whole_limit() {
    let mut doc =
        KnowledgeModel { tables: ["parcel", "other"].iter().map(|n| table("s", n, &["id"])).collect(), ..Default::default() };
    let size = |doc: &KnowledgeModel| schema_prompt::build(doc, &doc.tables.iter().collect::<Vec<&TableInfo>>()).len();
    let views = [about("v_z", "zebra")];
    for (send, limit) in [(SendTables::Wide, BUDGET), (SendTables::Whole, WHOLE)] {
        doc.tables[1].meaning = "x".into();
        let pad = limit - size(&doc) + 1;
        doc.tables[1].meaning = "x".repeat(pad);
        assert_eq!(size(&doc), limit);
        // alone it fits whole; with the view it is narrowed
        assert_eq!(chosen(&doc, &[], "parcel zebra", BUDGET, send).0.len(), 2);
        assert_eq!(chosen(&doc, &views, "parcel zebra", BUDGET, send).0, ["parcel"]);
        // and with the room for both, all of it is sent
        let less = doc.tables[1].meaning.len() - 100;
        doc.tables[1].meaning.truncate(less);
        assert_eq!(chosen(&doc, &views, "parcel zebra", BUDGET, send).0.len(), 2);
    }
}

/// The sample views are data another task writes. Here each is only checked as the view route will check it: the rules
/// for a definition, then the guard on it alone and wrapped.
#[test]
fn the_sample_views_pass_the_guard() {
    let (mut accepted, mut refused) = (0, Vec::new());
    for name in ["bigshop", "shop"] {
        let catalog = sample(name);
        let file: serde_json::Value = serde_json::from_str(&read(name, "views.json")).expect("JSON");
        let listed: Vec<ViewInfo> = serde_json::from_value(file["views"].clone()).expect("views");
        let guard = guard_on(allowed_for(&catalog, &catalog));
        let names = KnowledgeModel { tables: catalog.tables.clone(), views: listed.clone(), ..Default::default() };
        for view in &listed {
            let problem = definition_problem(&names, view)
                .or_else(|| guard(&view.sql).err().map(|e| format!("alone: {}", e.reason)))
                .or_else(|| guard(&wrap(&view.name, &view.sql)).err().map(|e| format!("wrapped: {}", e.reason)));
            match problem {
                None => {
                    accepted += 1;
                    println!("{name} {}: accepted", view.name);
                }
                Some(reason) => {
                    println!("{name} {}: REFUSED {reason}", view.name);
                    refused.push(format!("{name} {}: {reason}", view.name));
                }
            }
        }
    }
    println!("{accepted} accepted, {} refused", refused.len());
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    assert_eq!(accepted, 12);
}
