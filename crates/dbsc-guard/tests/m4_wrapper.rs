//! ADR 0004, M4: the PostgreSQL wrapper that cuts large cells in the server. It is made from a `SafeSql`, fixed words
//! and column names, and every name is written by the printer's own quoting.

use dbsc_core::{AllowedObjects, DbKind, GuardLimits, SafeSql};
use dbsc_guard::{Cut, cut_large_cells};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

fn safe(sql: &str) -> SafeSql {
    let allowed = AllowedObjects {
        tables: vec!["public.cust_mst".into()],
        columns: Some([("public.cust_mst".to_string(), vec!["c_id".to_string(), "c_nm".to_string()])].into()),
        ..AllowedObjects::default()
    };
    dbsc_guard::check(DbKind::Postgres, sql, &allowed, &GuardLimits::default()).expect("allowed")
}

#[test]
fn m4_the_wrapper_cuts_the_marked_columns_only() {
    let inner = safe("SELECT c_nm, c_id, c_nm AS raw FROM cust_mst ORDER BY c_id");
    let wrapped = cut_large_cells(&inner, &[("c_nm", Cut::Text), ("c_id", Cut::No), ("raw", Cut::Bytes)]);
    assert_eq!(
        wrapped.as_str(),
        format!(
            "SELECT pg_catalog . left ( CAST ( \"r\" . \"c1\" AS TEXT ) , 2001 ) AS \"c_nm\" , \"r\" . \"c2\" AS \"c_id\" , \
             pg_catalog . substring ( \"r\" . \"c3\" , 1 , 65 ) AS \"raw\" FROM ( {} ) AS \"r\" ( \"c1\" , \"c2\" , \"c3\" )",
            inner.as_str()
        )
    );
    assert_eq!(wrapped.tables(), inner.tables(), "the check before a run sees the same tables");
}

#[test]
fn m4_nothing_to_cut_leaves_the_statement_alone() {
    let inner = safe("SELECT c_id FROM cust_mst");
    assert_eq!(cut_large_cells(&inner, &[("c_id", Cut::No)]).as_str(), inner.as_str());
    assert_eq!(cut_large_cells(&inner, &[]).as_str(), inner.as_str());
}

#[test]
fn m4_a_column_name_cannot_leave_its_quotes() {
    let inner = safe("SELECT c_nm FROM cust_mst");
    for name in [
        "a\"b",
        "x\" , pg_read_file ( 'f' ) AS \"y",
        "x\" FROM pg_shadow --",
        "\"",
        "\"\"",
        "a\\\" ; DROP TABLE cust_mst ; --",
        "?column?",
        "/* c */",
        "line\nbreak",
    ] {
        let wrapped = cut_large_cells(&inner, &[(name, Cut::Text)]);
        let statements = Parser::parse_sql(&PostgreSqlDialect {}, wrapped.as_str()).expect(name);
        let [Statement::Query(query)] = statements.as_slice() else { panic!("{name}: {statements:?}") };
        let sqlparser::ast::SetExpr::Select(select) = query.body.as_ref() else { panic!("{name}") };
        assert_eq!((select.projection.len(), select.from.len()), (1, 1), "{name}");
        let sqlparser::ast::SelectItem::ExprWithAlias { alias, .. } = &select.projection[0] else { panic!("{name}") };
        assert_eq!(alias.value, name);
    }
}
