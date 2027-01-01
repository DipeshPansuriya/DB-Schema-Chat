# Hosted demo: database seed and preparation

Phase A of [ADR 0005](../../docs/adr/0005-hosted-demo.md): the app and a sample PostgreSQL, no model. Task T3 of PLAN.md 13.

| File | What |
|---|---|
| `seed.sql` | The shop sample for an empty PostgreSQL 16, plus the read-only login `dbsc_ro`. 4,440 characters, no dollar sign |
| `prepare.py` | Adds the invited accounts and prepares every workspace through the app's API. Python 3.9 or later, standard library only; needs this project folder (`../shop`) |

## seed.sql

Load it with `psql` as superuser into an empty database, at each start (data in `tmpfs`). With the `postgres` image: place it in `/docker-entrypoint-initdb.d/`, set `POSTGRES_DB=shop`, and set `DEMO_RO_PASSWORD` in the database container's environment. The file reads that variable with `\getenv`; without it, or under 16 characters, the load stops with an error.

Healthcheck: `pg_isready -h 127.0.0.1` (the image listens there only after the seed).

| `dbsc_ro` | Value |
|---|---|
| Connection limit | 8 |
| `temp_file_limit` | 4MB a session (8 sessions: 32MB); the role cannot change it |
| `work_mem`, `hash_mem_multiplier` | 1MB, 1 |
| `maintenance_work_mem` | 16MB |
| `max_parallel_workers_per_gather`, `jit` | 0, off |
| `statement_timeout` | 30s (the app sets its own for each run) |
| `lock_timeout` | 5s |
| `idle_in_transaction_session_timeout`, `idle_session_timeout` | 30s, 60s |
| `client_connection_check_interval` | 5s (a statement whose client has gone ends) |
| `default_transaction_read_only` | on |
| Rights | `CONNECT` on this database, `USAGE` on `public`, `SELECT` on its tables and view |
| Taken from `PUBLIC` | temporary tables, connect to `postgres` and `template1`, create in `public`, `lo_create`, `lo_creat`, `lo_from_bytea` |

Volume: 50 customers, 30 products, 1,000 orders, 2,000 order lines, 700 payments. Indexes: the primary keys only; at this size no query needs more.

These bound what one visitor's query can cost. They are made for a 256 MB container with the data in memory and temporary files in a memory area of their own, at least 48MB (compose). If the connection limit or `temp_file_limit` is raised, their product must stay below that size. Sample data is tiny: its questions use no temporary file.

What they do not do: PostgreSQL has no setting that caps the memory of one session. The container's memory limit is the real limit, and the server recovers by itself when it is reached (README "Before you connect a real database", condition 1). The role can change `work_mem`, the timeouts and the read-only default in its own session; the app sends only guarded `SELECT`s. Two are not met: condition 2 (`vm.overcommit_memory=2`) and TLS in condition 5, accepted for sample data only. Condition 6 (the date and timestamp warning) is covered for visitors by the demo notice (ADR section 6).

## prepare.py

```
OWNER_PASSWORD=... DEMO_RO_PASSWORD=... python3 samples/hosted/prepare.py \
  --url https://HOST --owner-email OWNER --owner-password-env OWNER_PASSWORD \
  --db-host db --visitor a@example.com --visitor b@example.com --passwords-file ~/dbsc-visitors.tsv
```

(Set the two variables from the gitignored env file, not by typing the values.)

- Passwords are read by variable name and never printed. The app makes each visitor's password; it is appended to `--passwords-file` (mode 0600, outside the project) as `email<TAB>password`. The owner hands each one over privately and then deletes the file. Keep it until then: a second run needs it to check that account.
- A saved question whose SQL differs from `../shop/questions.md` is saved again with the SQL of that file (the app replaces a saved question with the same question text). So a corrected reference reaches every account on the next run, and SQL changed by hand under one of these question texts is put back. Other saved questions are left alone.
- A second run changes nothing and says so. An account that exists with no password in the file, or whose password was changed, is reported as failed and left as it is: leave it out of the list. A lost password: the owner makes a new one under Admin.
- The connection password is not compared on a second run, and a visitor cannot delete the prepared workspace or remove its connection. After changing `DEMO_RO_PASSWORD`: for every account, the owner first, sign in as it (a visitor's password is in `--passwords-file`) and save the connection of "Shop demo" again with the new password (`PUT /workspaces/{wid}/connection` in `../../docs/API.md`). Saving drops the schema as read; run `prepare.py` again, which reads it.
- Exit code 1 on any failure.
- The owner is prepared first: in public mode another account may save only a connection that a saved connection of the owner uses. Each visitor gets one workspace, and the requests are small (the two files are under 1 KB).
- Questions are saved as typed questions with their checked SQL (`POST examples {"question", "sql"}`), so no model or engine is needed and no chat is made. The app runs each SQL once before it keeps it.

## Proven, and not

On the Mac (2027-01-01), throw-away PostgreSQL 16 (256 MB, data and temporary files in memory as in compose):

- A fill test with many sessions at once: the temporary area stayed within its size, the data was unchanged, and the server recovered by itself in under a second where it had to.
- App built at `fb0900f`, in public mode behind a local TLS proxy, no engine running: owner and two visitors prepared, one workspace each; the second run changed nothing; 9 of 9 saved questions answered with rows for each of the three accounts.

Earlier: row counts and content checksums of the five tables and the view equal those of `../shop/postgres.sql`; `dbsc_ro` reads, and writes and table creation are refused.

On the server (2027-01-01): the stack runs with a real certificate, the rate limit in front of the app answers 429 under a burst, and `prepare.py` gave the owner's workspace 9 saved questions; a second run changed nothing.

Not proven: that the app sees each visitor's own address when several clients connect; outbound refusal from inside the app container on the server (proven only locally); model memory and speed on the server's processor type.
