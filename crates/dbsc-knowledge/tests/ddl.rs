mod common;

use common::*;
use dbsc_core::{GuardLimits, KnowledgeModel};
use dbsc_knowledge::{ImportReport, import};

fn postgres() -> KnowledgeModel {
    let mut doc = doc();
    doc.dialect = "postgres".into();
    doc
}

fn sqlserver() -> KnowledgeModel {
    let mut doc = doc();
    doc.dialect = "sqlserver".into();
    doc.tables.iter_mut().for_each(|t| t.schema = "dbo".into());
    doc
}

fn froms(doc: &KnowledgeModel) -> Vec<&str> {
    doc.joins.iter().map(|j| j.from.as_str()).collect()
}

#[test]
fn postgres_ddl_adds_joins_and_comments_and_lists_what_it_could_not_read() {
    let mut doc = postgres();
    let report = ok(
        &mut doc,
        "s.sql",
        "-- shop schema\r\nCREATE TABLE cust_mst (c_id int PRIMARY KEY, c_nm varchar(60));\r\nCREATE TABLE ord_hdr (o_id int PRIMARY KEY, c_id int REFERENCES cust_mst (c_id), sts char(1));\nCREATE TABLE ghost (id int);\nCOMMENT ON TABLE ord_hdr IS 'Order header; one per order';\nCOMMENT ON COLUMN public.ord_hdr.sts IS 'Status';\nTHIS IS NOT SQL;\nDROP TABLE cust_mst;\n",
    );
    assert_eq!(joins(&doc), [("public.ord_hdr.c_id", "public.cust_mst.c_id", "many-to-one", "dictionary", true)]);
    assert_eq!(doc.tables[1].meaning, "Order header; one per order");
    assert_eq!(doc.tables[1].columns[2].meaning, "Status");
    assert_eq!(report.unknown, ["ghost"]);
    assert_eq!(report.skipped, ["THIS IS NOT SQL", "DROP TABLE cust_mst"]);
}

#[test]
fn postgres_table_and_alter_foreign_keys_and_the_primary_key_by_default() {
    let mut doc = postgres();
    let report = ok(
        &mut doc,
        "s.sql",
        "/* é ünïcode ; */ CREATE TABLE \"ord_hdr\" (o_id int, c_id int, FOREIGN KEY (c_id) REFERENCES public.cust_mst);\nSELECT 'é;é'; ALTER TABLE ONLY public.ord_hdr ADD CONSTRAINT fk FOREIGN KEY (o_id) REFERENCES cust_mst (c_id);\nCOMMENT ON COLUMN ghost.x IS 'no';\nCOMMENT ON TABLE nowhere IS 'no';",
    );
    assert_eq!(froms(&doc), ["public.ord_hdr.c_id", "public.ord_hdr.o_id"]);
    assert_eq!(report.unknown, ["ghost.x", "nowhere"]);
    assert_eq!(report.skipped, ["SELECT 'é;é'"]);
}

#[test]
fn a_long_skipped_statement_is_shortened() {
    let mut doc = postgres();
    let report = ok(&mut doc, "s.sql", &format!("DROP   TABLE\n {};", "x".repeat(80)));
    assert_eq!(report.skipped, [format!("DROP TABLE {}...", "x".repeat(49))]);
}

#[test]
fn sql_server_ddl_adds_table_and_column_foreign_keys() {
    let mut doc = sqlserver();
    let report = ok(
        &mut doc,
        "s.sql",
        "CREATE TABLE dbo.cust_mst (c_id int PRIMARY KEY, c_nm varchar(60));\nGO\nCREATE TABLE [dbo].[ord_hdr] (o_id int, c_id int, sts char(1), CONSTRAINT fk FOREIGN KEY (c_id) REFERENCES dbo.cust_mst (c_id));\nALTER TABLE ord_hdr ADD CONSTRAINT fk2 FOREIGN KEY (o_id) REFERENCES cust_mst (c_id);\nCREATE TABLE oops (;\n",
    );
    assert_eq!(froms(&doc), ["dbo.ord_hdr.c_id", "dbo.ord_hdr.o_id"]);
    assert_eq!(report.skipped, ["CREATE TABLE oops (",]);
}

/// The way SQL Server Management Studio writes a script.
#[test]
fn sql_server_scripts_as_the_management_tool_writes_them() {
    let mut doc = sqlserver();
    let script = "USE [shop]\r\nGO\r\nSET ANSI_NULLS ON\r\nGO\r\nSET QUOTED_IDENTIFIER ON\r\nGO\r\nCREATE TABLE [dbo].[cust_mst](\r\n\t[c_id] [int] IDENTITY(1,1) NOT NULL,\r\n\t[c_nm] [nvarchar](max) NULL,\r\n CONSTRAINT [PK_cust] PRIMARY KEY CLUSTERED \r\n(\r\n\t[c_id] ASC\r\n)WITH (PAD_INDEX = OFF, STATISTICS_NORECOMPUTE = OFF, IGNORE_DUP_KEY = OFF) ON [PRIMARY]\r\n) ON [PRIMARY] TEXTIMAGE_ON [PRIMARY]\r\nGO\r\nALTER TABLE [dbo].[ord_hdr]  WITH CHECK ADD  CONSTRAINT [FK_ord_cust] FOREIGN KEY([c_id])\r\nREFERENCES [dbo].[cust_mst] ([c_id])\r\nON DELETE CASCADE\r\nGO\r\nALTER TABLE [dbo].[ord_hdr] CHECK CONSTRAINT [FK_ord_cust]\r\nGO\r\nALTER TABLE [dbo].[ord_hdr] WITH NOCHECK ADD CONSTRAINT [FK2] FOREIGN KEY([o_id]) REFERENCES [dbo].[cust_mst] ([c_id]) NOT FOR REPLICATION\r\nGO\r\n";
    let report = ok(&mut doc, "s.sql", script);
    assert_eq!(froms(&doc), ["dbo.ord_hdr.c_id", "dbo.ord_hdr.o_id"]);
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert!(!report.skipped.iter().any(|s| s.starts_with("CREATE TABLE") || s.contains("FOREIGN KEY")), "{:?}", report.skipped);
}

/// Hand-written T-SQL mostly has no `;`, and not always a `GO`.
#[test]
fn sql_server_tables_separated_by_new_lines_only() {
    let mut doc = sqlserver();
    let report = ok(
        &mut doc,
        "s.sql",
        "CREATE TABLE dbo.cust_mst (c_id int PRIMARY KEY, c_nm varchar(60))\nCREATE TABLE dbo.ord_hdr (\n  o_id int PRIMARY KEY,\n  c_id int REFERENCES dbo.cust_mst (c_id),\n  sts char(1)\n)\nCREATE TABLE dbo.ghost (\n  id int,\n  o_id int FOREIGN KEY REFERENCES dbo.ord_hdr (o_id)\n)\n",
    );
    assert_eq!(froms(&doc), ["dbo.ord_hdr.c_id"]);
    assert_eq!(report.unknown, ["dbo.ghost"]);
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
}

#[test]
fn sql_server_alter_statements_separated_by_new_lines_only() {
    let mut doc = sqlserver();
    let report = ok(
        &mut doc,
        "s.sql",
        "ALTER TABLE dbo.ord_hdr ADD CONSTRAINT fk_cust FOREIGN KEY (c_id) REFERENCES dbo.cust_mst (c_id) ON DELETE CASCADE ON UPDATE SET NULL\nALTER TABLE dbo.ord_hdr ADD CONSTRAINT fk_two FOREIGN KEY (o_id)\n  REFERENCES dbo.cust_mst (c_id)\n",
    );
    assert_eq!(froms(&doc), ["dbo.ord_hdr.c_id", "dbo.ord_hdr.o_id"]);
    assert!(report.unknown.is_empty() && report.skipped.is_empty(), "{:?} {:?}", report.unknown, report.skipped);
}

#[test]
fn sql_server_generated_script_with_go_between_the_statements() {
    let mut doc = sqlserver();
    let report = ok(
        &mut doc,
        "s.sql",
        "SET ANSI_NULLS ON\nGO\nCREATE TABLE [dbo].[ord_hdr](\n  [o_id] [int] NOT NULL,\n  [c_id] [int] NOT NULL,\n  CONSTRAINT [PK_ord] PRIMARY KEY CLUSTERED ([o_id] ASC) ON [PRIMARY]\n) ON [PRIMARY]\nGO\nALTER TABLE [dbo].[ord_hdr] WITH CHECK ADD CONSTRAINT [FK_ord_cust] FOREIGN KEY([c_id])\nREFERENCES [dbo].[cust_mst] ([c_id])\nGO\nALTER TABLE [dbo].[ord_hdr] CHECK CONSTRAINT [FK_ord_cust]\nGO\n",
    );
    assert_eq!(froms(&doc), ["dbo.ord_hdr.c_id"]);
    assert!(report.unknown.is_empty(), "{:?}", report.unknown);
    assert!(!report.skipped.iter().any(|s| s.starts_with("CREATE TABLE") || s.contains("FOREIGN KEY")), "{:?}", report.skipped);
}

#[test]
fn sql_server_statements_after_other_statements_without_semicolons() {
    let mut doc = sqlserver();
    let report = ok(
        &mut doc,
        "s.sql",
        "USE shop\nSET ANSI_NULLS ON\nDROP TABLE IF EXISTS dbo.old\nCREATE TABLE dbo.ord_hdr (o_id int, c_id int REFERENCES dbo.cust_mst (c_id))\nCREATE INDEX ix ON dbo.ord_hdr (c_id)\nALTER TABLE dbo.ord_hdr WITH CHECK ADD CONSTRAINT fk FOREIGN KEY (o_id) REFERENCES dbo.cust_mst (c_id)\nALTER TABLE dbo.ord_hdr CHECK CONSTRAINT fk\nPRINT 'done'\nIF OBJECT_ID('dbo.t') IS NULL\nBEGIN\n  CREATE TABLE dbo.ghost (id int)\nEND\nDECLARE @n int\nEXEC sp_help\nGRANT SELECT ON dbo.cust_mst TO app\nINSERT INTO dbo.cust_mst VALUES (1)\n",
    );
    assert_eq!(froms(&doc), ["dbo.ord_hdr.c_id", "dbo.ord_hdr.o_id"]);
    assert_eq!(report.unknown, ["dbo.ghost"]);
    assert!(!report.skipped.iter().any(|s| s.starts_with("CREATE TABLE") || s.contains("FOREIGN KEY")), "{:?}", report.skipped);
}

/// T-SQL may write `FOREIGN KEY` in front of a column's `REFERENCES`.
#[test]
fn sql_server_column_foreign_key_written_out() {
    let mut doc = sqlserver();
    let report = ok(
        &mut doc,
        "s.sql",
        "CREATE TABLE dbo.ord_hdr (\n  o_id int FOREIGN KEY REFERENCES dbo.cust_mst (c_id),\n  c_id int CONSTRAINT fk FOREIGN KEY REFERENCES dbo.cust_mst (c_id)\n)\n",
    );
    assert_eq!(froms(&doc), ["dbo.ord_hdr.o_id", "dbo.ord_hdr.c_id"]);
    assert!(report.unknown.is_empty() && report.skipped.is_empty(), "{:?} {:?}", report.unknown, report.skipped);
}

/// `;` or new lines, the limits count each statement on its own.
#[test]
fn a_long_sql_server_script_without_semicolons_is_not_one_statement() {
    let script = "CREATE TABLE dbo.cust_mst (c_id int, c_nm varchar(60))\n".repeat(3_000);
    let report = limited(sqlserver(), &script).expect("read");
    assert!(report.skipped.is_empty() && report.unknown.is_empty());
}

#[test]
fn ddl_needs_a_known_dialect() {
    assert!(refused("s.sql", b"CREATE TABLE a (b int)").starts_with("Connect the database first"));
}

#[test]
fn sql_the_lexer_cannot_read_is_refused() {
    for mut doc in [postgres(), sqlserver()] {
        for text in ["CREATE TABLE a (b int); SELECT 'open", "/* open"] {
            let error = run(&mut doc, "s.sql", text.as_bytes()).expect_err(text);
            assert_eq!(error.0, "The SQL file could not be read.", "{text}");
        }
    }
}

fn limited(mut doc: KnowledgeModel, sql: &str) -> Result<ImportReport, String> {
    let limits = GuardLimits::default();
    import(&mut doc, "s.sql", sql.as_bytes(), &limits).map_err(|e| e.0)
}

#[test]
fn a_statement_beyond_the_limits_refuses_the_file_before_any_parse() {
    let deep = format!("SELECT {}1{}", "(".repeat(100_000), ")".repeat(100_000));
    let cases = format!("SELECT {}1{}", "CASE WHEN 1=1 THEN ".repeat(41), " END".repeat(41));
    let long = format!("SELECT '{}'", "a".repeat(100_001));
    let wordy = "1,".repeat(10_001);
    for doc in [postgres(), sqlserver()] {
        for (sql, reason) in [
            (&deep, "It is longer than 100000 characters."),
            (&cases, "It is nested more than 40 levels deep."),
            (&long, "It is longer than 100000 characters."),
            (&wordy, "It has more than 20000 words and signs."),
            (&"(".repeat(50), "It is nested more than 40 levels deep."),
        ] {
            let error = limited(doc.clone(), sql).expect_err("refused");
            assert_eq!(error, format!("The SQL file was refused: one statement is too big. {reason}"));
        }
    }
}

/// Deep trees that no bracket count bounds must neither overflow the stack nor end the process.
#[test]
fn long_chains_do_not_harm_the_process() {
    for doc in [postgres(), sqlserver()] {
        for part in [" OR a", "::int", " NOT", "+1", " UNION SELECT 1", "[]", " - -"] {
            let sql = format!("SELECT a{}", part.repeat(9_000));
            let _ = limited(doc.clone(), &sql);
        }
        let _ = limited(doc.clone(), &format!("SELECT {}1", "NOT ".repeat(15_000)));
        let _ = limited(doc.clone(), &format!("CREATE TABLE a (b int{})", "[]".repeat(9_000)));
    }
}

/// Security review finding H3, the old test's upload at its full size (400 KB, under the 2 MB limit).
#[test]
fn a_deeply_nested_upload_is_refused_with_a_plain_message() {
    let ddl = format!("CREATE TABLE t (c int DEFAULT ({}1{}))", "(".repeat(200_000), ")".repeat(200_000));
    for dialect in ["postgres", "sqlserver"] {
        let mut doc = KnowledgeModel { dialect: dialect.into(), ..Default::default() };
        let error = run(&mut doc, "a.sql", ddl.as_bytes()).expect_err(dialect);
        assert!(error.0.contains("refused"), "{dialect}: {}", error.0);
    }
}

/// Security review finding H3, the upload half of the old test, with its limits: the deepest tree they let through.
#[test]
fn the_longest_chains_within_the_limits_do_not_end_the_process() {
    let limits = GuardLimits { max_sql_tokens: 20_000, max_sql_length: 100_000, ..Default::default() };
    let ddl = format!("CREATE TABLE t (c int DEFAULT (1{}))", "+1".repeat(9_000));
    for dialect in ["postgres", "sqlserver"] {
        let mut doc = KnowledgeModel { dialect: dialect.into(), ..Default::default() };
        let report = import(&mut doc, "a.sql", ddl.as_bytes(), &limits).expect(dialect);
        // the statement was parsed, not skipped
        assert_eq!(report.unknown, ["t"], "{dialect}");
        assert!(report.skipped.is_empty(), "{dialect}: {:?}", report.skipped);
    }
}

/// A dump with data: the statements after the rows of a `COPY` are read too, whatever the rows hold.
#[test]
fn statements_after_the_rows_of_a_copy_are_read() {
    let key = "ALTER TABLE ONLY public.ord_hdr\n    ADD CONSTRAINT f FOREIGN KEY (c_id) REFERENCES public.cust_mst(c_id);\n";
    for rows in ["1\tAcme\n2\tBest\n", "1\tO'Brien; Ltd\n", "1\t\"quoted\t/* open\n", "1\ta$$b\n", ""] {
        let mut doc = postgres();
        let head = "COPY public.cust_mst (c_id, c_nm) FROM stdin;\n";
        ok(&mut doc, "dump.sql", &format!("{head}{rows}\\.\n\n\n{key}COMMENT ON TABLE public.ord_hdr IS 'Orders';\n"));
        assert_eq!(froms(&doc), ["public.ord_hdr.c_id"], "{rows:?}");
        assert_eq!(doc.tables[1].meaning, "Orders", "{rows:?}");
    }
}
