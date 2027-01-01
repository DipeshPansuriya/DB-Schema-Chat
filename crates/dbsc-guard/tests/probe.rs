//! ADR 0003 proof step 5: the T-SQL probe list. Nothing here runs a query on a database.

mod common;

use common::*;

/// (item, what is asked, what must be in the printed text)
const PROBES: &[(&str, &str, &str)] = &[
    (
        "TOP (n) PERCENT WITH TIES",
        "SELECT TOP (10) PERCENT WITH TIES c_id FROM cust_mst ORDER BY c_id",
        "TOP ( 10 ) PERCENT WITH TIES",
    ),
    (
        "OFFSET FETCH",
        "SELECT c_id FROM cust_mst ORDER BY c_id OFFSET 5 ROWS FETCH NEXT 10 ROWS ONLY",
        "OFFSET 5 ROWS FETCH NEXT 10 ROWS ONLY",
    ),
    (
        "CROSS APPLY",
        "SELECT c.c_id, x.n FROM cust_mst c CROSS APPLY (SELECT COUNT(*) AS n FROM ord_hdr o WHERE o.c_id = c.c_id) x",
        "CROSS APPLY ( SELECT COUNT ( * )",
    ),
    (
        "OUTER APPLY",
        "SELECT c.c_id, x.o_id FROM cust_mst c OUTER APPLY (SELECT TOP 1 o_id FROM ord_hdr o WHERE o.c_id = c.c_id ORDER BY o_dt DESC) AS x",
        "OUTER APPLY ( SELECT TOP ( 1 )",
    ),
    ("CONVERT(type, x, style)", "SELECT CONVERT(varchar(10), o_dt, 120) FROM ord_hdr", "CONVERT ( VARCHAR(10) , [o_dt] , 120 )"),
    ("TRY_CAST", "SELECT TRY_CAST(sts AS int) FROM ord_hdr", "TRY_CAST ( [sts] AS INT )"),
    ("IIF", "SELECT IIF(sts = 'C', 1, 0) FROM ord_hdr", "IIF ( ( [sts] = 'C' ) , 1 , 0 )"),
    ("DATEADD date part", "SELECT DATEADD(month, -1, o_dt) FROM ord_hdr", "DATEADD ( month , ( - ( 1 ) ) , [o_dt] )"),
    ("DATEDIFF date part", "SELECT DATEDIFF(dd, o_dt, ship_dt) FROM ord_hdr", "DATEDIFF ( dd , [o_dt] , [ship_dt] )"),
    ("DATEPART date part", "SELECT DATEPART(quarter, o_dt) FROM ord_hdr", "DATEPART ( quarter , [o_dt] )"),
    ("N''", "SELECT c_id FROM cust_mst WHERE c_nm = N'Zoë''s'", "N'Zoë''s'"),
    ("alias = expr", "SELECT total = qty * rate FROM ord_ln", "( [qty] * [rate] ) AS [total]"),
    (
        "window frames",
        "SELECT SUM(qty) OVER (PARTITION BY p_id ORDER BY o_id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW), AVG(rate) OVER (ORDER BY o_id RANGE UNBOUNDED PRECEDING), MIN(qty) OVER (ORDER BY o_id ROWS BETWEEN 2 PRECEDING AND 1 FOLLOWING) FROM ord_ln",
        "ROWS BETWEEN 2 PRECEDING AND 1 FOLLOWING",
    ),
    (
        "WITHIN GROUP",
        "SELECT STRING_AGG(c_nm, ', ') WITHIN GROUP (ORDER BY c_nm), PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY c_id) OVER () FROM cust_mst GROUP BY c_id",
        "WITHIN GROUP ( ORDER BY [c_nm] )",
    ),
    ("AT TIME ZONE", "SELECT o_dt AT TIME ZONE 'India Standard Time' FROM ord_hdr", "AT TIME ZONE ( 'India Standard Time' )"),
    ("generate_series", "SELECT value FROM generate_series(1, 12)", "GENERATE_SERIES ( 1 , 12 )"),
];

#[test]
fn the_t_sql_probe_list_is_read_and_printed() {
    let mut wrong = Vec::new();
    for (item, sql, expected) in PROBES {
        match guard(MS, sql) {
            Ok(printed) if printed.as_str().contains(expected) => println!("pass {item}: {}", printed.as_str()),
            Ok(printed) => wrong.push(format!("{item}: printed as {}", printed.as_str())),
            Err(rejection) => wrong.push(format!("{item}: refused: {}", rejection.reason)),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
