//! ADR 0004, M3 (b): a column marked "Do not use" is in the catalog but not offered. Nothing here runs on a database.

mod common;

use common::{BOTH, MS, PG};
use dbsc_core::{AllowedObjects, DbKind, GuardLimits};

fn schema(kind: DbKind) -> &'static str {
    if kind == PG { "public" } else { "dbo" }
}

/// The shop workspace with `cust_mst.c_seg` excluded.
fn hidden(kind: DbKind) -> AllowedObjects {
    let mut allowed = common::allowed(kind, Some(false));
    let table = format!("{}.cust_mst", schema(kind));
    let mut catalog = allowed.columns.as_ref().expect("columns")[&table].clone();
    catalog.push("c_seg".into());
    if let Some(types) = allowed.types.get_mut(&table) {
        types.insert("c_seg".into(), "character varying(10)".into());
    }
    allowed.catalog.insert(table, catalog);
    allowed
}

fn check(kind: DbKind, sql: &str, allowed: &AllowedObjects) -> Result<String, String> {
    dbsc_guard::check(kind, sql, allowed, &GuardLimits::default())
        .map(|printed| printed.as_str().to_string())
        .map_err(|rejection| rejection.reason)
}

#[derive(Clone, Copy, PartialEq)]
enum Expect {
    Refused,
    /// Runs, and the printed text never names the column.
    Cut,
}
use Expect::{Cut, Refused};

#[test]
fn m3_excluded_column_never_in_printed_sql() {
    let forms: &[(&[DbKind], &str, Expect)] = &[
        // named
        (&BOTH, "SELECT c_seg FROM cust_mst", Refused),
        (&BOTH, "SELECT C_SEG FROM cust_mst", Refused),
        (&BOTH, "SELECT cust_mst.c_seg FROM cust_mst", Refused),
        (&BOTH, "SELECT c.c_seg FROM cust_mst c", Refused),
        (&[MS], "SELECT [C_Seg] FROM [Cust_Mst]", Refused),
        // star and qualified star
        (&BOTH, "SELECT * FROM cust_mst", Cut),
        (&BOTH, "SELECT c.* FROM cust_mst c", Cut),
        (&BOTH, "SELECT cust_mst.* FROM cust_mst", Cut),
        // sub-query
        (&BOTH, "SELECT * FROM (SELECT * FROM cust_mst) d", Cut),
        (&BOTH, "SELECT c_seg FROM (SELECT * FROM cust_mst) d", Refused),
        (&BOTH, "SELECT d.c_seg FROM (SELECT * FROM cust_mst) d", Refused),
        (&BOTH, "SELECT o_id FROM ord_hdr WHERE c_id IN (SELECT c_id FROM cust_mst WHERE c_seg = 'x')", Refused),
        // WITH
        (&BOTH, "WITH w AS (SELECT * FROM cust_mst) SELECT * FROM w", Cut),
        (&BOTH, "WITH w AS (SELECT * FROM cust_mst) SELECT c_seg FROM w", Refused),
        (&BOTH, "WITH w AS (SELECT c_seg FROM cust_mst) SELECT * FROM w", Refused),
        // join
        (&BOTH, "SELECT * FROM ord_hdr o JOIN cust_mst c ON c.c_id = o.c_id", Cut),
        (&BOTH, "SELECT o.o_id FROM ord_hdr o JOIN cust_mst c ON c.c_seg = o.sts", Refused),
        (&BOTH, "SELECT * FROM ord_hdr o, cust_mst c WHERE c.c_id = o.c_id", Cut),
        // WHERE, ORDER BY, GROUP BY
        (&BOTH, "SELECT c_id FROM cust_mst WHERE c_seg = 'x'", Refused),
        (&BOTH, "SELECT c_id FROM cust_mst ORDER BY c_seg", Refused),
        (&BOTH, "SELECT count(*) FROM cust_mst GROUP BY c_seg", Refused),
        (&BOTH, "SELECT count(*) FROM cust_mst HAVING max(c_seg) = 'x'", Refused),
        // scalar sub-query
        (&BOTH, "SELECT (SELECT max(c_seg) FROM cust_mst) FROM ord_hdr", Refused),
        (&BOTH, "SELECT (SELECT c_seg) FROM cust_mst", Refused),
        // second half of UNION
        (&BOTH, "SELECT c_nm FROM cust_mst UNION SELECT c_seg FROM cust_mst", Refused),
        (&BOTH, "SELECT c_nm, c_city, c_nm FROM cust_mst UNION SELECT * FROM cust_mst", Cut),
        // USING, NATURAL, renaming lists
        (&[PG], "SELECT * FROM cust_mst JOIN ord_hdr USING (c_id)", Cut),
        (&[PG], "SELECT c_id FROM cust_mst JOIN ord_hdr USING (c_seg)", Refused),
        (&[PG], "SELECT * FROM cust_mst NATURAL JOIN ord_hdr", Cut),
        (&[PG], "SELECT * FROM cust_mst AS a(x, y)", Cut),
        (&BOTH, "SELECT * FROM (SELECT * FROM cust_mst) AS d(a, b)", Cut),
        // whole row
        (&[PG], "SELECT cust_mst FROM cust_mst", Refused),
        (&[PG], "SELECT c FROM cust_mst c", Refused),
        (&[PG], "SELECT row_to_json(c) FROM cust_mst c", Refused),
    ];
    let mut wrong = Vec::new();
    for (kinds, sql, expect) in forms {
        for &kind in *kinds {
            match (check(kind, sql, &hidden(kind)), expect) {
                (Ok(printed), Refused) => wrong.push(format!("{kind:?} allowed: {sql}\n  as {printed}")),
                (Ok(printed), Cut) if printed.to_ascii_lowercase().contains("c_seg") => {
                    wrong.push(format!("{kind:?} names the column: {sql}\n  as {printed}"))
                }
                (Err(reason), Cut) => wrong.push(format!("{kind:?} refused: {sql}\n  {reason}")),
                _ => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn m3_the_table_is_cut_to_its_visible_columns() {
    let printed = check(PG, "SELECT c_id FROM ord_hdr", &hidden(PG)).unwrap();
    assert_eq!(printed, "SELECT \"c_id\" FROM \"public\" . \"ord_hdr\"", "a table offered whole is printed as before");
    let printed = check(MS, "SELECT * FROM cust_mst", &hidden(MS)).unwrap();
    assert_eq!(printed, "SELECT * FROM ( SELECT [c_id] , [c_nm] , [c_city] FROM [dbo] . [cust_mst] ) AS [cust_mst]");
    let printed = check(MS, "SELECT x.c_id FROM Cust_Mst AS x", &hidden(MS)).unwrap();
    assert!(printed.ends_with("FROM [dbo] . [cust_mst] ) AS [x]"), "{printed}");
    // The check before a run still compares the real table with all its catalog columns.
    let safe = dbsc_guard::check(PG, "SELECT * FROM cust_mst", &hidden(PG), &GuardLimits::default()).unwrap();
    let [table] = safe.tables() else { panic!("one table") };
    assert_eq!((table.schema.as_str(), table.name.as_str()), ("public", "cust_mst"));
    assert!(table.columns.iter().any(|(name, _)| name == "c_seg"));
}

#[test]
fn m3_three_part_name_asks_for_an_alias() {
    for kind in BOTH {
        let s = schema(kind);
        for sql in [
            format!("SELECT {s}.cust_mst.c_id FROM {s}.cust_mst"),
            format!("SELECT c_id FROM {s}.cust_mst WHERE {s}.cust_mst.c_id = 1"),
            format!("SELECT {s}.cust_mst.c_seg FROM {s}.cust_mst"),
        ] {
            let reason = check(kind, &sql, &hidden(kind)).expect_err(&sql);
            assert!(reason.contains("alias"), "{sql}: {reason}");
        }
        // A table offered whole keeps its three-part names.
        let sql = format!("SELECT {s}.ord_hdr.o_id FROM {s}.ord_hdr");
        check(kind, &sql, &hidden(kind)).unwrap_or_else(|reason| panic!("{sql}: {reason}"));
    }
    let reason = check(PG, "SELECT public.cust_mst.* FROM public.cust_mst", &hidden(PG)).expect_err("star");
    assert!(reason.contains("alias"), "{reason}");
}

#[test]
fn m3_a_table_with_no_visible_column_is_refused() {
    for kind in BOTH {
        let mut allowed = hidden(kind);
        allowed.columns.as_mut().unwrap().insert(format!("{}.cust_mst", schema(kind)), Vec::new());
        let reason = check(kind, "SELECT count(*) FROM cust_mst", &allowed).expect_err("nothing to read");
        assert!(reason.contains("Do not use"), "{reason}");
    }
}
