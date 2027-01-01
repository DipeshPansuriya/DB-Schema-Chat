# Schema files and live reads of the samples

Fixtures for a workspace without a database connection ([ADR 0006](../../docs/adr/0006-workspace-without-connection.md)): reading a schema file should give the same stored shape as a live read of the database.

## Files

| File | What it is | How it was made |
|---|---|---|
| `shop-postgres.catalog.json` | Live read of `shop` on PostgreSQL | Through the app |
| `shop-sqlserver.catalog.json` | Live read of `shop` on SQL Server | Through the app |
| `bigshop-postgres.catalog.json` | Live read of `bigshop` on PostgreSQL | Through the app |
| `shop-postgres.schema.sql` | Schema of `shop`, PostgreSQL | `pg_dump --schema-only --no-owner --no-privileges` (16.16) of an empty-server load of `../shop/postgres.sql` |
| `bigshop-postgres.schema.sql` | Schema of `bigshop`, PostgreSQL | The same, from `../bigshop/postgres.sql` |
| `shop-sqlserver.schema.sql` | Schema of `shop`, in the style SQL Server tools script it | Written by hand from `../shop/sqlserver.sql`; **never run on a server** |
| `shop-postgres-handwritten.schema.sql` | Schema of `shop` as a person might type it: keys on the column lines, `serial`, `varchar(n)`, `decimal`, upper-case names without quotes | Written by hand, loaded once into PostgreSQL 16. `load_log` is not part of the sample: it holds `timestamptz`, `bigserial`, `bool`, `int8`, `float8` |

No file holds data, roles or grants. `--restrict-key=sample` gives the dumps the same `\restrict` line each time.

**The live reads.** Each is the `doc` of `GET /workspaces/{wid}/knowledge` after `PUT connection` and `POST introspect`, with nothing uploaded and no view saved. `version` and `viewProblems` of the answer are left out. Object keys are sorted; lists keep the app's order. The document holds no ids and no times, so nothing else was removed.

## What a reader of the files should give

| Read | Dialect | Tables | Columns | Primary key columns | Joins | Table and column meanings |
|---|---|---|---|---|---|---|
| `shop` PostgreSQL | postgres | 6 | 25 | 6 | 3 | 1 + 1 |
| `shop` SQL Server | sqlserver | 6 | 25 | 6 | 3 | 1 + 1 |
| `bigshop` PostgreSQL | postgres | 69 | 326 | 93 | 101 | 1 + 1 |

## What the files cannot give, compared with the live read

| Difference | Where | Expected from a file |
|---|---|---|
| The view `v_order_total` is a table in the live read, with 2 columns and no key | both `shop` reads | 5 tables and 23 columns: `CREATE VIEW` names no column types and is not read. `bigshop` has no view |
| The view's column types (`numeric`; `decimal(38,8)` on SQL Server) are worked out by the server | both `shop` reads | not available |
| Comments on SQL Server are `sp_addextendedproperty` calls | `shop` SQL Server | in the file, not read in the first version: no meaning on `ord_hdr` and `ord_hdr.sts` |

Everything else is in the files: PostgreSQL comments, every primary key and every foreign key. Neither side has row counts or sample values.

The hand-written file, loaded into PostgreSQL and read by the app, gave the five sample tables and the three joins exactly as in `shop-postgres.catalog.json`, apart from the view (kept in that file too) and the extra `load_log`.

## Forms a reader meets

- The `bigshop` dump says `CREATE UNLOGGED TABLE`.
- `bigshop` has 99 foreign keys and 101 joins: the two keys of two columns (`grn_ln` to `po_ln`, `shp_ln` to `ord_ln`) give one join for each column pair.
- The dumps add primary and foreign keys with `ALTER TABLE ONLY ... ADD CONSTRAINT`, after the tables.
- The dumps start lines with `\` (`\restrict`, `\unrestrict`).
- SQL Server tools may save a script as UTF-16; the file here is UTF-8.
