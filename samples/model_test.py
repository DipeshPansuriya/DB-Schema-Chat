#!/usr/bin/env python3
"""The local-model test behind ../model-test.command, and the parity gate of the Rust port. Standard library only; needs
../.env, the two sample containers, Ollama and the toolchain of the commit under test (.NET SDK or cargo). Downloads
nothing and never pulls, deletes or configures anything in Ollama.

One run: check the sample databases (reseed bigshop if a crash emptied it), build and start the app of --commit on its own
port with its own store, do one of the modes below, stop the app and delete the temp folder.
  (default)          ask the question sets, score against the reference SQL run straight in the database
  --check-engine     no scoring: does the app drive the local engine correctly
  --record-prompts   record the exact requests the app sends, against a stub engine (samples/prompt-parity/)
  --check-references run every reference query through the app's own guard
  --check-saved      saved questions (PLAN.md 11.3, step 5) against a stub engine: "no model call" is a count of its
                     requests; prints each step, stops at the first one that is not as written
  --compare-prompts  compare two recordings (needs no app)
  --http-parity      the same calls against --reference and --commit: status, error code, JSON field names (gate 1);
                     the deliberate differences listed in KNOWN_DIFFERENCES are printed and do not fail the run
  --store-compat     a data folder made by --reference is opened by --commit (gate 2)
--http-parity and --compare-prompts are no longer gates across Phase 2 step 1 (PLAN.md 11.3: the reply form changed):
they still print the differences, say so, and do not fail.
Every workspace has "Share data values with the AI" on, as a new workspace does; --no-sharing turns it off.
In question runs and --check-references a sample database with a views.json gets each of its views saved and confirmed
through the view route (PostgreSQL workspaces only: the files are written for it); --no-views saves none.

--no-connection (question runs and --record-prompts only; docs/adr/0006-workspace-without-connection.md): the workspaces
get no connection, only the sample's schema file (--schema-file SET=PATH; else samples/schema-only/<database>-<dialect>.
schema.sql, else the seed script) and the same three description files; no views. The app then gives SQL with status
not_run, and this script runs it: as the read-only account dbsc_ro, in a read-only transaction that is rolled back, with
the time limit and row limit of a run. The same comparer scores it. Result files have "noconn" in their names.
--score-sql SET:QUESTION FILE does that scoring step alone on the SQL in FILE; it needs no app and no model.

--cloud <provider>:<model> asks the question sets of a cloud model instead (ADR 0002, section 7). It needs
--env-file <path> and --key-env <NAME>: the key is read from that file by that name, given to the app under test through
its own route only, and never printed or written. It SENDS the sample schemas, descriptions, glossaries and questions
(with --cloud-values also sample values) to the provider, and costs money there. Ollama is not needed."""
import argparse, atexit, base64, csv, difflib, hashlib, http.client, http.cookiejar, http.server, importlib.util, io, json, os, re
import secrets
import shutil, signal, socket, statistics, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request, uuid
from datetime import date, datetime, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SHOP, BIG = ROOT / "samples/shop", ROOT / "samples/bigshop"
PARITY = ROOT / "samples/prompt-parity"
ANALYSIS = ROOT / "docs/analysis"
PG, MSSQL = "dbsc-samples-postgres-1", "dbsc-samples-mssql-1"
OLLAMA_PORT = 11434
OLLAMA = f"http://127.0.0.1:{OLLAMA_PORT}"
DEFAULT_COMMIT = "HEAD"  # the app under test
REFERENCE = "dotnet-final"  # what the parity gates compare it with
NOT_A_GATE = ("No longer a gate: one side is from before Phase 2 step 1 and one from after it (PLAN.md 11.3), so the "
              "differences are expected. Nothing failed.")
SETS = {"shop": ("shop", SHOP, SHOP / "questions.md"),
        "bigshop-easy": ("bigshop", BIG, BIG / "questions-easy.md"),
        "bigshop-hard": ("bigshop", BIG, BIG / "questions.md")}
MSSQL_SET = "shop-sqlserver"  # the shop questions on SQL Server; named on its own, not part of "all"
# The starter questions of web/starters.js on the shop sample (PLAN.md 16.5, E1). Made from the app's stored knowledge,
# no reference SQL: the answers are kept with their rows and judged by reading. Named on their own, not part of "all".
STARTER_SETS = {"shop-starters": "postgres", "shop-sqlserver-starters": "sqlserver"}
STARTER_MOST_ASKED = 12
CLOUD_PROVIDERS = ("openrouter", "ollama-cloud")
CLOUD_LIST = "crates/dbsc-ai/cloud_models.json"  # inside the app; no name is typed by a user (ADR 0002, section 3)
CLOUD_DAILY_LIMIT = 1000  # CloudDailyLimit of the app under test only (ADR 0002, section 7)
SCHEMA_ONLY = ROOT / "samples/schema-only"  # schema files for --no-connection; the seed script where there is none
RUN_ROWS, RUN_SECONDS = 500, 30  # the row and time limit of a run, set on every workspace
OUTCOMES = [("correct", "Correct"), ("wrong", "Wrong result"), ("no-clarify", "Should have asked, did not"),
            ("asked", "Asked when the question was clear"), ("asked-again", "Asked rightly, then asked again after the reply"),
            ("asked-not-cannot", "Asked, should have said it cannot answer"), ("cannot_answer", "Said it cannot answer (wrongly)"),
            ("blocked", "Blocked by the guard"), ("unusable", "Output the app could not use"),
            ("db_error", "Database error after retry"), ("timeout", "Timeout"), ("too_big", "Prompt too big"),
            ("error", "Other error"), ("unjudged", "Answered, to be judged by reading")]


class Stop(Exception):
    """A problem to say in plain words, without a traceback."""


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], capture_output=True, text=True)


def load_env():
    path = ROOT / ".env"
    if not path.exists():
        raise Stop(f"{path} is missing. Copy .env.example to .env and fill it in.")
    env = dict(l.split("=", 1) for l in path.read_text().splitlines() if "=" in l and not l.startswith("#"))
    if not env.get("DEMO_RO_PASSWORD"):
        raise Stop("DEMO_RO_PASSWORD is not set in .env (the read-only account of the sample databases).")
    return env


# ---------- sample databases ----------

def psql(db, *args, stdin=None):
    run = subprocess.run(["docker", "exec", "-i", PG, "psql", "-U", "postgres", "-X", "-q", "-d", db,
                          "-v", "ON_ERROR_STOP=1", *args], input=stdin, capture_output=True, text=True)
    if run.returncode:
        raise Stop(f"psql on {db} failed: {run.stderr.strip()[:500]}")
    return run.stdout


def counts(db):
    out = psql(db, "-At", "-F", "\t", "-c",
               "select relname, (xpath('/row/c/text()', query_to_xml(format('select count(*) c from %I', relname), "
               "false, true, '')))[1]::text from pg_class where relkind='r' and relnamespace='public'::regnamespace order by 1")
    return {name: int(n) for name, n in (line.split("\t") for line in out.splitlines() if line)}


def database_exists(name):
    return psql("postgres", "-At", "-c", f"select 1 from pg_database where datname='{name}'").strip() == "1"


def bigshop_state():
    """'ok', 'missing', 'empty' or a description of the difference."""
    if not database_exists("bigshop"):
        return "missing"
    have = counts("bigshop")
    if not have or not any(have.values()):
        return "empty"
    stored = BIG / "counts.tsv"
    if not stored.exists():
        return "ok" if have.get("ord_hdr") else "partly loaded"
    want = {n: int(c) for n, c in (l.split("\t") for l in stored.read_text().splitlines())}
    diff = [f"{n} {have.get(n, 'missing')} (expected {c})" for n, c in want.items() if have.get(n) != c]
    return "ok" if not diff else "different from samples/bigshop/counts.tsv: " + ", ".join(diff[:5])


def seed_bigshop():
    """Drops only the throwaway bigshop database and loads it again from the script (same rows every time)."""
    print("Loading bigshop (drop, create, load)...", flush=True)
    psql("postgres", "-c", "DROP DATABASE IF EXISTS bigshop")
    psql("postgres", "-c", "CREATE DATABASE bigshop")
    psql("bigshop", stdin=(BIG / "postgres.sql").read_text())
    have = counts("bigshop")
    stored = BIG / "counts.tsv"
    if not stored.exists():
        stored.write_text("".join(f"{n}\t{c}\n" for n, c in have.items()))
    state = bigshop_state()
    if state != "ok":
        raise Stop(f"bigshop loaded but is {state}")
    print(f"bigshop loaded: {len(have)} tables, {sum(have.values())} rows.", flush=True)


def running_containers():
    if not shutil.which("docker"):
        raise Stop("docker was not found. Start Docker Desktop.")
    running = subprocess.run(["docker", "ps", "--format", "{{.Names}}"], capture_output=True, text=True)
    if running.returncode:
        raise Stop("Docker is not running. Start Docker Desktop.")
    return running.stdout.split()


def check_databases(reseed=False):
    if PG not in running_containers():
        raise Stop(f"Container {PG} is not up. Run: docker compose up -d (in {ROOT})")
    shop = counts("shop")
    if not shop.get("cust_mst") or not shop.get("ord_hdr"):
        raise Stop("The shop sample database is empty. It is loaded when the container is first created.")
    state = bigshop_state()
    if reseed or state in ("missing", "empty"):
        print(f"bigshop is {state}." if not reseed else "Reseed asked for.")
        seed_bigshop()
    elif state != "ok":
        raise Stop(f"bigshop is {state}. To load it again: ./model-test.command --reseed --seed-only")


def reference(db, sql):
    out = psql(db, "--csv", "-t", "-P", "null=\\N", "-c", "SET ROLE dbsc_ro", "-c", sql)
    return [[None if v == "\\N" else v for v in row] for row in csv.reader(io.StringIO(out))]


def read_only(env, db, script, *commands, variables=()):
    """psql in the sample container, signed in as dbsc_ro itself (through the container's network name, so the password
    is used), in one read-only transaction that is never committed. `script` is read by psql; each of `commands` is sent
    to the server as it is. The password is passed by name, not on the command line."""
    command = ["docker", "exec", "-i", "-e", "PGPASSWORD", PG, "psql", "-h", PG, "-U", "dbsc_ro", "-d", db, "-X", "-q",
               "-v", "ON_ERROR_STOP=1", "--csv", "-t", "-P", "null=\\N"]
    for variable in variables:
        command += ["-v", variable]
    command += ["-f", "-"]
    for one in commands:
        command += ["-c", one]
    preamble = (f"BEGIN READ ONLY;\nSET LOCAL statement_timeout = {RUN_SECONDS * 1000};\n"
                "SET LOCAL search_path TO public;\n")
    try:
        return subprocess.run(command, input=preamble + script, capture_output=True, text=True, timeout=RUN_SECONDS + 30,
                              env=dict(os.environ, PGPASSWORD=env["DEMO_RO_PASSWORD"]))
    except subprocess.TimeoutExpired:
        raise Stop(f"psql on {db} did not end in {RUN_SECONDS + 30} seconds.")


def run_bounded(env, db, sql):
    """(rows, truncated, error) of SQL that came from a model. The server first has to open it as one query
    (query_to_xmlschema runs nothing and refuses several statements and writes); then it is read through a cursor, at
    most one row more than a run shows."""
    if "\0" in sql:
        return [], False, "the SQL holds a null character"
    check = "\\o /dev/null\nSELECT query_to_xmlschema(:'q', true, false, '');\n\\o\n"
    run = read_only(env, db, check, "DECLARE dbsc_run NO SCROLL CURSOR FOR " + sql,
                    f"FETCH FORWARD {RUN_ROWS + 1} FROM dbsc_run", variables=("q=" + sql,))
    if run.returncode:
        error = re.search(r"ERROR:\s+(.*)", run.stderr)
        if run.returncode not in (1, 3) or not error:  # not the server's answer to this SQL: nothing to score
            raise Stop(f"psql on {db} failed: {run.stderr.strip()[:500]}")
        return [], False, error.group(1)[:300]
    rows = [[None if v == "\\N" else v for v in row] for row in csv.reader(io.StringIO(run.stdout))]
    return rows[:RUN_ROWS], len(rows) > RUN_ROWS, ""


def set_of(name):
    """(database, folder, question file, kind) of a set name."""
    if name in STARTER_SETS:
        return "shop", SHOP, None, STARTER_SETS[name]
    return (*SETS["shop"], "sqlserver") if name == MSSQL_SET else (*SETS[name], "postgres")


def run_mssql(env, db, sql):
    """(rows, truncated, error) of one query on SQL Server, signed in as dbsc_ro (SELECT only), in a transaction that is
    rolled back, with the time limit of a run and at most one row more than a run shows. sqlcmd's own commands and
    variables are off."""
    script = (f"SET NOCOUNT ON; SET ROWCOUNT {RUN_ROWS + 1}; BEGIN TRANSACTION;\n{sql}\n;ROLLBACK TRANSACTION;")
    command = ["docker", "exec", "-e", "SQLCMDPASSWORD", MSSQL, "/opt/mssql-tools18/bin/sqlcmd", "-C", "-S", "localhost",
               "-U", "dbsc_ro", "-d", db, "-b", "-h", "-1", "-W", "-s", "\t", "-w", "65535", "-x", "-X1", "-I",
               "-t", str(RUN_SECONDS), "-Q", script]
    try:
        run = subprocess.run(command, env=dict(os.environ, SQLCMDPASSWORD=env["DEMO_RO_PASSWORD"]), capture_output=True,
                             text=True, timeout=RUN_SECONDS + 30)
    except subprocess.TimeoutExpired:
        raise Stop(f"sqlcmd on {db} did not end in {RUN_SECONDS + 30} seconds.")
    output = run.stdout + run.stderr
    if run.returncode:
        error = re.search(r"^Msg \d+,.*\n(.*)", output, flags=re.M) or re.search(r"(Timeout expired)", output)
        if not error:  # not the server's answer to this SQL: nothing to score
            raise Stop(f"sqlcmd on {db} failed: {output.strip()[:500]}")
        return [], False, error.group(1).strip()[:300]
    rows = [[None if v == "NULL" else v for v in line.split("\t")] for line in run.stdout.splitlines()
            if line and not line.startswith("Warning: Null value is eliminated")]
    return rows[:RUN_ROWS], len(rows) > RUN_ROWS, ""


def expected_rows(env, db, kind, sql):
    """The rows of a reference query, run straight in the database."""
    if kind == "postgres":
        return reference(db, sql)
    rows, _, error = run_mssql(env, db, sql)
    if error:
        raise Stop(f"A reference query failed on SQL Server: {error}")
    return rows


def score_sql(env, db, sql, expected, same, kind="postgres"):
    """(outcome, rows returned, database error): "correct", "wrong" or "db_error", as in a connected run."""
    rows, truncated, error = (run_mssql if kind == "sqlserver" else run_bounded)(env, db, sql)
    if error:
        return "db_error", None, error
    right = expected is not None and not truncated and same(expected, rows)
    return "correct" if right else "wrong", len(rows), ""


def score_file(env, target, file):
    """--score-sql: the scoring step of --no-connection on its own."""
    name, _, wanted = target.partition(":")
    if name not in [*SETS, MSSQL_SET]:
        raise Stop(f"--score-sql wants SET:QUESTION, the set one of {', '.join([*SETS, MSSQL_SET])}.")
    db, _, golden, kind = set_of(name)
    q = next((q for q in questions(golden, kind) if q["id"] == wanted and "void" not in q), None)
    if not q or not q["sql"]:
        raise Stop(f"{name} has no question {wanted} with a reference query.")
    expected = expected_rows(env, db, kind, q["sql"])
    outcome, rows, error = score_sql(env, db, Path(file).read_text(), expected, comparer(), kind)
    print(f"{name} {wanted}: {outcome}" + (f": {error}" if error else f" (rows {rows}, reference {len(expected)})"))


def schema_files(given, allowed):
    """{set name: Path} of the --schema-file options."""
    found = {}
    for item in given or []:
        name, equals, path = item.partition("=")
        if not equals or name not in allowed:
            raise Stop(f"--schema-file wants SET=PATH, the set one of {', '.join(allowed)}.")
        if not Path(path).is_file():
            raise Stop(f"--schema-file: there is no file {path}.")
        found[name] = Path(path).resolve()
    return found


def questions(path, kind="postgres"):
    for block in re.split(r"^## ", path.read_text(), flags=re.M)[1:]:
        item = {"id": block.split()[0], "type": "shop"}
        item.update(re.findall(r"^(type|question|expect|reply|void): (.+)$", block, flags=re.M))
        sql = {k.strip() or "both": v.strip() for k, v in re.findall(r"^```sql([^\n]*)\n(.+?)\n```", block, flags=re.M | re.S)}
        item["sql"] = sql.get(kind) or sql.get("both")
        yield item


def starter_questions(app, base):
    """The screen's own starterMade() of the commit under test, run by node on the stored knowledge."""
    script = (app.folder / "src/web/starters.js").read_text() + (
        "\nprocess.stdout.write(JSON.stringify(starterMade(JSON.parse(require('fs').readFileSync(0, 'utf8')))))")
    run = subprocess.run(["node", "-e", script], input=json.dumps(app.call("GET", base + "/knowledge")["doc"]),
                         capture_output=True, text=True)
    if run.returncode:
        raise Stop(f"web/starters.js did not run: {run.stderr.strip()[-500:]}")
    return [{"id": f"S{n}", "type": "starter", "question": text, "expect": "answer", "sql": None}
            for n, text in enumerate(json.loads(run.stdout)[:STARTER_MOST_ASKED], 1)]


def comparer():
    """The scoring rule of the earlier bigshop run (samples/bigshop/golden.py), used for every set."""
    spec = importlib.util.spec_from_file_location("golden", BIG / "golden.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.same


# ---------- Ollama (read only; everything that touches a model goes through the app) ----------

def ollama(path):
    try:
        with urllib.request.urlopen(OLLAMA + path, timeout=5) as r:
            return json.loads(r.read())
    except (OSError, ValueError):
        raise Stop(f"Ollama does not answer on {OLLAMA}. Start the Ollama app.")


def installed_models():
    return {m["name"]: m for m in ollama("/api/tags")["models"]}


def resident():
    return ollama("/api/ps")["models"]


def loaded_models():
    run = subprocess.run(["ollama", "ps"], capture_output=True, text=True)
    return [" ".join(l.split()) for l in run.stdout.splitlines()[1:] if l.strip()]


def engine_processes():
    """{pid: CPU seconds used so far} of every Ollama process. Command names only: no arguments, no environment."""
    found = {}
    for line in subprocess.run(["ps", "-axo", "pid=,time=,comm="], capture_output=True, text=True).stdout.splitlines():
        pid, spent, name = line.split(None, 2)
        if re.search(r"ollama|llama", Path(name).name, re.I):
            seconds = 0.0
            for part in spent.split(":"):
                seconds = seconds * 60 + float(part)
            found[int(pid)] = seconds
    return found


def cpu_used(over):
    before = engine_processes()
    time.sleep(over)
    return sum(t - before.get(pid, t) for pid, t in engine_processes().items())


# ---------- the models built into the app under test ----------

def kind_of(commit):
    if git("cat-file", "-e", f"{commit}:DbSchemaChat.slnx").returncode == 0:
        return "dotnet"
    if "[workspace]" in git("show", f"{commit}:Cargo.toml").stdout:
        return "cargo"
    raise Stop(f"{commit} holds neither DbSchemaChat.slnx nor a Cargo workspace.")


def resolve(commit):
    found = git("rev-parse", "--verify", "--short", commit + "^{commit}")
    if found.returncode:
        raise Stop(f"{commit} is not a commit of this project.")
    return found.stdout.strip()


def catalog(commit):
    path = "src/DbSchemaChat.Web/Llm/models.json" if kind_of(commit) == "dotnet" else "crates/dbsc-ai/models.json"
    shown = git("show", f"{commit}:{path}")
    if shown.returncode:
        raise Stop(f"{commit} has no built-in model list ({path}). This harness needs dotnet-final or later.")
    return [{"id": m["id"], "name": m["name"], "tag": m["ollama"]["tag"], "digest": m["ollama"]["digest"]}
            for m in json.loads(shown.stdout)]


def short_reply_app(commit):
    """True from Phase 2 step 1 on: the built-in models name a reply profile."""
    return '"profile"' in git("show", f"{commit}:crates/dbsc-ai/models.json").stdout


# ---------- cloud models (ADR 0002) ----------

def read_key(path, name):
    """The value of one variable of an env file. No message here may quote a line of the file."""
    try:
        lines = Path(path).read_text().splitlines()
    except (OSError, ValueError):
        raise Stop(f"The key file {path} cannot be read.")
    found = None
    for line in lines:
        left, equals, value = line.strip().removeprefix("export ").partition("=")
        if equals and left.strip() == name:
            found = value.strip()
            if len(found) > 1 and found[0] == found[-1] and found[0] in "\"'":
                found = found[1:-1]
    if not found:
        raise Stop(f"{name} is not set in {path}.")
    if len(found) > 512 or not all("!" <= c <= "~" for c in found):
        raise Stop(f"{name} in {path} is not 1 to 512 printable characters without blanks.")
    return found


def cloud_request(args):
    """What --cloud asks for, with the key; None for a local run. Checked before anything is built or sent."""
    given = [flag for flag, value in (("--env-file", args.env_file), ("--key-env", args.key_env),
                                      ("--cloud-values", args.cloud_values), ("--offer-views", args.offer_views)) if value]
    if args.cloud is None:
        if given:
            raise Stop(f"{', '.join(given)} only goes with --cloud <provider>:<model>.")
        return None
    if not args.env_file or not args.key_env:
        raise Stop("--cloud needs both --env-file <path> and --key-env <NAME>: the file that holds the provider's key "
                   "and the name of the variable in it. Nothing was built or sent.")
    provider, _, model = args.cloud.partition(":")
    if provider not in CLOUD_PROVIDERS or not model:
        raise Stop(f"--cloud wants <provider>:<model>, the provider one of {', '.join(CLOUD_PROVIDERS)}.")
    if (args.models or args.list or args.check_engine or args.record_prompts or args.compare_prompts or args.seed_only
            or args.check_references or args.check_saved or args.http_parity or args.store_compat):
        raise Stop("--cloud is for question runs only, with no local model named.")
    if args.offer_views and args.no_views:
        raise Stop("--offer-views and --no-views cannot go together.")
    if args.cloud_values and args.no_sharing:
        raise Stop("--cloud-values needs data sharing on: leave out --no-sharing.")
    return {"provider": provider, "model": model, "values": args.cloud_values, "offer_views": args.offer_views,
            "key": read_key(args.env_file, args.key_env)}


def cloud_entry(commit, cloud):
    """The model's line in the built-in cloud list of the commit under test."""
    shown = git("show", f"{commit}:{CLOUD_LIST}")
    if shown.returncode:
        raise Stop(f"{commit} has no cloud model list ({CLOUD_LIST}).")
    for entry in json.loads(shown.stdout):
        if (entry["provider"], entry["model"]) == (cloud["provider"], cloud["model"]):
            return entry
    raise Stop(f"{cloud['provider']}:{cloud['model']} is not in {CLOUD_LIST} of commit {commit}. "
               "Only a committed candidate can be measured.")


def offer(source, cloud):
    """Sets `offered` (with --offer-views `sendViews` too) in the exported copy of the commit, never in the project."""
    path = source / CLOUD_LIST
    entries = json.loads(path.read_text())
    for entry in entries:
        if (entry["provider"], entry["model"]) == (cloud["provider"], cloud["model"]):
            entry["offered"] = True
            if cloud["offer_views"]:
                entry["sendViews"] = True
    path.write_text(json.dumps(entries, indent=1) + "\n")


# ---------- build and start the app copy ----------

def shape(value, path, found):
    """{field path: {JSON types}} of an answer, nested."""
    kind = {dict: "object", list: "array", str: "string", bool: "bool", int: "number", float: "number", type(None): "null"}[type(value)]
    if path:
        found.setdefault(path, set()).add(kind)
    if isinstance(value, dict):
        for name, child in value.items():
            shape(child, f"{path}.{name}" if path else name, found)
    elif isinstance(value, list):
        for child in value:
            shape(child, path + "[]", found)

def direct_opener(*handlers):
    """An opener for the app under test that ignores http_proxy and the like: its requests carry the provider's key,
    and Python does not leave 127.0.0.1 out of a proxy by itself."""
    return urllib.request.build_opener(urllib.request.ProxyHandler({}), *handlers)


class App:
    share_values = True  # the workspace setting "Share data values with the AI"; --no-sharing turns it off
    views = False  # save and confirm the views of samples/*/views.json; main() sets it
    cloud = None  # cloud_request(): the run asks a cloud model; main() sets it
    notice = None  # the app's notice once the cloud is on; a question or a setting that lets data out repeats it
    no_connection = False  # --no-connection: workspaces get a schema file and no connection; main() sets it
    schema_files = {}  # --schema-file, by set name

    def __init__(self, port, commit, data=None, key=None):
        """data and key: a data folder and master key shared with another app; else its own, gone with the app."""
        self.port, self.folder, self.process = port, None, None
        self.engine_port, self.port_in_api = OLLAMA_PORT, None
        self.settings = {}  # more settings for the app, by environment name
        self.saved_views = {}  # by sample database: SHA-256 of its views file, view names, seconds of each check
        self.schema_used = {}  # --no-connection, by set: the schema file, its SHA-256 and what the app said it read
        self.default_repairs = None  # the app's own, read once by repairs()
        self.data, self.key = data, key or base64.b64encode(secrets.token_bytes(32)).decode()  # throwaway key
        self.trace, self.step, self.quiet = None, "start", False  # trace: a list turns HTTP recording on
        self.base = f"http://127.0.0.1:{port}/api"
        self.jar = http.cookiejar.CookieJar()
        self.session_key = None  # the `key` of the sign-in answer; older commits give none
        self.opener = direct_opener(urllib.request.HTTPCookieProcessor(self.jar))
        self.commit, self.kind = resolve(commit), kind_of(commit)

    def run_tool(self, command, **options):
        build = subprocess.run(command, capture_output=True, text=True, **options)
        if build.returncode:
            raise Stop("The app did not build:\n" + (build.stdout + build.stderr)[-2000:])

    def build(self):
        """Returns (command, working folder, extra environment) that starts the freshly built app."""
        tool = "dotnet" if self.kind == "dotnet" else "cargo"
        if not shutil.which(tool):
            raise Stop(f"{tool} was not found.")
        self.folder = Path(tempfile.mkdtemp(prefix="dbsc-model-test-", dir=os.environ.get("TMPDIR")))
        src = self.folder / "src"
        src.mkdir()
        print(f"Building the app at commit {self.commit} ({self.kind}); source in {src}...", flush=True)
        archive = self.folder / "src.tar"
        subprocess.run(["git", "-C", str(ROOT), "archive", "-o", str(archive), self.commit], check=True)
        # -m: files get the time of now, so cargo cannot take an older commit's source for already built
        subprocess.run(["tar", "-xmf", str(archive), "-C", str(src)], check=True)
        if self.cloud:
            offer(src, self.cloud)
        if self.kind == "dotnet":
            out = self.folder / "app"
            self.run_tool(["dotnet", "publish", str(src / "src/DbSchemaChat.Web"), "-c", "Release", "-o", str(out),
                           "-nodeReuse:false", "-p:UseSharedCompilation=false"], cwd=src)
            return ["dotnet", str(out / "DbSchemaChat.Web.dll")], out, {"Kestrel__Endpoints__Http__Url": f"http://127.0.0.1:{self.port}"}
        # Rust build folders are large: always the project's own target/, never a temporary one.
        target = ROOT / "target"
        # The exported source is a second copy of the workspace's own packages: cargo would give it the same build
        # names as the working tree and could later take this commit's output for the tree's. A setting that differs
        # for those packages only gives them their own names in target/; the downloaded crates are still shared.
        own = [part for manifest in sorted(src.glob("crates/*/Cargo.toml"))
               for part in ("--config", f"profile.release.package.{manifest.parent.name}.codegen-units=17")]
        self.run_tool(["cargo", "build", "--release", "--offline", "--locked", "-p", "dbsc-app", *own], cwd=src,
                      env=dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "6")))
        binary = self.folder / "dbsc-app"  # a copy: another build may replace the one in target/
        shutil.copy2(target / "release/dbsc-app", binary)
        return [str(binary)], src, {"DBSC_PORT": str(self.port)}

    def start(self, user=None, sign_in=True, engine_port=OLLAMA_PORT):
        """engine_port: where the app finds its engine (EnginePort, read at start; ADR 0004, N1)."""
        if self.port == 5080:
            raise Stop("Port 5080 belongs to the live app. Choose another with --port.")
        with socket.socket() as s:
            if s.connect_ex(("127.0.0.1", self.port)) == 0:
                raise Stop(f"Port {self.port} is in use. Choose another with --port.")
        atexit.register(self.stop)
        command, cwd, extra = self.build()
        env = dict(os.environ, DataDir=str(self.data or self.folder / "data"), APP_MASTER_KEY=self.key, **self.settings, **extra)
        self.log = open(self.folder / "app.log", "w")
        self.command = (command, cwd, env)
        self.launch(engine_port)
        self.call("GET", "/health/ready")
        self.user = user or {"email": f"model-test-{uuid.uuid4().hex[:8]}@example.com", "password": secrets.token_urlsafe(16)}
        if sign_in:
            if not user:
                self.call("POST", "/auth/register", self.user)
            self.call("POST", "/auth/login", self.user)

    def launch(self, engine_port):
        """Runs the built app and waits until it is ready; records nothing."""
        command, cwd, env = self.command
        self.engine_port = engine_port
        self.process = subprocess.Popen(command, cwd=cwd, env=dict(env, EnginePort=str(engine_port)),
                                        stdout=self.log, stderr=subprocess.STDOUT)
        for _ in range(60):
            if self.process.poll() is not None:
                raise Stop("The app stopped at start:\n" + (self.folder / "app.log").read_text()[-2000:])
            try:
                self.quiet = True  # how often it is asked depends on the start-up time
                self.call("GET", "/health/ready", timeout=2)
                break
            except (OSError, RuntimeError):
                time.sleep(0.5)
        else:
            raise Stop("The app did not become ready in 30 seconds.")
        self.quiet = False

    def engine(self, args, port, **more):
        """Points the app at the engine on this port and saves the options. An app from before ADR 0004 N1 (the
        reference) takes the port among its options; a later one only at start, so it is started again."""
        if self.port_in_api is None:
            self.quiet = True
            self.port_in_api = "enginePort" in self.call("GET", "/ai/options")["options"]
            self.quiet = False
        if self.port_in_api:
            more["enginePort"] = port
        elif port != self.engine_port:
            self.end_process()
            self.launch(port)
        return self.call("PUT", "/ai/options", options(self, args, **more))

    def turn_cloud_on(self):
        """The key through the app's own route, then the switch with the notice the app shows."""
        provider, key = self.cloud["provider"], self.cloud["key"]
        try:
            self.call("PUT", f"/ai/cloud/keys/{provider}", {"key": key})
            shown = self.call("GET", "/ai")["cloud"]["notice"]
            self.call("PUT", "/ai/cloud", {"on": True, "provider": provider, "model": self.cloud["model"],
                                           "notice": shown}, timeout=60)
            state = self.call("GET", "/ai")["cloud"]
            self.notice = state["notice"]  # turning a provider on gives a new one
        except (RuntimeError, OSError, KeyError, TypeError) as error:
            raise Stop(f"The cloud could not be turned on: {type(error).__name__}: {error}".replace(key, "<key>"))
        if not state.get("on") or (state.get("provider"), state.get("model")) != (provider, self.cloud["model"]):
            raise Stop(f"The app says the cloud is not on for {provider}:{self.cloud['model']}.")
        print(f"Cloud on: {provider}:{self.cloud['model']}. The sample schema details and questions"
              f"{' and sample values' if self.cloud['values'] else ''} are sent to it.", flush=True)

    def usage(self):
        """Today's count, tokens and cost, as the app reports them."""
        return self.call("GET", "/ai")["cloud"].get("usage")

    def repairs(self, args):
        """maxRepairs as sent: --max-repairs, else the default of this app (`defaults` of GET /ai/options)."""
        if args.max_repairs is not None:
            return args.max_repairs
        if self.default_repairs is None:
            quiet, self.quiet = self.quiet, True
            self.default_repairs = self.call("GET", "/ai/options")["defaults"]["maxRepairs"]
            self.quiet = quiet
        return self.default_repairs

    def end_process(self):
        if self.process and self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(15)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()

    def stop(self):
        self.end_process()
        if self.folder and self.folder.exists():
            shutil.rmtree(self.folder, ignore_errors=True)
            print(f"App stopped, temp folder removed: {not self.folder.exists()}", flush=True)

    def call(self, method, path, body=None, content_type="application/json", timeout=60, headers=None, anonymous=False):
        data = body if isinstance(body, bytes) else json.dumps(body).encode() if body is not None else None
        headers = {"Content-Type": content_type, "X-Requested-With": "dbsc"} if headers is None else headers
        if self.session_key and not anonymous:
            headers = {**headers, "X-Dbsc-Key": self.session_key}
        request = urllib.request.Request(self.base + path, data, headers, method=method)
        opener = direct_opener() if anonymous else self.opener
        try:
            with opener.open(request, timeout=timeout) as response:
                status, text = response.status, response.read()
        except urllib.error.HTTPError as error:
            status, text = error.code, error.read()
        self.record(method, path, status, text)
        if status >= 400:
            raise RuntimeError(f"{status} {text.decode(errors='replace')[:400]}")
        answer = json.loads(text) if text else None
        if path == "/auth/login" and "key" in answer:
            self.session_key = answer["key"]
        return answer

    def record(self, method, path, status, text):
        """Names, types and codes of an answer for --http-parity; no values except outcome words and messages."""
        if self.trace is None or self.quiet:
            return
        try:
            body = json.loads(text) if text else None
        except ValueError:
            body = None
        fields = {}
        shape(body, "", fields)
        top = body if isinstance(body, dict) else {}
        error = top.get("error") if isinstance(top.get("error"), dict) else {}
        self.trace.append({"step": self.step, "method": method, "path": re.sub(r"/\d+(?=/|\?|$)", "/{id}", path),
                           "status": status, "code": error.get("code", ""), "outcome": str(top.get("status", "")),
                           "message": re.sub(r"\d+", "N", str(error.get("message", ""))), "reason": str(top.get("reason", "")),
                           "body": "" if body is not None or not text else "not JSON",
                           "fields": {k: sorted(v) for k, v in fields.items()}})

    def send(self, path, body):
        """A request whose answer is read later, or never: closing it is what the screen's Cancel does."""
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=400)
        connection.request("POST", "/api" + path, json.dumps(body), {
            "Content-Type": "application/json", "X-Requested-With": "dbsc",
            "Cookie": "; ".join(f"{c.name}={c.value}" for c in self.jar),
            **({"X-Dbsc-Key": self.session_key} if self.session_key else {})})
        return connection

    def upload(self, base, name, content, field="file", method="POST", route="/sources"):
        boundary = uuid.uuid4().hex
        body = (f'--{boundary}\r\nContent-Disposition: form-data; name="{field}"; filename="{name}"\r\n\r\n'.encode()
                + content + f"\r\n--{boundary}--\r\n".encode())
        return self.call(method, base + route, body, f"multipart/form-data; boundary={boundary}")

    def upload_schema(self, base, db, folder, kind, name):
        """--no-connection: one schema file with its dialect instead of a connection and a schema read."""
        key = name if kind == "postgres" else f"{name}-{kind}"
        path = self.schema_files.get(key)
        if not path:
            path = SCHEMA_ONLY / f"{db}-{kind}.schema.sql"
            if not path.is_file():
                path = folder / f"{kind}.sql"
        raw = path.read_bytes()
        try:
            answer = self.upload(base, path.name, raw, method="PUT", route=f"/schema?dialect={kind}")
        except RuntimeError as error:
            if str(error).startswith(("404", "405")):
                raise Stop("this commit has no schema-file route")
            raise Stop(f"The schema file {path} was refused: {error}")
        shown = str(path.relative_to(ROOT)) if path.is_relative_to(ROOT) else path.name
        self.schema_used[key] = {"file": shown, "sha256": hashlib.sha256(raw).hexdigest(), "answer": answer}
        print(f"Schema file for {key}: {shown}", flush=True)

    def workspace(self, db, folder, env, kind="postgres", name=None):
        wid = self.call("POST", "/workspaces", {"name": f"{db} {uuid.uuid4().hex[:4]}"})["id"]
        base = f"/workspaces/{wid}"
        mssql = kind == "sqlserver"
        if self.no_connection:
            self.upload_schema(base, db, folder, kind, name or db)
        else:
            self.call("PUT", base + "/connection", {"kind": kind, "host": "127.0.0.1", "port": 51433 if mssql else 55432,
                                                    "database": db, "username": "dbsc_ro",
                                                    "password": env["DEMO_RO_PASSWORD"], "useTls": mssql, "trustCert": mssql})
            self.call("POST", base + "/introspect", timeout=180)
        for detail in ("dictionary.csv", "description.md", "er.mmd"):
            self.upload(base, detail, (folder / detail).read_bytes())
        knowledge = self.call("GET", base + "/knowledge")
        guessed = [j for j in knowledge["doc"]["joins"] if not j.get("confirmed")]
        for join in guessed:
            join["confirmed"] = True
        if guessed:
            self.call("PUT", base + "/knowledge", {"version": knowledge["version"], "doc": knowledge["doc"]})
        # stated in both cases: off leaves values out of the prompt (ADR 0004, N2)
        settings = {"maxRows": RUN_ROWS, "timeoutSeconds": RUN_SECONDS, "shareDataValues": self.share_values}
        if self.cloud:  # without localOnly false every answer would be a local one (ADR 0002, section 11)
            # what a change that opens something says it saw: the switches as read now, not what a new workspace should hold
            read = self.call("GET", base)["settings"]
            settings.update(localOnly=False, shareDataValuesCloud=self.cloud["values"], notice=self.notice,
                            shown={key: read[key] for key in ("localOnly", "shareDataValues", "shareDataValuesCloud")})
        self.call("PUT", base + "/settings", settings)
        if self.cloud:
            stored = self.call("GET", base)["settings"]
            if stored.get("localOnly") is not False or stored.get("shareDataValuesCloud") is not self.cloud["values"]:
                raise Stop(f"Workspace {db}: the app did not store the cloud settings. Nothing was asked.")
        info = {"tables": len(knowledge["doc"]["tables"]), "joins": len(knowledge["doc"]["joins"]), "joins_confirmed_by_test": len(guessed)}
        if self.views and not mssql and (folder / "views.json").exists():
            info["views"] = self.confirm_views(base, db, folder / "views.json")
        print(f"Workspace {db} ({kind}): {info}", flush=True)
        return base, info

    def confirm_views(self, base, db, file):
        """Saves every view of the file as confirmed (the app checks it on the database); returns how many."""
        raw, seconds = file.read_bytes(), {}
        version = self.call("GET", base + "/knowledge")["version"]
        for view in json.loads(raw)["views"]:
            name, started = view["name"], time.time()
            body = {key: view[key] for key in ("meaning", "sql", "notes", "columns") if key in view}
            try:
                version = self.call("PUT", f"{base}/views/{name}", {**body, "version": version, "confirmed": True},
                                    timeout=120)["version"]
            except (RuntimeError, OSError) as error:
                raise Stop(f"View {name} of {db} was refused: {error}")
            seconds[name] = round(time.time() - started, 2)
            print(f"View {db} {name}: accepted, checked in {seconds[name]:.2f} s", flush=True)
        self.saved_views[db] = {"sha256": hashlib.sha256(raw).hexdigest(), "names": list(seconds), "check_seconds": seconds}
        return len(seconds)


def sharing():
    return "on" if App.share_values else "off"


def options(app, args, **override):
    """PUT /ai/options: every field, so nothing depends on what was saved before."""
    return {"contextTokens": args.num_ctx, "maxOutputTokens": args.max_output, "keepAlive": "10m", "think": args.think,
            "gpuLayers": args.gpu_layers, "threads": args.threads, "modelTimeoutSeconds": args.time_limit,
            "maxRepairs": app.repairs(args), **override}


def wait_for(condition, seconds, pause=0.2):
    end = time.time() + seconds
    while time.time() < end:
        value = condition()
        if value:
            return value
        time.sleep(pause)
    return None


def select(app, model):
    """Choose the model as the screen does, and wait until the prewarm has it in memory."""
    app.call("PUT", "/ai/selected", {"modelId": model["id"]})
    if not wait_for(lambda: any(m["name"] == model["tag"] for m in resident()), 120):
        raise Stop(f"{model['tag']} was selected but Ollama did not load it within 120 seconds.")


# ---------- asking and scoring ----------

def ask(app, base, body, limit):
    started = time.time()
    if app.cloud:  # what the screen said when it said "this question leaves the computer": notice, model, values
        body = {**body, "notice": app.notice, "cloudModel": app.cloud["model"],
                "cloudValues": app.share_values and app.cloud["values"]}
    try:
        answer = app.call("POST", base + "/ask", body, timeout=limit + 1)
        return answer, None, time.time() - started
    except (RuntimeError, OSError) as error:
        return None, str(getattr(error, "reason", error)), time.time() - started


def wait_until_idle(app, base):
    for _ in range(120):
        try:
            if not app.call("GET", base + "/progress")["running"]:
                return
        except (RuntimeError, OSError):
            pass
        time.sleep(1)
    raise Stop("The app is still busy two minutes after a time limit.")


def classify_error(note):
    low = note.lower()
    if "did not finish within" in low or "timed out" in low or "did not answer within" in low:  # the last: a cloud model
        return "timeout"
    if "needs about" in low or "does not fit" in low:
        return "too_big"
    if "cut off" in low or "usable answer" in low:
        return "unusable"
    return "error"


def add_details(total, details):
    if not details:
        return total
    total = dict(total or {})
    for key, value in details.items():
        if key in ("tables", "views", "modelSql"):  # lists and texts: nothing to add up
            continue
        if key in ("promptChars", "tableCount"):
            total[key] = value
        elif isinstance(value, (int, float)):
            total[key] = total.get(key, 0) + value
    return total


def one_question(app, base, q, expected, same, limit, execute=None):
    """execute: with --no-connection, runs and scores the SQL of a not_run answer (score_sql)."""
    record = {"id": q["id"], "type": q["type"], "question": q["question"], "expect": q["expect"], "asked": False}
    answer, note, seconds = ask(app, base, {"question": q["question"]}, limit)
    sources = [(answer["status"], answer.get("model") or "")] if answer else []
    details = add_details(None, answer and answer.get("details"))
    calls = [answer["details"]] if answer and answer.get("details") else []
    if answer and answer["status"] == "clarify":
        record.update(asked=True, clarify=answer["question"], options=answer["options"])
        if q["expect"] == "clarify":
            answer, note, more = ask(app, base, {"conversationId": answer["conversationId"], "replyTo": answer["messageId"], "question": q["reply"]}, limit)
            seconds += more
            sources += [(answer["status"], answer.get("model") or "")] if answer else []
            details = add_details(details, answer and answer.get("details"))
            calls += [answer["details"]] if answer and answer.get("details") else []
    ran_here = None  # --no-connection: (outcome, rows, database error) of the SQL this script ran
    if note is not None:
        outcome = classify_error(note)
        record["note"] = note
        wait_until_idle(app, base)
    else:
        status = answer["status"]
        if execute and status == "answered":
            raise Stop(f"{q['id']}: the app says it ran SQL in a workspace without a connection. The run stops here.")
        if execute and status == "not_run":
            ran_here = execute(answer["sql"])
            outcome, rows, error = ran_here
            if not error:
                record["rows"] = [rows, None if expected is None else len(expected)]
                if q["expect"] == "clarify" and not record["asked"]:
                    record["matches_intended"] = outcome == "correct"
                    outcome = "no-clarify"
        elif status == "answered" and q["type"] == "starter":
            outcome = "unjudged"
            record["result"] = {"columns": answer["columns"], "row_count": len(answer["rows"]), "rows": answer["rows"][:25]}
        elif status == "answered":
            right = expected is not None and not answer["truncated"] and same(expected, answer["rows"])
            if q["expect"] == "clarify" and not record["asked"]:
                outcome = "no-clarify"
                record["matches_intended"] = right
            else:
                outcome = "correct" if right else "wrong"
            record["rows"] = [len(answer["rows"]), None if expected is None else len(expected)]
        elif status == "clarify":
            outcome = {"clarify": "asked-again", "cannot_answer": "asked-not-cannot"}.get(q["expect"], "asked")
        elif status == "cannot_answer":
            outcome = "correct" if q["expect"] == "cannot_answer" else "cannot_answer"
        elif status == "blocked":
            outcome = "blocked"
        else:
            outcome = "unusable" if "usable answer" in answer.get("reason", "") else "db_error"
    got = answer or {}
    record.update(outcome=outcome, seconds=round(seconds, 1), sql=got.get("sql", ""), repairs=got.get("repairs", 0),
                  reason=got.get("reason", ""), explanation=got.get("explanation", ""), assumptions=got.get("assumptions", []),
                  details=details,
                  views_sent=sorted({name for d in calls for name in d.get("views") or []}),
                  through_view=bool((got.get("details") or {}).get("modelSql")))
    if ran_here and ran_here[2]:
        record["reason"] = ran_here[2]
    if record["through_view"]:  # "sql" is what ran, with the views in front; this is what the model wrote
        record["model_sql"] = got["details"]["modelSql"]
    if "modelReply" in got:  # the start of a reply the app could not use
        record["model_reply"] = got["modelReply"]
    # tokens per model call: what has to fit in the context
    per_call = [d["promptTokens"] / d["modelCalls"] for d in calls if d.get("promptTokens") and d.get("modelCalls")]
    record["prompt_tokens_per_call"] = round(max(per_call)) if per_call else None
    if app.cloud:  # provider, model, tokens and cost of this question, as the app reports them
        cost = (details or {}).get("costMicroUsd")
        record.update(provider=app.cloud["provider"], answered_by=[model for _, model in sources],
                      not_from_cloud=any((status == "answered" or model) and not model.startswith(app.cloud["provider"] + ":")
                                         for status, model in sources),
                      tokens_in=(details or {}).get("promptTokens"), tokens_out=(details or {}).get("outputTokens"),
                      cost_usd=None if cost is None else cost / 1e6)
    return record


# ---------- results ----------

def summarise(run):
    s = run["settings"]
    cloud = run.get("cloud")
    lines = [f"# {'Cloud' if cloud else 'Local'} model test run {run['started']}", "",
             f"App commit {run['commit']}. Answers from {cloud['provider']}:{cloud['model']}, over the internet."
             if cloud else
             f"App commit {run['commit']}. Speed is this Mac, CPU only, {s['threads']} threads: not an office PC.",
             "Settings: " + ", ".join(f"{k} {v}" for k, v in s.items()) + ".", "",
             "Scoring: same rows in any order, every reference column matched by an answer column, extra columns accepted,",
             "numbers within 0.011. A question that should be asked back passes only if the app asked first.", ""]
    mode = run.get("mode")
    if mode:
        lines += [f"Mode: {mode}. The app had only a schema file and ran nothing; this test ran each SQL it gave as not_run,",
                  "as the read-only account, in a read-only transaction with the time and row limit of a run.", ""]
    for block in run["sets"]:
        records = block["records"]
        lines += [f"## {block['set']}: {block['model']}" + (f" ({mode})" if mode else ""), ""]
        good = sum(r["outcome"] == "correct" for r in records)
        if block["set"] in STARTER_SETS:
            answered = sum(r["outcome"] == "unjudged" for r in records)
            lines.append(f"**{answered} of {len(records)} ran.** No reference SQL: each answer is judged by reading its SQL and rows (in the .json).")
        else:
            lines.append(f"**{good} correct of {len(records)} asked** (set has {block['questions']} scored questions).")
        if block.get("stopped"):
            lines.append(f"Stopped: {block['stopped']}.")
        lines.append("")
        lines.append(f"| Outcome{f' ({mode})' if mode else ''} | Count | Questions |")
        lines.append("|---|---|---|")
        for key, label in OUTCOMES:
            ids = [r["id"] for r in records if r["outcome"] == key]
            if ids:
                lines.append(f"| {label} | {len(ids)} | {', '.join(ids)} |")
        lines.append("")
        if records:
            seconds = [r["seconds"] for r in records]
            tokens = [r["prompt_tokens_per_call"] for r in records if r["prompt_tokens_per_call"]]
            chars = [r["details"]["promptChars"] for r in records if r.get("details")]
            lines.append(f"- Seconds per question: median {statistics.median(seconds):.1f}, max {max(seconds):.1f} (first: {seconds[0]:.1f}{'' if cloud else '; the model was already loaded'}).")
            if cloud:
                costs = [r["cost_usd"] for r in records if r.get("cost_usd") is not None]
                lines.append(f"- Tokens as reported: {sum(r.get('tokens_in') or 0 for r in records)} in, "
                             f"{sum(r.get('tokens_out') or 0 for r in records)} out. Cost as reported: "
                             + (f"USD {sum(costs):.6f} for {len(costs)} questions." if costs else "none."))
                lines.append(f"- The app's cloud usage after the set: {json.dumps(block.get('usage'))}")
            elif tokens:
                lines.append(f"- Prompt tokens per model call: median {statistics.median(tokens):.0f}, max {max(tokens)}; context {s['num_ctx']}. Prompt characters max {max(chars)}.")
            lines.append(f"- Repair attempts used on {sum(r['repairs'] > 0 for r in records)} questions.")
        if not cloud:
            lines.append(f"- `ollama ps` while loaded: {'; '.join(block.get('memory', [])) or 'not captured'}")
        lines.append(f"- Workspace: {block['workspace']}")
        lines.append("")
    if run.get("notes"):
        lines += ["## Notes", ""] + [f"- {n}" for n in run["notes"]]
    return "\n".join(lines).rstrip() + "\n"


def save(run, stem):
    stem.parent.mkdir(parents=True, exist_ok=True)
    stem.with_suffix(".json").write_text(json.dumps(run, indent=1))
    stem.with_suffix(".md").write_text(summarise(run))


def run_set(app, env, args, run, stem, name, model, same):
    db, folder, file, kind = set_of(name)
    starter = name in STARTER_SETS
    chosen = [] if starter else [q for q in questions(file, kind) if "void" not in q]
    total = len(chosen)
    if args.limit:
        chosen = chosen[:args.limit]
    expected = {q["id"]: expected_rows(env, db, kind, q["sql"]) if q["sql"] else None for q in chosen}
    base, info = app.workspace(db, folder, env, kind=kind, name=db if name == MSSQL_SET or starter else name)
    if starter:
        chosen = starter_questions(app, base)
        total, expected = len(chosen), {q["id"]: None for q in chosen}
    if app.no_connection:
        run["schema_files"][name] = app.schema_used[name]
    if db in app.saved_views:
        run["views"][db] = app.saved_views[db]
    app.call("PUT", "/ai/options", options(app, args))
    if not app.cloud:
        select(app, model)
    tag = model["tag"]
    block = {"set": name, "model": tag, "model_id": model["id"],
             "digest": "" if app.cloud else installed_models()[tag]["digest"][:12],
             "questions": total, "workspace": info, "records": [], "memory": []}
    run["sets"].append(block)
    for number, q in enumerate(chosen, 1):
        execute = (lambda sql: score_sql(env, db, sql, expected[q["id"]], same, kind)) if app.no_connection else None
        record = one_question(app, base, q, expected[q["id"]], same, args.time_limit, execute)
        block["records"].append(record)
        if app.cloud:
            block["usage"] = app.usage()
            if record["not_from_cloud"]:
                save(run, stem)
                raise Stop(f"{name} {q['id']}: answered by {record['answered_by']}, not by a {app.cloud['provider']}: "
                           "model. The run is not a measurement of the cloud model and stops here.")
        elif number <= 2:
            block["memory"] = [m for m in loaded_models() if m.startswith(tag)] or block["memory"]
        save(run, stem)
        print(f"{name} {tag} {number}/{len(chosen)} {q['id']:4} {record['outcome']:16} {record['seconds']:6}s "
              f"{record.get('note') or record['reason']}"[:200], flush=True)
        if name == "bigshop-hard" and args.stop_after_zero and number == args.stop_after_zero and number < len(chosen) \
                and not any(r["outcome"] == "correct" for r in block["records"]):
            block["stopped"] = f"none of the first {number} hard questions was right (stop rule)"
            print(f"Stopping {name} for {tag}: {block['stopped']}", flush=True)
            break
    save(run, stem)


def run_questions(app, env, args, models, sets):
    same = comparer()
    started = datetime.now()
    kind, tail = "local-models-run", f"-o{args.max_output}"
    if app.cloud:  # the output limit of a cloud call is fixed in the app; the name says which run of section 7 it is
        kind = "cloud-run"
        tail = (f"-{app.cloud['provider']}-{re.sub(r'[^A-Za-z0-9.]+', '-', app.cloud['model'])}"
                f"{'-views' if app.cloud['offer_views'] else ''}{'-values' if app.cloud['values'] else ''}")
    if app.no_connection:
        kind += f"-{started:%Y%m%d-%H%M%S}-noconn"
    else:
        kind += f"-{started:%Y%m%d-%H%M%S}"
    stem = ANALYSIS / f"{kind}-{'all' if sets == list(SETS) else '-'.join(sets)}{tail}"
    version = "" if app.cloud else subprocess.run(["ollama", "--version"], capture_output=True, text=True).stdout.strip()
    run = {"started": f"{started:%Y-%m-%d %H:%M}", "commit": app.commit, "ollama": version, "sets": [], "notes": [],
           "views": {},  # by sample database; empty with --no-views
           "settings": {"threads": args.threads, "gpu_layers": args.gpu_layers, "think": args.think, "num_ctx": args.num_ctx,
                        "max_output": args.max_output, "time_limit_s": args.time_limit, "temperature": 0, "max_repairs": None,  # filled once the app runs
                        "data_sharing": sharing(), "views": "on" if app.views else "off", "limit": args.limit or "none"}}
    if app.no_connection:
        run["mode"] = run["settings"]["mode"] = "no connection"
        run["schema_files"] = {}
    if app.cloud:
        run["cloud"] = {"provider": app.cloud["provider"], "model": app.cloud["model"], "values_sent": app.cloud["values"],
                        "offered": "set to true in the exported copy of the commit only",
                        "send_views": "set to true in the exported copy of the commit only" if app.cloud["offer_views"]
                        else "as committed", "daily_limit": CLOUD_DAILY_LIMIT}
        app.settings["CloudDailyLimit"] = str(CLOUD_DAILY_LIMIT)
        run["notes"].append("threads, gpu_layers, think, num_ctx, max_output and time_limit_s are settings of the local "
                            "engine: the app's limits for a cloud call are fixed in its code.")
    before = [] if app.cloud else loaded_models()
    if before:
        run["notes"].append(f"Models already loaded in Ollama at the start: {'; '.join(before)}")
    try:
        app.start()
        if app.cloud:
            app.turn_cloud_on()
        run["settings"]["max_repairs"] = app.repairs(args)
        for name in sets:  # set first, so every model has an early result
            for model in models:
                for attempt in (1, 2):
                    run_set(app, env, args, run, stem, name, model, same)
                    state = bigshop_state() if set_of(name)[0] == "bigshop" else "ok"
                    if state == "ok":
                        break
                    if app.cloud:  # no second run of a cloud set (ADR 0002, section 7); it would be paid again
                        run["notes"].append(f"{name}: bigshop was {state} after the set; reseeded, not asked again. "
                                            "This set is not to be trusted.")
                        check_databases()
                        break
                    run["notes"].append(f"{name} {model['tag']}: bigshop was {state} after the set (database crash?); reseeded"
                                        + (" and ran the set again." if attempt == 1 else "; the second attempt is not to be trusted."))
                    check_databases()
                    if attempt == 1:
                        run["sets"].pop()
                save(run, stem)
    finally:
        app.stop()
        if run["sets"]:
            save(run, stem)
            if app.cloud:
                forms = (app.cloud["key"], json.dumps(app.cloud["key"])[1:-1])  # the second: as written into JSON
                holds = [f for f in (stem.with_suffix(".json"), stem.with_suffix(".md"))
                         if any(form in f.read_text() for form in forms)]
                for file in holds:
                    file.unlink()
                if holds:
                    raise Stop(f"A result file held the key and was deleted: {', '.join(f.name for f in holds)}.")
                print("Checked: no result file holds the key.", flush=True)
            print(f"Results: {stem}.md and .json", flush=True)


# ---------- engine check ----------

PASS, FAIL, UNCHECKED = "pass", "fail", "could-not-check"
SIMPLE = "How many products are there in each category?"
LONGER = "Which 5 products have the highest total sales value?"


def passed(ok):
    return PASS if ok else FAIL


def check_engine(app, env, args, model, shop, big):
    """Every step goes through the app; Ollama and the process list are only read."""
    tag, results, normal = model["tag"], [], options(app, args)

    def step(item, work):
        try:
            result, evidence = work()
        except (Stop, RuntimeError, OSError, KeyError, ValueError, TypeError) as error:
            result, evidence = UNCHECKED, f"{type(error).__name__}: {error}"[:300]
        finally:
            app.call("PUT", "/ai/options", normal)
        results.append({"item": item, "result": result, "evidence": evidence})
        print(f"{tag} {item:28} {result:15} {evidence}"[:260], flush=True)

    def unload():
        app.call("PUT", "/ai/options", options(app, args, keepAlive="0"))
        app.call("PUT", "/ai/selected", {"modelId": model["id"]})  # loads and unloads at once
        if not wait_for(lambda: not resident(), 60):
            raise Stop(f"Still loaded: {[m['name'] for m in resident()]}")
        time.sleep(1)

    def usable(answer, note):
        return note is None and answer["status"] in ("answered", "clarify", "cannot_answer", "blocked")

    def reachable():
        engine = app.call("GET", "/ai")["engine"]
        direct = ollama("/api/version")["version"]
        return passed(engine["state"] == "running" and engine["version"] == direct), \
            f"GET /ai engine {engine['id']} {engine['state']} {engine['version']}; Ollama says {direct}"

    def ready():
        view = next(m for m in app.call("GET", "/ai")["models"] if m["id"] == model["id"])
        return passed(view["state"] == "ready" and not view["message"]), \
            f"GET /ai model {view['id']} ({view['name']}) state {view['state']} {view['message']}"

    def loads_once():
        unload()
        app.call("PUT", "/ai/options", normal)
        runners = set(engine_processes())
        started = time.time()
        select(app, model)
        seconds = time.time() - started
        time.sleep(1)
        new = set(engine_processes()) - runners
        now, lines = resident(), loaded_models()
        ok = len(now) == 1 and now[0]["context_length"] == args.num_ctx and now[0]["size_vram"] == 0 and len(new) == 1
        ok = ok and len(lines) == 1 and "100% CPU" in lines[0]
        return passed(ok), f"ollama ps: {'; '.join(lines)} (loaded in {seconds:.1f}s, new runner processes: {len(new)})"

    def no_reload():
        select(app, model)
        time.sleep(1)
        before = set(engine_processes())
        answer, note, seconds = ask(app, shop, {"question": SIMPLE}, args.time_limit)
        after = set(engine_processes())
        if note is not None:
            return UNCHECKED, note[:200]
        load = answer["details"]["loadMs"]
        return passed(before == after and load is not None and load < 500), \
            f"same engine processes before and after: {before == after}; loadMs {load}; question took {seconds:.1f}s"

    def simple():
        answer, note, seconds = ask(app, shop, {"question": SIMPLE}, args.time_limit)
        if note is not None:
            return FAIL, note[:250]
        rows = reference("shop", "SELECT p_cat, COUNT(*) FROM prd_mst GROUP BY p_cat")
        right = comparer()(rows, answer["rows"]) if answer["status"] == "answered" else False
        return passed(usable(answer, note)), (f"\"{SIMPLE}\" status {answer['status']} in {seconds:.1f}s, rows correct: {right}; "
                                              f"{answer['sql'] or answer['question'] or answer['explanation']}")[:250]

    def writing(connection, seconds):
        """Seconds until the model's first character, or None if the answer came or nothing did."""
        started = time.time()
        while time.time() - started < seconds:
            now = app.call("GET", shop + "/progress")
            if now["running"] and now["stage"] == "model" and now["chars"] > 0:
                return time.time() - started
            time.sleep(0.1)
        return None

    def cancel():
        select(app, model)
        first = app.send(shop + "/ask", {"question": LONGER})
        began = writing(first, args.time_limit)
        if began is None:
            first.close()
            return UNCHECKED, "the reply was never seen while being written"
        busy = cpu_used(0.5)
        chars = app.call("GET", shop + "/progress")
        first.sock.shutdown(socket.SHUT_RDWR)
        first.close()
        time.sleep(1)
        idle = cpu_used(3)
        running = app.call("GET", shop + "/progress")["running"]
        if not chars["running"]:
            return UNCHECKED, "the reply finished before Cancel"
        second = app.send(shop + "/ask", {"question": LONGER})
        again = writing(second, args.time_limit)
        second.getresponse().read()
        second.close()
        ok = idle < 0.5 and not running and again is not None and again <= began + 3
        return passed(ok), (f"cancelled at {chars['chars']} chars; engine CPU {busy:.1f}s in 0.5s before, {idle:.2f}s in 3s after; "
                            f"app still running: {running}; first character {began:.1f}s, next question "
                            f"{'never' if again is None else f'{again:.1f}s'}")

    def time_limit():
        select(app, model)
        # one thread and the 69-table prompt: certain to need more than the shortest allowed limit
        app.call("PUT", "/ai/options", options(app, args, modelTimeoutSeconds=10, threads=1))
        answer, note, seconds = ask(app, big, {"question": "What is the total sales value by product category this year?"}, 60)
        if note is None:
            return UNCHECKED, f"answered in {seconds:.1f}s, inside the 10s limit"
        # how long the engine goes on working for a question nobody waits for
        since = time.time()
        idle = wait_for(lambda: cpu_used(1) < 0.2, 120, 0)
        busy = time.time() - since
        app.call("PUT", "/ai/options", normal)
        after, late, again = ask(app, shop, {"question": SIMPLE}, args.time_limit)
        # fired and recovered: the app gave its message, and the next question got through to the model (usable or not)
        ok = "did not finish within 10 seconds" in note and bool(idle) and (usable(after, late) or classify_error(late) == "unusable")
        return passed(ok), (f"after {seconds:.1f}s: {note[:110]}; engine idle {'after ' + format(busy, '.0f') + 's' if idle else 'not within 120s'}; "
                            f"next question {after['status'] if after else late[-90:]} in {again:.1f}s")

    def keep_alive_zero():
        select(app, model)
        app.call("PUT", "/ai/options", options(app, args, keepAlive="0"))
        answer, note, seconds = ask(app, shop, {"question": SIMPLE}, args.time_limit)
        if note is not None and classify_error(note) != "unusable":  # a cut-off reply was still served with keep-alive 0
            return UNCHECKED, note[:200]
        gone = wait_for(lambda: not resident(), 10)
        outcome = answer["status"] if answer else "reply cut off"
        return passed(bool(gone)), f"question {outcome} in {seconds:.1f}s; ollama ps after: {'; '.join(loaded_models()) or 'empty'}"

    def unreachable():
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            closed = s.getsockname()[1]
        app.engine(args, closed)
        engine = app.call("GET", "/ai")["engine"]
        answer, note, seconds = ask(app, shop, {"question": SIMPLE}, 30)
        app.engine(args, OLLAMA_PORT)
        back = app.call("GET", "/ai")["engine"]["state"]
        ok = engine["state"] == "engine_not_running" and note is not None and note.startswith("502") \
            and "ENGINE_NOT_RUNNING" in note and back == "running"
        return passed(ok), f"GET /ai {engine['state']} \"{engine['message']}\"; ask: {(note or answer['status'])[:130]}; port restored: {back}"

    app.call("PUT", "/ai/options", normal)
    for item, work in [("engine reachable", reachable), ("model shown ready", ready), ("select loads it once", loads_once),
                       ("next question no reload", no_reload), ("simple question usable", simple),
                       ("cancel stops the engine", cancel), ("model time limit", time_limit),
                       ("unload with keep-alive 0", keep_alive_zero), ("unreachable engine port", unreachable)]:
        step(item, work)
    return results


def run_engine_check(app, env, args, models):
    app.start()
    report = {"started": f"{datetime.now():%Y-%m-%d %H:%M}", "commit": app.commit, "kind": app.kind,
              "ollama": ollama("/api/version")["version"], "settings": {**options(app, args), "data_sharing": sharing()}, "models": {}}
    path = ANALYSIS / f"local-models-engine-check{'' if app.kind == 'dotnet' else '-rust'}.json"
    shop, _ = app.workspace("shop", SHOP, env)
    big, _ = app.workspace("bigshop", BIG, env)
    for model in models:
        report["models"][model["id"]] = {"tag": model["tag"], "items": check_engine(app, env, args, model, shop, big)}
        path.write_text(json.dumps(report, indent=1) + "\n")
    app.stop()
    print(f"Results: {path}", flush=True)


# ---------- prompt parity: a stub engine that records what the app sends ----------

def reply(status, **more):
    return {"status": status, "sql": "", "explanation": "stub", "assumptions": [], "question": "", "options": [],
            "tables_used": [], **more}


def shaped(canned, request):
    """The canned reply in the form the request asks for: the seven fields (an app before Phase 2 step 1), the two
    fields of the json profile, or for sql-block an SQL block or a CANNOT line."""
    form = request.get("format")
    if form and "status" in form.get("properties", {}):
        return json.dumps(canned)
    sql = canned["sql"] if canned["status"] == "sql" else ""
    why = "" if sql else canned["explanation"]
    if form:
        return json.dumps({"sql": sql, "cannot": why})
    return f"```sql\n{sql}\n```" if sql else f"CANNOT: {why}"


class StubEngine(http.server.ThreadingHTTPServer):
    """Speaks just enough of Ollama's API on loopback. Records each POST body as sent; answers with a canned reply."""

    def __init__(self, models):
        self.models, self.requests, self.queue, self.delay = models, [], [], 0
        super().__init__(("127.0.0.1", 0), StubHandler)
        threading.Thread(target=self.serve_forever, daemon=True).start()

    def handle_error(self, request, client_address):
        pass  # the app hangs up on a cancelled question


class StubHandler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def answer(self, body):
        data = json.dumps(body).encode() + b"\n"
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/api/version":
            self.answer({"version": "0.0.0-stub"})
        elif self.path == "/api/tags":
            self.answer({"models": [{"name": m["tag"], "digest": m["digest"]} for m in self.server.models]})
        else:
            self.answer({"models": []})

    def do_POST(self):
        if "chunked" in self.headers.get("Transfer-Encoding", ""):
            body = b""
            while size := int(self.rfile.readline().strip() or b"0", 16):
                body += self.rfile.read(size)
                self.rfile.readline()
            self.rfile.readline()
        else:
            body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        self.server.requests.append((self.path, body.decode()))
        if self.path != "/api/chat":
            self.answer({"done": True})
            return
        canned = self.server.queue.pop(0) if self.server.queue else reply("cannot_answer")
        time.sleep(self.server.delay)
        if isinstance(canned, int):  # the engine fails with this status
            self.send_error(canned)
            return
        content = canned if isinstance(canned, str) else shaped(canned, json.loads(body))
        self.answer({"message": {"role": "assistant", "content": content}, "done": True, "done_reason": "stop",
                     "prompt_eval_count": 1, "eval_count": 1})


def stubbed(app, args, models):
    stub = StubEngine(models)
    app.start(engine_port=stub.server_port)
    app.engine(args, stub.server_port)
    app.call("PUT", "/ai/selected", {"modelId": models[0]["id"]})
    if not wait_for(lambda: stub.requests, 30):
        raise Stop("The app did not send its prewarm to the stub engine.")
    return stub


def prompt_flow(app, env, args, stub):
    """Every question and flow against the stub; returns the requests the app sent. The stub engine is selected."""
    recorded = []
    recorded.append({"key": "load", "path": stub.requests[0][0], "body": stub.requests[0][1]})

    def capture(key, base, body, *canned):
        stub.queue[:] = canned
        before = len(stub.requests)
        answer = app.call("POST", base + "/ask", body, timeout=60)
        sent = [r for r in stub.requests[before:] if r[0] == "/api/chat"]
        if not sent:
            raise Stop(f"{key}: the app sent nothing to the stub engine.")
        recorded.extend({"key": f"{key}#{n}", "path": path, "body": text} for n, (path, text) in enumerate(sent, 1))
        return answer

    def every_question(name, base, file):
        for q in questions(file):
            if "void" not in q:
                capture(f"{name}/{q['id']}", base, {"question": q["question"]})

    shop, _ = app.workspace("shop", SHOP, env, name="shop")
    every_question("shop", shop, SETS["shop"][2])
    big, _ = app.workspace("bigshop", BIG, env, name="bigshop-easy")
    every_question("bigshop-easy", big, SETS["bigshop-easy"][2])

    # flows beyond gate 8's minimum: the later turns, the repair text, engine defaults, SQL Server
    for q in questions(SETS["shop"][2]):
        if q["expect"] == "clarify":
            asked = capture(f"flow-clarify/{q['id']}", shop, {"question": q["question"]},
                            reply("clarify", question="Which date?", options=["Order date", "Ship date"]))
            capture(f"flow-reply/{q['id']}", shop, {"conversationId": asked["conversationId"], "replyTo": asked["messageId"],
                                                    "question": q["reply"]})
    capture("flow-repair-database-error", shop, {"question": SIMPLE}, reply("sql", sql="SELECT 1/0 AS x"))
    capture("flow-repair-guard", shop, {"question": SIMPLE}, reply("sql", sql="SELECT x FROM nowhere"))
    app.engine(args, stub.server_port, gpuLayers=None, threads=None)
    capture("flow-default-options", shop, {"question": SIMPLE})
    app.engine(args, stub.server_port)
    if MSSQL in running_containers():
        mssql, _ = app.workspace("shop", SHOP, env, kind="sqlserver", name="shop")
        every_question("shop-sqlserver", mssql, SETS["shop"][2])
    else:
        print(f"{MSSQL} is not up: no SQL Server prompts recorded.", flush=True)
    return recorded


def record_prompts(app, env, args, models):
    today = date.today().isoformat()
    stub = stubbed(app, args, models)
    recorded = prompt_flow(app, env, args, stub)
    stub.shutdown()
    app.stop()
    mode = {"mode": "no connection", "schema_files": app.schema_used} if app.no_connection else {}
    path = Path(args.out) if args.out else PARITY / f"{app.commit}{'-noconn' if mode else ''}.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps({"commit": app.commit, "recorded_on": today, "model": models[0]["tag"],
                                "data_sharing": sharing(), **mode, "requests": recorded},
                               indent=1) + "\n")
    print(f"{len(recorded)} requests recorded in {path}", flush=True)


def reference_flow(app, env):
    """Every reference query through the app's /run; returns what was refused or gave other rows."""
    same = comparer()
    refused = []
    todo = [(name, "postgres") for name in SETS]
    if MSSQL in running_containers():
        todo.append(("shop", "sqlserver"))
    spaces = {}
    for name, kind in todo:
        db, folder, file = SETS[name]
        if (db, kind) not in spaces:
            base, _ = app.workspace(db, folder, env, kind=kind)
            spaces[db, kind] = base, app.call("POST", base + "/ask", {"question": "anything"})["messageId"]
        base, message = spaces[db, kind]
        ran = total = 0
        for q in questions(file, kind):
            if "void" in q or not q["sql"]:
                continue
            total += 1
            answer = app.call("POST", base + "/run", {"messageId": message, "sql": q["sql"]})
            if answer["status"] == "answered":
                ran += 1
                if kind == "postgres" and not answer["truncated"] and not same(reference(db, q["sql"]), answer["rows"]):
                    refused.append(f"{name} {kind} {q['id']}: rows through the app differ from psql")
            else:
                refused.append(f"{name} {kind} {q['id']}: {answer['status']}: {answer['reason']}")
        print(f"{name} ({kind}): {ran} of {total} reference queries run through the app", flush=True)
    return refused


def check_references(app, env, args, models):
    stub = stubbed(app, args, models)
    refused = reference_flow(app, env)
    stub.shutdown()
    app.stop()
    print("\n".join(refused) or "None refused.")


# ---------- gate 1: the same HTTP calls against the reference and the app under test ----------

# Differences that were decided to be deliberate. A call counts as known only when its differences are exactly the
# listed ones; anything more, less or else on it fails the run as before.
KNOWN_DIFFERENCES = [
    {"method": "POST", "path": "/auth/login",
     "differences": ["code: reference '', app 'BAD_REQUEST'",
                     "field names (400): only reference [], only app ['error', 'error.code', 'error.message']"],
     "reason": "a body that is not JSON: the app answers 400 with the error body of docs/API.md, the reference an empty "
               "400 (accepted as deliberate)"},
    {"method": "GET", "path": "/ai/options",
     "differences": ["field names (200): only reference ['defaults.enginePort', 'options.enginePort'], only app ['canChange']"],
     "reason": "ADR 0004, N1: the engine port is the setting EnginePort, and canChange tells the screen who may change"},
    {"method": "PUT", "path": "/ai/options",
     "differences": ["field names (200): only reference ['enginePort'], only app []"],
     "reason": "ADR 0004, N1: the engine port is the setting EnginePort"},
    {"method": "GET", "path": "/workspaces/{id}/connection",
     "differences": ["field names (200): only reference [], only app ['schemaRead']"],
     "reason": "ADR 0004, H1 (c), and docs/API.md: queries need the stored schema read, and schemaRead tells the screen"},
]

# ---------- saved questions (PLAN.md 11.3, step 5) ----------

def mssql_reference(env, db, sql):
    """The one-column result of a query run straight in SQL Server, as the read-only account."""
    run = subprocess.run(["docker", "exec", "-e", "SQLCMDPASSWORD", MSSQL, "/opt/mssql-tools18/bin/sqlcmd", "-C", "-S",
                          "localhost", "-U", "dbsc_ro", "-d", db, "-b", "-h", "-1", "-W", "-Q", f"SET NOCOUNT ON; {sql}"],
                         env=dict(os.environ, SQLCMDPASSWORD=env["DEMO_RO_PASSWORD"]), capture_output=True, text=True)
    if run.returncode:
        raise Stop(f"sqlcmd on {db} failed: {(run.stdout + run.stderr).strip()[:500]}")
    return [[line.strip()] for line in run.stdout.splitlines() if line.strip()]


def saved_periods(today):
    """{name: (first day, last day, first day after)} of the periods the check asks for, counted from today."""
    def month(first):
        following = (first + timedelta(32)).replace(day=1)
        return first, following - timedelta(1), following

    this = today.replace(day=1)
    return {"last month": month((this - timedelta(1)).replace(day=1)), "this month": month(this),
            "March 2026": month(date(2026, 3, 1)),
            "last year": (date(today.year - 1, 1, 1), date(today.year - 1, 12, 31), date(today.year, 1, 1))}


def check_saved(app, env, args, models):
    stub = stubbed(app, args, models)
    same, today = comparer(), date.today()
    periods = saved_periods(today)
    asked = "How many orders were placed last month?"
    other_case = "  HOW MANY orders were placed, Last Month "
    saved_on = f"{today.day} {today:%b %Y}"  # every row is saved during this run
    ran = []  # (model, verdict) of every statement the app ran in the current workspace, oldest first
    print(f"Saved questions check. Today: {today}. Periods: "
          + ", ".join(f"{name} = {p[0]} to {p[1]}" for name, p in periods.items()), flush=True)

    def question(name):
        return f"How many orders were placed {'in ' if name == 'March 2026' else ''}{name}?"

    def count_sql(name):
        first, _, following = periods[name]
        return f"SELECT COUNT(*) AS n FROM ord_hdr WHERE o_dt >= '{first}' AND o_dt < '{following}'"

    def ask_stub(base, text, sql):
        """One question in a new chat; returns the answer, the requests the stub got for it, and the seconds."""
        stub.queue[:] = [reply("sql", sql=sql)]
        before, started = len(stub.requests), time.time()
        answer = app.call("POST", base + "/ask", {"question": text})
        seconds = time.time() - started
        stub.queue[:] = []
        return answer, len(stub.requests) - before, seconds

    def audited(label, base):
        """The audit list holds one ended line for every statement in `ran`, and nothing else."""
        rows = app.call("GET", base + "/audit?take=500")
        got = [(r["model"] or "", r["verdict"]) for r in reversed(rows)]
        expect(label, all(verdict != "running" for _, verdict in got) and got == ran,
               f"no line with verdict running and these {len(ran)} (model, verdict) lines: {ran}",
               f"GET {base}/audit?take=500", rows)
        done(label, f"audit: {len(got)} lines for {len(ran)} statements, none running; " + ", ".join(
            f"{got.count(line)} x {line[0] or '(save)'} {line[1]}" for line in dict.fromkeys(got)))

    def expect(label, ok, what, request, got):
        if not ok:
            raise Stop(f"{label}: NOT AS WRITTEN: {what}\n  request: {request}\n  answer: {json.dumps(got)}")

    def done(label, text):
        print(f"{label}: ok. {text}", flush=True)

    def saved_answer(label, base, kind, text, name):
        """A saved answer for this period: 0 stub calls, the dates in the shown SQL, the rows of the reference query."""
        answer, calls, seconds = ask_stub(base, text, count_sql(name))
        first, last, following = periods[name]
        request = f"POST {base}/ask {json.dumps({'question': text})}"
        expect(label, calls == 0 and answer["model"] == "saved" and answer["status"] == "answered",
               f"0 stub calls and model saved (stub calls: {calls})", request, answer)
        expect(label, f"'{first}'" in answer["sql"] and f"'{following}'" in answer["sql"],
               f"the shown SQL holds {first} and {following}", request, answer)
        expect(label, answer["assumptions"]
               == [f"Dates filled in: {first} to {last}. Nothing else in the query was updated. "
                   f"Check the SQL. Any other date value in it is as it was on {saved_on}."]
               and answer["details"] is None
               and answer["explanation"] == f"Saved answer from {saved_on}. The question then was: {asked}",
               "the explanation, assumptions and details of a saved answer", request, answer)
        sql = f"SELECT COUNT(*) FROM ord_hdr WHERE o_dt BETWEEN '{first}' AND '{last}'"
        rows = reference("shop", sql) if kind == "postgres" else mssql_reference(env, "shop", sql)
        expect(label, same(rows, answer["rows"]), f"rows of the reference query, {rows}", request, answer)
        ran.append(("saved", "allowed"))
        done(label, f"asked {json.dumps(text)}: model saved, stub calls 0, dates {first} to {last} in the SQL, "
             f"rows {json.dumps(answer['rows'])} equal the reference {json.dumps(rows)}, {seconds:.2f} s")

    def model_answer(label, base, text, sql, note=""):
        """The question goes to the (stub) model: exactly 1 call."""
        answer, calls, _ = ask_stub(base, text, sql)
        expect(label, calls == 1 and answer["model"] == models[0]["tag"] and answer["status"] == "answered",
               f"1 stub call and an answer of the model (stub calls: {calls})",
               f"POST {base}/ask {json.dumps({'question': text})}", answer)
        ran.append((models[0]["tag"], "allowed"))
        done(label, f"asked {json.dumps(text)}: stub calls 1, model {answer['model']}{note}")
        return answer

    def save(label, base, answer, replaced=False):
        body = {"messageId": answer["messageId"]}
        saved = app.call("POST", base + "/examples", body)
        expect(label, saved["question"] == asked and saved["period"] == "month" and saved["replaced"] is replaced,
               f"saved with period month and replaced {json.dumps(replaced)}",
               f"POST {base}/examples {json.dumps(body)}", saved)
        ran.append(("", "allowed"))
        done(label, f"saved: id {saved['id']}, period {saved['period']}, replaced {json.dumps(saved['replaced'])}")
        return saved["id"]

    def listed(label, base, broken):
        rows = app.call("GET", base + "/examples")
        expect(label, len(rows) == 1 and bool(rows[0]["problem"]) == broken,
               "one saved question, " + ("with a problem" if broken else "problem null"), f"GET {base}/examples", rows)
        return rows[0]["problem"]

    def exclude(base, value):
        knowledge = app.call("GET", base + "/knowledge")
        columns = [c for t in knowledge["doc"]["tables"] if t["name"].split(".")[-1] == "ord_hdr"
                   for c in t["columns"] if c["name"] == "o_dt"]
        if len(columns) != 1:
            raise Stop(f"o_dt of ord_hdr was found {len(columns)} times in the knowledge document.")
        columns[0]["excluded"] = value
        app.call("PUT", base + "/knowledge", {"version": knowledge["version"], "doc": knowledge["doc"]})

    spaces = []
    for kind, title in (("postgres", "PostgreSQL"), ("sqlserver", "SQL Server")):
        if kind == "sqlserver" and MSSQL not in running_containers():
            raise Stop(f"{MSSQL} is not up.")
        print(f"--- {title} ---", flush=True)
        base, _ = app.workspace("shop", SHOP, env, kind=kind)
        ran.clear()
        last = count_sql("last month")
        first = model_answer(f"{title} 1", base, asked, last)
        save(f"{title} 2", base, first)
        example = save(f"{title} 2b (the same question a second time)", base, first, replaced=True)
        listed(f"{title} 2b", base, False)
        done(f"{title} 2b", "the list holds one saved question")
        saved_answer(f"{title} 3", base, kind, other_case, "last month")
        saved_answer(f"{title} 4a", base, kind, question("March 2026"), "March 2026")
        saved_answer(f"{title} 4b", base, kind, question("this month"), "this month")
        model_answer(f"{title} 5", base, question("last year"), count_sql("last year"), " (another unit)")
        exclude(base, True)
        ran.append(("saved", "blocked"))  # the guard refuses the saved query before the model is asked
        broken = model_answer(f"{title} 6a", base, asked, "SELECT COUNT(*) AS n FROM ord_hdr", ", o_dt excluded")
        expect(f"{title} 6a", "A saved query for this question no longer works." in broken["assumptions"],
               "the assumption 'no longer works'", "the question of step 1 with o_dt excluded", broken)
        done(f"{title} 6b", f"assumptions {json.dumps(broken['assumptions'])}; GET /examples problem: "
             f"{json.dumps(listed(f'{title} 6b', base, True))}")
        exclude(base, False)
        listed(f"{title} 7", base, False)
        saved_answer(f"{title} 7", base, kind, asked, "last month")
        app.call("DELETE", f"{base}/examples/{example}")
        again = model_answer(f"{title} 8", base, asked, last, " after DELETE of the saved question")
        save(f"{title} 9 (saved again for the engine-off step)", base, again)
        spaces.append((title, kind, base, list(ran)))

    stub.shutdown()
    stub.server_close()  # the port is closed: nothing answers as the engine
    print("--- engine off (the stub is stopped and its port closed) ---", flush=True)
    for title, kind, base, lines in spaces:
        ran[:] = lines
        label = f"{title} 10"
        try:
            got = app.call("POST", base + "/ask", {"question": "How many customers are there?"})
        except RuntimeError as error:
            done(label + " control", f"a question that is not saved fails: {error}")
        else:
            expect(label + " control", False, "no answer without the engine", "an unsaved question", got)
        saved_answer(label, base, kind, asked, "last month")
        audited(f"{title} 11", base)
    app.stop()
    if date.today() != today:
        raise Stop("The date changed during the run: run it again.")
    print("Saved questions check: every step as written on PostgreSQL and SQL Server.", flush=True)


def closed_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def probes(app, env, args, models, stub):
    """Each route and error code of docs/API.md that can be reached from outside. Errors are answers here, not failures."""
    def call(method, path, body=None, **more):
        try:
            return app.call(method, path, body, **more)
        except RuntimeError:
            return None

    def upload(base, name, content, field="file"):
        try:
            return app.upload(base, name, content, field)
        except RuntimeError:
            return None

    def step(name):
        app.step = name

    def engine(port, **more):
        try:
            app.engine(args, port, **more)
        except RuntimeError:
            pass

    def ask_with(base, question, *canned, **more):
        stub.queue[:] = canned
        answer = call("POST", base + "/ask", {"question": question, **more})
        stub.queue[:] = []
        return answer

    user, password = app.user, app.user["password"]
    step("auth")
    call("GET", "/auth/me")
    call("POST", "/auth/register", user)
    call("POST", "/auth/register", {"email": "not-an-address", "password": password})
    call("POST", "/auth/register", {"email": "short@example.com", "password": "x"})
    call("POST", "/auth/register", {})
    call("POST", "/auth/login", {"email": user["email"], "password": password + "x"})
    call("POST", "/auth/login", b"{not json")
    call("POST", "/auth/login", user, headers={"Content-Type": "application/json"})  # no CSRF header
    call("GET", "/workspaces", anonymous=True)
    call("GET", "/auth/me", anonymous=True)
    call("GET", "/health/ready", anonymous=True)
    call("GET", "/no-such-route")
    call("POST", "/auth/logout")
    call("GET", "/auth/me")
    call("POST", "/auth/login", user)

    step("ai options")
    call("GET", "/ai/options")
    engine(stub.server_port)
    call("PUT", "/ai/options", options(app, args, contextTokens=1))
    call("PUT", "/ai/options", options(app, args, keepAlive="soon"))

    step("workspaces")
    call("GET", "/workspaces")
    call("POST", "/workspaces", {"name": "  "})
    call("POST", "/workspaces", {"name": "x" * 101})
    empty = f"/workspaces/{call('POST', '/workspaces', {'name': 'empty'})['id']}"
    call("GET", empty)
    call("GET", "/workspaces")
    call("GET", "/workspaces/999999")
    call("DELETE", "/workspaces/999999")

    step("before connecting")
    call("GET", empty + "/connection")
    call("POST", empty + "/introspect")
    upload(empty, "a.csv", b"table,column,description\n")
    call("GET", empty + "/knowledge")
    call("GET", empty + "/sources")
    call("GET", empty + "/conversations")
    call("GET", empty + "/conversations/999999")
    call("GET", empty + "/audit")
    call("GET", empty + "/progress")
    call("POST", empty + "/ask", {"question": SIMPLE})
    call("POST", empty + "/run", {"messageId": 999999, "sql": "SELECT 1"})

    step("connection input")
    good = {"kind": "postgres", "host": "127.0.0.1", "port": 55432, "database": "shop", "username": "dbsc_ro",
            "password": env["DEMO_RO_PASSWORD"], "useTls": False, "trustCert": False}
    call("PUT", empty + "/connection", {**good, "kind": "mysql"})
    call("PUT", empty + "/connection", {**good, "password": ""})
    call("PUT", empty + "/connection", {**good, "port": 70000})
    call("PUT", empty + "/connection", {**good, "port": closed_port()})
    call("PUT", empty + "/connection", {**good, "password": "wrong-" + uuid.uuid4().hex})
    if env.get("DEMO_PG_PASSWORD"):  # the admin account: checked, refused, nothing saved
        call("PUT", empty + "/connection", {**good, "username": "postgres", "password": env["DEMO_PG_PASSWORD"]})

    step("shop workspace")
    shop, _ = app.workspace("shop", SHOP, env)
    call("GET", shop)
    call("GET", shop + "/connection")
    call("GET", shop + "/sources")
    call("GET", "/workspaces")

    step("uploads and edits")
    upload(shop, "a.csv", b"")
    upload(shop, "a.exe", b"nothing")
    upload(shop, "a.json", b"{")
    upload(shop, "a.csv", b"x", field="other")
    upload(shop, "big.sql", b"-" * (10 * 1024 * 1024 + 100))
    call("POST", shop + "/sources", {"name": "not multipart"})
    knowledge = call("GET", shop + "/knowledge")
    call("PUT", shop + "/knowledge", {"version": knowledge["version"] - 1, "doc": knowledge["doc"]})
    call("PUT", shop + "/knowledge", {"version": knowledge["version"]})
    call("PUT", shop + "/settings", {"maxRows": 0, "timeoutSeconds": 30, "shareDataValues": False})
    call("PUT", shop + "/settings", {"maxRows": 500, "timeoutSeconds": 301, "shareDataValues": False})

    step("no model")
    stub.models = []
    call("GET", "/ai")
    ask_with(shop, SIMPLE)
    call("PUT", "/ai/selected", {"modelId": models[0]["id"]})
    call("POST", "/ai/load")
    call("POST", "/ai/models/no-such-model/download")
    call("DELETE", "/ai/models/no-such-model/download")
    call("POST", f"/ai/models/{models[0]['id']}/download")  # pulled from the stub engine only
    time.sleep(1)
    call("DELETE", f"/ai/models/{models[0]['id']}/download")
    stub.models = models

    step("engine not running")
    engine(closed_port())
    call("GET", "/ai")
    call("PUT", "/ai/selected", {"modelId": models[0]["id"]})
    ask_with(shop, SIMPLE)
    call("POST", f"/ai/models/{models[0]['id']}/download")
    engine(stub.server_port)

    step("model selected")
    call("PUT", "/ai/selected", {"modelId": "no-such-model"})
    call("PUT", "/ai/selected", {"modelId": models[0]["id"]})
    call("GET", "/ai")
    call("POST", "/ai/load")

    step("questions")
    count = reply("sql", sql="SELECT COUNT(*) AS n FROM prd_mst")
    answered = ask_with(shop, SIMPLE, count)
    ask_with(shop, "", count)
    ask_with(shop, "x" * 5000, count)
    asked = ask_with(shop, "When?", reply("clarify", question="Which date?", options=["Order date", "Ship date"]))
    ask_with(shop, "Order date", count, conversationId=asked["conversationId"], replyTo=asked["messageId"])
    ask_with(shop, "And then?", count, conversationId=999999)
    ask_with(shop, "Nothing", reply("cannot_answer"))
    ask_with(shop, "Delete it", reply("sql", sql="DELETE FROM prd_mst"))
    ask_with(shop, "Divide", reply("sql", sql="SELECT 1/0 AS x"), reply("sql", sql="SELECT 1/0 AS x"))
    ask_with(shop, "Garbage", "not json", "not json")
    ask_with(shop, "Engine error", 500, 500)

    step("run edited SQL")
    message = answered["messageId"]
    for sql in ("SELECT p_cat, COUNT(*) FROM prd_mst GROUP BY p_cat", "DROP TABLE prd_mst", "SELECT 1/0 AS x", ""):
        call("POST", shop + "/run", {"messageId": message, "sql": sql})
    call("POST", shop + "/run", {"messageId": 999999, "sql": "SELECT 1"})

    step("busy and cancel")
    stub.delay = 5
    first = app.send(shop + "/ask", {"question": SIMPLE})
    app.quiet = True
    wait_for(lambda: app.call("GET", shop + "/progress")["running"], 10)
    app.quiet = False
    call("GET", shop + "/progress")
    call("POST", shop + "/ask", {"question": SIMPLE})
    first.sock.shutdown(socket.SHUT_RDWR)
    first.close()
    time.sleep(1)
    call("GET", shop + "/progress")
    stub.delay = 0

    step("history")
    listed = call("GET", shop + "/conversations")
    call("GET", f"{shop}/conversations/{answered['conversationId']}")
    call("GET", f"{shop}/conversations/{asked['conversationId']}")
    call("GET", shop + "/audit")
    call("GET", shop + "/audit?take=1")
    call("GET", shop + "/audit?take=0")
    call("GET", shop + "/audit?take=501")

    step("another user")
    other = {"email": f"model-test-{uuid.uuid4().hex[:8]}@example.com", "password": secrets.token_urlsafe(16)}
    call("POST", "/auth/register", other)
    call("POST", "/auth/login", other)
    call("GET", "/workspaces")
    for path in ("", "/connection", "/knowledge", "/conversations", f"/conversations/{listed[0]['id']}", "/audit", "/progress"):
        call("GET", shop + path)
    call("POST", shop + "/ask", {"question": SIMPLE})
    call("DELETE", shop)
    call("POST", "/auth/login", user)

    step("delete")
    call("DELETE", empty)
    call("GET", empty)


def traced(commit, env, args, models):
    """Runs every call the harness makes, with a stub engine, against one commit."""
    app = App(args.port, commit)
    app.trace = []
    app.settings["AllowRegistration"] = "true"  # "another user" registers a second account (ADR 0004, M2)
    stub = StubEngine(models)
    app.start(engine_port=stub.server_port)
    probes(app, env, args, models, stub)
    app.step = "prompt flow"
    app.engine(args, stub.server_port)
    app.call("PUT", "/ai/selected", {"modelId": models[0]["id"]})
    prompt_flow(app, env, args, stub)
    app.step = "reference flow"
    refused = reference_flow(app, env)
    stub.shutdown()
    app.stop()
    print(f"{app.commit}: {len(app.trace)} calls recorded; reference queries refused or other rows: {len(refused)}", flush=True)
    return app, refused


def http_parity(env, args, models):
    """Exit 0 when every call has the same status, error code, outcome word and field names, or differs only in a way
    listed in KNOWN_DIFFERENCES; else 1."""
    (old, old_refused), (new, new_refused) = traced(args.reference, env, args, models), traced(args.commit, env, args, models)
    keys = [[(c["step"], c["method"], c["path"]) for c in app.trace] for app in (old, new)]
    contract, known, other, matched, clean = {}, [], {}, 0, 0

    def note(where, call, text):
        where.setdefault((call["method"], call["path"], text), []).append(call["step"])

    for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, *keys, autojunk=False).get_opcodes():
        if tag != "equal":
            for call in old.trace[i1:i2]:
                note(contract, call, "call made against the reference only")
            for call in new.trace[j1:j2]:
                note(contract, call, "call made against the app under test only")
            continue
        for a, b in zip(old.trace[i1:i2], new.trace[j1:j2]):
            matched += 1
            differences = []
            for name in ("status", "code", "outcome", "body"):
                if a[name] != b[name]:
                    differences.append(f"{name}: reference {a[name]!r}, app {b[name]!r}")
            only_a, only_b = sorted(set(a["fields"]) - set(b["fields"])), sorted(set(b["fields"]) - set(a["fields"]))
            if only_a or only_b:
                differences.append(f"field names ({a['status']}): only reference {only_a}, only app {only_b}")
            clean += not differences
            accepted = next((k for k in KNOWN_DIFFERENCES
                             if (k["method"], k["path"], k["differences"]) == (a["method"], a["path"], differences)), None)
            if accepted:
                known.append((a, accepted))
            else:
                for text in differences:
                    note(contract, a, text)
            for field in sorted(set(a["fields"]) & set(b["fields"])):
                if a["fields"][field] != b["fields"][field]:
                    note(other, a, f"type of {field}: reference {a['fields'][field]}, app {b['fields'][field]}")
            for name in ("message", "reason"):
                if a[name] != b[name]:
                    note(other, a, f"{name}: reference {a[name]!r}, app {b[name]!r}")
    routes = {(c["method"], c["path"].split("?")[0]) for c in old.trace}
    codes = sorted({c["code"] for c in old.trace if c["code"]})
    print(f"\nHTTP parity {old.commit} (reference) / {new.commit}: {len(old.trace)} and {len(new.trace)} calls, {matched} paired, "
          f"{clean} with the same status, error code, outcome and field names; {len(routes)} method+path, error codes {', '.join(codes)}.")
    print(f"\nKnown deliberate differences: {len(known)}")
    for call, accepted in known:
        print(f"- known: {call['method']} {call['path']} [{call['step']}]: {'; '.join(accepted['differences'])}. "
              f"Reason: {accepted['reason']}.")
    for title, found in (("CONTRACT differences", contract), ("Other differences (types, message texts)", other)):
        print(f"\n{title}: {len(found)}")
        for (method, path, text), steps in found.items():
            print(f"- {method} {path} [{steps[0]}{f' and {len(steps) - 1} more' if len(steps) > 1 else ''}]: {text}")
    if old_refused != new_refused:
        print(f"\nReference queries: reference {old_refused}; app {new_refused}")
    if args.out:
        Path(args.out).write_text(json.dumps({old.commit: old.trace, new.commit: new.trace}, indent=1) + "\n")
    if short_reply_app(old.commit) != short_reply_app(new.commit):
        print(f"\n{NOT_A_GATE}")
        return 0
    return 1 if contract or old_refused != new_refused else 0


# ---------- gate 2: a data folder of the reference, opened by the app under test ----------

def stored(app, bases):
    """Everything the screens read back from the store."""
    seen = {path: app.call("GET", path) for path in ["/auth/me", "/workspaces", "/ai/options"]}
    for part in ("options", "defaults"):  # ADR 0004, N1: the port left the options; canChange is new
        seen["/ai/options"][part].pop("enginePort", None)
    seen["/ai/options"].pop("canChange", None)
    seen["/ai selected"] = app.call("GET", "/ai")["selected"]
    for base in bases:
        for part in ("", "/connection", "/sources", "/knowledge", "/conversations", "/audit"):
            seen[base + part] = app.call("GET", base + part)
        seen[base + "/connection"].pop("schemaRead", None)  # ADR 0004, H1 (c): new; checked on its own
        for conversation in seen[base + "/conversations"]:
            path = f"{base}/conversations/{conversation['id']}"
            seen[path] = app.call("GET", path)
    return seen


def store_compat(env, args, models):
    """Exit 0 when every check passes."""
    if MSSQL not in running_containers():
        raise Stop(f"{MSSQL} is not up.")
    folder = Path(tempfile.mkdtemp(prefix="dbsc-model-test-store-", dir=os.environ.get("TMPDIR")))
    atexit.register(shutil.rmtree, folder, True)
    checks = []

    def check(what, ok, detail=""):
        checks.append(ok)
        print(f"{'pass' if ok else 'FAIL'}  {what}{': ' + detail if detail else ''}", flush=True)

    stub = StubEngine(models)
    old = App(args.port, args.reference, data=folder / "data")
    old.start(engine_port=stub.server_port)
    old.engine(args, stub.server_port)
    old.call("PUT", "/ai/selected", {"modelId": models[0]["id"]})
    bases, messages = [], {}
    for kind in ("postgres", "sqlserver"):
        base, info = old.workspace("shop", SHOP, env, kind=kind)
        stub.queue[:] = [reply("sql", sql="SELECT COUNT(*) AS n FROM prd_mst")]
        answer = old.call("POST", base + "/ask", {"question": SIMPLE})
        check(f"reference: {kind} workspace, 3 files uploaded, question asked", answer["status"] == "answered",
              f"{info['tables']} tables, {info['joins']} joins, {answer['status']}")
        bases.append(base)
        messages[base] = answer["messageId"]
    before = stored(old, bases)
    old.stop()

    new = App(args.port, args.commit, data=folder / "data", key=old.key)
    new.jar = old.jar  # the browser still holds the reference's cookie
    new.opener = direct_opener(urllib.request.HTTPCookieProcessor(new.jar))
    new.start(user=old.user, sign_in=False, engine_port=stub.server_port)

    def attempt(what, work):
        try:
            ok, detail = work()
        except (RuntimeError, OSError, KeyError, ValueError, TypeError) as error:
            ok, detail = False, f"{type(error).__name__}: {error}"[:300]
        check(what, ok, detail)

    def old_cookie():
        try:
            new.call("GET", "/auth/me")
        except RuntimeError as error:
            return str(error).startswith("401"), str(error)[:3]
        return False, "accepted"

    def sign_in():
        return new.call("POST", "/auth/login", new.user)["email"] == old.user["email"], ""

    attempt("app: the reference's sign-in cookie is not accepted (deliberate)", old_cookie)
    attempt("app: fresh sign-in with the same user and password", sign_in)
    try:
        after = stored(new, bases)
    except RuntimeError as error:
        after = {}
        check("app: the stored data can be read", False, str(error)[:300])
    for path, value in before.items():
        a, b = (json.dumps(v, sort_keys=True) for v in (value, after.get(path)))
        at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
        check(f"app: GET {path} equals the reference", a == b,
              f"{len(a)} characters" if a == b else f"reference ...{a[max(0, at - 40):at + 60]!r} app ...{b[max(0, at - 40):at + 60]!r}")
    for base in bases:
        def before_read(base=base):
            read = new.call("GET", base + "/connection")["schemaRead"]
            try:
                new.call("POST", base + "/run", {"messageId": messages[base], "sql": "SELECT COUNT(*) AS n FROM prd_mst"})
            except RuntimeError as error:
                return not read and str(error).startswith("422") and "NO_SCHEMA" in str(error), f"schemaRead {read}; {error}"
            return False, f"schemaRead {read}; the query was not refused"

        def connection_test(base=base):
            found = new.call("POST", base + "/introspect", timeout=180)
            read = new.call("GET", base + "/connection")["schemaRead"]
            return read and found["added"] == 0 and found["removed"] == 0, \
                f"account check and schema read with the stored password: {found}, schemaRead {read}"

        def rerun(base=base):
            answer = new.call("POST", base + "/run", {"messageId": messages[base], "sql": "SELECT COUNT(*) AS n FROM prd_mst"})
            return answer["status"] == "answered", f"{answer['status']} {answer['rows']} {answer['reason']}"

        def follow_up(base=base):
            stub.queue[:] = [reply("sql", sql="SELECT COUNT(*) AS n FROM prd_mst")]
            conversation = new.call("GET", base + "/conversations")[0]["id"]
            answer = new.call("POST", base + "/ask", {"question": SIMPLE, "conversationId": conversation})
            return answer["status"] == "answered", answer["status"]

        attempt(f"app: {base} before the schema read, a query is refused with NO_SCHEMA (deliberate)", before_read)
        attempt(f"app: {base} schema read", connection_test)
        attempt(f"app: {base} run on the stored message", rerun)
        attempt(f"app: {base} follow-up in the stored conversation", follow_up)
    stub.shutdown()
    new.stop()
    shutil.rmtree(folder, ignore_errors=True)
    print(f"\nStore {old.commit} opened by {new.commit}: {sum(checks)} of {len(checks)} checks passed. "
          f"Shared data folder removed: {not folder.exists()}")
    return 0 if all(checks) else 1


def compare_prompts(a, b):
    """0 identical; 3 same JSON (values and key order), other bytes; 1 different or missing."""
    def load(name):
        path = Path(name) if Path(name).is_file() else PARITY / f"{name}.json"
        if not path.is_file():
            raise Stop(f"No recording {name}.")
        data = json.loads(path.read_text())
        # the one thing that changes from day to day
        today = f"Today is {data['recorded_on']}."
        return {r["key"]: (r["path"], r["body"].replace(today, "Today is <date>.")) for r in data["requests"]}

    def decoded(text):
        return json.loads(text, object_pairs_hook=list)

    def difference(x, y):
        at = next((i for i, (p, q) in enumerate(zip(x, y)) if p != q), min(len(x), len(y)))
        return f"first difference at character {at}:\n    a: {x[max(0, at - 30):at + 50]!r}\n    b: {y[max(0, at - 30):at + 50]!r}"

    def short(recording):
        forms = [json.loads(body).get("format") for path, body in recording.values() if path == "/api/chat"]
        return not any("status" in (form or {}).get("properties", {}) for form in forms)

    one, two = load(a), load(b)
    same = escaping = different = 0
    for key in list(one) + [k for k in two if k not in one]:
        if key not in one or key not in two:
            different += 1
            print(f"{key}: only in {'a' if key in one else 'b'}")
        elif one[key] == two[key]:
            same += 1
        elif one[key][0] == two[key][0] and decoded(one[key][1]) == decoded(two[key][1]):
            escaping += 1
            print(f"{key}: same JSON, other bytes; {difference(one[key][1], two[key][1])}")
        else:
            different += 1
            x, y = (json.dumps(json.loads(r[1]), ensure_ascii=False) for r in (one[key], two[key]))
            print(f"{key}: DIFFERENT ({one[key][0]} / {two[key][0]}); {difference(x, y)}")
    print(f"{same} identical, {escaping} same JSON in other bytes, {different} different or missing.")
    if short(one) != short(two):
        print(NOT_A_GATE)
        return 0
    return 1 if different else 3 if escaping else 0


# ---------- command line ----------

def arguments():
    p = argparse.ArgumentParser(prog="model-test.command", description="Test local Ollama models, or with --cloud one cloud model, on the sample databases.")
    p.add_argument("models", nargs="*", help="built-in model ids or Ollama names; none shows a menu (question runs) or means all")
    p.add_argument("--list", action="store_true", help="show the app's built-in models and whether each is installed")
    p.add_argument("--set", default="all", help="shop, bigshop-easy, bigshop-hard or all; shop-sqlserver, shop-starters, shop-sqlserver-starters "
                   "(not in all); several with commas")
    p.add_argument("--limit", type=int, default=0, help="first N questions of each set, for a quick check")
    p.add_argument("--check-engine", action="store_true", help="engine check per model, no scoring")
    p.add_argument("--record-prompts", action="store_true", help="record the requests the app sends, against a stub engine")
    p.add_argument("--out", help="with --record-prompts: write here instead of samples/prompt-parity/<commit>.json")
    p.add_argument("--compare-prompts", nargs=2, metavar=("A", "B"), help="compare two recordings (commit name or file)")
    p.add_argument("--check-references", action="store_true", help="run every reference query through the app's guard")
    p.add_argument("--check-saved", action="store_true", help="saved questions: every answer without a model call, stub engine")
    p.add_argument("--no-sharing", action="store_true", help="turn off Share data values with the AI (default on)")
    p.add_argument("--no-views", action="store_true", help="save none of the views of samples/*/views.json (default: all)")
    p.add_argument("--no-connection", action="store_true", help="question runs and --record-prompts: workspaces with a "
                   "schema file and no connection; this test runs the SQL itself, read-only (no views)")
    p.add_argument("--schema-file", action="append", metavar="SET=PATH", help="with --no-connection: the schema file of a "
                   "set (or shop-sqlserver); default samples/schema-only/, else the seed script. May be given again")
    p.add_argument("--score-sql", nargs=2, metavar=("SET:QUESTION", "FILE"),
                   help="run the SQL in FILE as --no-connection does and score it against that question; no app, no model")
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--gpu-layers", type=int, default=0, help="0 keeps the model on the processor")
    p.add_argument("--think", action="store_true", help="turn thinking on (default off)")
    p.add_argument("--num-ctx", type=int, default=8192)
    p.add_argument("--max-output", type=int, default=2048)
    p.add_argument("--max-repairs", type=int, choices=range(4), help="repair attempts, 0 to 3 (default: the app's own)")
    p.add_argument("--time-limit", type=int, default=180, help="seconds per question")
    p.add_argument("--stop-after-zero", type=int, default=12, help="stop the hard set after N questions with none right; 0 never")
    p.add_argument("--http-parity", action="store_true", help="the same calls against --reference and --commit (gate 1)")
    p.add_argument("--store-compat", action="store_true", help="a data folder made by --reference opens in --commit (gate 2)")
    p.add_argument("--reference", default=REFERENCE, help=f"what the two parity modes compare with (default {REFERENCE})")
    p.add_argument("--port", type=int, default=5092)
    p.add_argument("--commit", default=DEFAULT_COMMIT,
                   help=f"app version to build and test (default {DEFAULT_COMMIT}; the .NET prototype is {REFERENCE})")
    p.add_argument("--cloud", metavar="PROVIDER:MODEL", help="ask a cloud model of the app's list instead (openrouter or "
                   "ollama-cloud). Sends the sample data to the provider and costs money; needs --env-file and --key-env")
    p.add_argument("--env-file", metavar="PATH", help="with --cloud: the file that holds the provider's key")
    p.add_argument("--key-env", metavar="NAME", help="with --cloud: the name of the key's variable in that file")
    p.add_argument("--cloud-values", action="store_true", help="with --cloud: also send sample values (run 3 of ADR 0002)")
    p.add_argument("--offer-views", action="store_true", help="with --cloud: send confirmed views to the model (run 2)")
    p.add_argument("--reseed", action="store_true", help="drop and load bigshop again")
    p.add_argument("--seed-only", action="store_true", help="check (and load) the sample databases, then stop")
    return p.parse_args()


def pick(names, models):
    by_name = {key: m for m in models for key in (m["id"], m["tag"])}
    unknown = [n for n in names if n not in by_name]
    if unknown:
        raise Stop(f"Not built into the app: {', '.join(unknown)}. Choose from {', '.join(m['id'] for m in models)}.")
    return [by_name[n] for n in names]


def menu(models):
    if not sys.stdin.isatty():
        raise Stop("Name the models to test, for example: ./model-test.command " + models[0]["id"])
    for i, m in enumerate(models, 1):
        print(f"  {i}. {m['name']}  ({m['tag']})")
    picked = [models[int(n) - 1] for n in input("Model numbers (for example 1 2): ").split() if n.isdigit() and 0 < int(n) <= len(models)]
    if not picked:
        raise Stop("No model chosen.")
    print("Sets: 1 shop, 2 bigshop-easy, 3 bigshop-hard, 4 all")
    choice = {"1": "shop", "2": "bigshop-easy", "3": "bigshop-hard"}.get(input("Set number [4]: ").strip(), "all")
    return picked, choice


def main():
    args = arguments()
    cloud = cloud_request(args)
    App.cloud = cloud
    App.share_values = not args.no_sharing
    other_modes = args.check_engine or args.record_prompts or args.http_parity or args.store_compat or args.check_saved
    if args.schema_file and not args.no_connection:
        raise Stop("--schema-file only goes with --no-connection.")
    if args.no_connection and (args.check_engine or args.check_references or args.check_saved or args.http_parity
                               or args.store_compat or args.compare_prompts or args.list or args.seed_only):
        raise Stop("--no-connection is for question runs and --record-prompts only.")
    App.no_connection = args.no_connection
    App.schema_files = schema_files(args.schema_file, [*SETS, "shop-sqlserver"])
    App.views = not args.no_views and not other_modes and not args.no_connection
    if args.compare_prompts:
        sys.exit(compare_prompts(*args.compare_prompts))
    if args.seed_only:
        check_databases(args.reseed)
        print("Sample databases are ready.")
        return
    if args.score_sql:
        env = load_env()
        if not args.score_sql[0].startswith(MSSQL_SET + ":"):
            check_databases()
        score_file(env, *args.score_sql)
        return
    print(f"Share data values with the AI: {sharing()}.", flush=True)
    models = catalog(args.commit)
    if args.list:
        installed = installed_models()
        print(f"Models built into the app at {args.commit}:")
        for m in models:
            have = installed.get(m["tag"])
            state = "not installed" if not have else "installed" if have["digest"] == m["digest"] else "installed, not the tested version"
            print(f"{m['id']}\t{m['name']}\t{m['tag']}\t{state}")
        return
    chosen, sets = pick(args.models, models), args.set
    if cloud:
        if kind_of(args.commit) != "cargo":
            raise Stop("--cloud needs the Rust app.")
        entry = cloud_entry(args.commit, cloud)
        name = f"{cloud['provider']}:{cloud['model']}"
        chosen = [{"id": name, "tag": name, "name": entry["name"]}]
    stub_only = (args.record_prompts or args.check_references or args.check_saved or args.http_parity
                 or args.store_compat)
    if args.check_engine or stub_only:
        chosen = chosen or models
    elif not chosen:
        chosen, sets = menu(models)
    if not stub_only and not cloud:
        installed = installed_models()
        missing = [m["tag"] for m in chosen if m["tag"] not in installed]
        if missing:
            raise Stop(f"Not installed in Ollama: {', '.join(missing)}.")
    sets = list(SETS) if sets == "all" else sets.split(",")
    if [s for s in sets if s not in [*SETS, MSSQL_SET, *STARTER_SETS]]:
        raise Stop(f"Unknown set. Choose from {', '.join([*SETS, MSSQL_SET])} or all.")
    env = load_env()
    if any(set_of(s)[3] == "sqlserver" for s in sets) and MSSQL not in running_containers():
        raise Stop(f"{MSSQL} is not up.")
    if sets != [MSSQL_SET]:
        check_databases(args.reseed)
    for number in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(number, lambda *_: sys.exit(1))
    if args.http_parity:
        sys.exit(http_parity(env, args, chosen))
    if args.store_compat:
        sys.exit(store_compat(env, args, chosen))
    app = App(args.port, args.commit)
    print(f"App under test: {args.commit} = {app.commit} ({app.kind}).", flush=True)
    if args.check_engine:
        run_engine_check(app, env, args, chosen)
    elif args.record_prompts:
        record_prompts(app, env, args, chosen)
    elif args.check_references:
        check_references(app, env, args, chosen)
    elif args.check_saved:
        check_saved(app, env, args, chosen)
    else:
        run_questions(app, env, args, chosen, sets)


if __name__ == "__main__":
    try:
        main()
    except Stop as problem:
        print(f"PROBLEM: {problem}", file=sys.stderr)
        sys.exit(2)
    except KeyboardInterrupt:
        sys.exit(130)
