#!/usr/bin/env python3
"""Makes the hosted demo ready through the app's API (ADR 0005, PLAN.md 13 T3). Standard library only.

Signs in as the owner, adds the invited visitors (the app makes their passwords; they go to a 0600 file, never to the
screen), and gives every account the workspace "Shop demo": connection to the sample PostgreSQL, description and
dictionary of ../shop, schema read, and the questions of ../shop/questions.md saved with their checked SQL (no model is
needed). The owner is prepared first: a visitor may only save a connection that the owner's saved connection uses. A
saved question whose SQL differs from ../shop/questions.md is saved again. A second run changes nothing. Passwords are read from environment variables named by the options. See README.md beside this file."""
import argparse, http.cookiejar, json, os, re, stat, sys, time, urllib.error, urllib.parse, urllib.request, uuid
from datetime import date, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SHOP = ROOT / "samples/shop"
WORKSPACE = "Shop demo"
FILES = ("dictionary.csv", "description.md")
MONTHS = ("january february march april may june july august september october november december").split()
SECRETS = []  # never printed, also not inside an error text of the server


class Stop(Exception):
    """A problem to say in plain words, without a traceback."""


class ApiError(Stop):
    def __init__(self, status, text, what):
        super().__init__(f"{what}: {status} {text[:400]}")
        self.status = status


def say(text):
    for secret in SECRETS:
        text = text.replace(secret, "<secret>")
    print(text, flush=True)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """A redirect is an error: the sign-in headers go to the given address only."""

    def redirect_request(self, *args):
        return None


class Client:
    """One signed-in account. The opener ignores http_proxy and the like."""

    def __init__(self, base):
        self.base, self.key = base, None
        self.opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect(),
                                                  urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))

    def call(self, method, path, body=None, content_type="application/json", timeout=180):
        data = body if isinstance(body, bytes) else json.dumps(body).encode() if body is not None else None
        headers = {"Content-Type": content_type, "X-Requested-With": "dbsc"}
        if self.key:
            headers["X-Dbsc-Key"] = self.key
        for attempt in range(6):
            request = urllib.request.Request(self.base + path, data, headers, method=method)
            try:
                with self.opener.open(request, timeout=timeout) as response:
                    text = response.read()
                return json.loads(text) if text else None
            except urllib.error.HTTPError as error:
                text = error.read().decode(errors="replace")
                # A rate limit in front of the app is worth a wait; the app's own lock (TOO_MANY) is not.
                if error.code == 429 and "TOO_MANY" not in text and attempt < 5:
                    time.sleep(10)
                    continue
                raise ApiError(error.code, text, f"{method} {path}")
            except (OSError, ValueError) as error:
                raise Stop(f"{method} {path}: {error}")

    def sign_in(self, email, password):
        self.key = self.call("POST", "/auth/login", {"email": email, "password": password})["key"]

    def upload(self, base, name, content):
        boundary = uuid.uuid4().hex
        body = (f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\n\r\n'.encode()
                + content + f"\r\n--{boundary}--\r\n".encode())
        self.call("POST", base + "/sources", body, f"multipart/form-data; boundary={boundary}")


def questions():
    """(question, SQL) of every golden question of the shop sample that answers with rows."""
    found = []
    for block in re.split(r"^## ", (SHOP / "questions.md").read_text(), flags=re.M)[1:]:
        item = dict(re.findall(r"^(question|expect): (.+)$", block, flags=re.M))
        sql = {k.strip(): v.strip() for k, v in re.findall(r"^```sql([^\n]*)\n(.+?)\n```", block, flags=re.M | re.S)}
        if item.get("expect") == "rows":
            found.append((item["question"].strip(), sql.get("postgres") or sql[""]))
    return found


def as_written(row):
    """The SQL of a saved question with the dates of its period put back (docs/API.md "Saving")."""
    sql = row["sql"]
    found = row["period"] and re.search(rf"\bin (?:({'|'.join(MONTHS)}) )?(\d{{4}})\b", row["question"], flags=re.I)
    if not found:
        return sql
    month, year = found[1], int(found[2])
    first = date(year, MONTHS.index(month.lower()) + 1 if month else 1, 1)
    following = (first + timedelta(32)).replace(day=1) if month else date(year + 1, 1, 1)
    for mark, day in (("{from}", first), ("{to}", following - timedelta(1)), ("{next}", following)):
        sql = sql.replace(mark, day.isoformat())
    return sql


# ---------- visitor passwords ----------

def read_passwords(path):
    if not path.exists():
        return {}
    if stat.S_IMODE(path.stat().st_mode) & 0o077:
        raise Stop(f"{path} can be read by others. Run: chmod 600 {path}")
    found = dict(line.split("\t", 1) for line in path.read_text().splitlines() if "\t" in line)
    SECRETS.extend(found.values())
    return found


def open_passwords(path):
    """Opened before an account is made, so that a password the app gives out once is not lost."""
    try:
        return os.fdopen(os.open(path, os.O_WRONLY | os.O_APPEND | os.O_CREAT, 0o600), "a")
    except OSError as error:
        raise Stop(f"{path} cannot be written: {error}")


# ---------- one account ----------

def prepare(client, email, args, db_password, owner=None):
    """Gives the signed-in account what is missing; returns what was changed. `owner`, given for a visitor, marks the
    workspace as prepared, so that the visitor cannot delete it (the visitor could not connect the sample again)."""
    changed = []
    found = [w for w in client.call("GET", "/workspaces") if w["name"] == WORKSPACE]
    if found:
        wid = found[0]["id"]
    else:
        wid = client.call("POST", "/workspaces", {"name": WORKSPACE})["id"]
        changed.append("workspace")
    if owner and owner.call("PUT", f"/admin/workspaces/{wid}/prepared", {})["changed"]:
        changed.append("marked as prepared")
    base = f"/workspaces/{wid}"
    wanted = {"kind": "postgres", "host": args.db_host, "port": args.db_port, "database": args.db_name,
              "username": args.db_user, "useTls": False}
    try:
        stored = client.call("GET", base + "/connection")
    except ApiError as error:
        if error.status != 404:
            raise
        stored = {}
    schema_read = stored.get("schemaRead", False)
    if any(stored.get(k) != v for k, v in wanted.items()):
        client.call("PUT", base + "/connection", {**wanted, "password": db_password, "trustCert": False})
        changed.append("connection")
        schema_read = False
    if not schema_read:
        client.call("POST", base + "/introspect")
        changed.append("schema")
    uploaded = {s["fileName"] for s in client.call("GET", base + "/sources")}
    for name in FILES:
        if name not in uploaded:
            client.upload(base, name, (SHOP / name).read_bytes())
            changed.append(name)
    saved = {row["question"]: row for row in client.call("GET", base + "/examples")}
    added = updated = 0
    for question, sql in questions():
        row = saved.get(question)
        if row and as_written(row) == sql:
            continue
        client.call("POST", base + "/examples", {"question": question, "sql": sql})  # replaces the same question
        if row:
            updated += 1
        else:
            added += 1
    if added:
        changed.append(f"{added} saved questions")
    if updated:
        changed.append(f"{updated} saved questions updated")
    rows = client.call("GET", base + "/examples")
    missing = {q for q, _ in questions()} - {row["question"] for row in rows}
    broken = [row["question"] for row in rows if row["problem"]]
    if missing or broken:
        raise Stop(f"{email}: saved questions missing {sorted(missing)}, not usable {broken}")
    say(f"{email}: {', '.join(changed) if changed else 'ready, nothing to change'} ({len(rows)} saved questions)")
    return changed


# ---------- main ----------

def secret(name):
    value = os.environ.get(name)
    if not value:
        raise Stop(f"The environment variable {name} is not set.")
    SECRETS.append(value)
    return value


def arguments():
    p = argparse.ArgumentParser(description="Make the hosted demo ready through the app's API.", allow_abbrev=False)
    p.add_argument("--url", required=True, help="the app, for example https://host (http only for 127.0.0.1)")
    p.add_argument("--owner-email", required=True)
    p.add_argument("--owner-password-env", required=True, metavar="NAME")
    p.add_argument("--db-password-env", default="DEMO_RO_PASSWORD", metavar="NAME")
    p.add_argument("--db-host", required=True, help="the sample database as the app reaches it")
    p.add_argument("--db-port", type=int, default=5432)
    p.add_argument("--db-name", default="shop")
    p.add_argument("--db-user", default="dbsc_ro")
    p.add_argument("--visitor", action="append", default=[], metavar="EMAIL", help="invited account; repeat for more")
    p.add_argument("--passwords-file", type=Path, help="0600 file for the visitors' passwords, outside the project")
    args = p.parse_args()
    parsed = urllib.parse.urlsplit(args.url)
    if not (parsed.scheme == "https" or parsed.scheme == "http" and parsed.hostname == "127.0.0.1"):
        p.error("--url must be https, or http://127.0.0.1:<port>")
    args.url = args.url.rstrip("/").removesuffix("/api") + "/api"
    args.visitor = list(dict.fromkeys(v.strip().lower() for v in args.visitor))
    if args.visitor:
        if not args.passwords_file:
            p.error("--visitor needs --passwords-file")
        if args.passwords_file.resolve().is_relative_to(ROOT):
            p.error("--passwords-file must be outside the project folder")
        if args.owner_email.lower() in args.visitor:
            p.error("the owner is not a visitor")
    return args


def main():
    args = arguments()
    owner_password, db_password = secret(args.owner_password_env), secret(args.db_password_env)
    passwords = read_passwords(args.passwords_file) if args.visitor else {}
    owner = Client(args.url)
    owner.sign_in(args.owner_email, owner_password)
    if not owner.call("GET", "/auth/me")["isOwner"]:
        raise Stop(f"{args.owner_email} is not the owner of this app.")
    changes, failed = 0, []
    # The owner first: other accounts may save only a connection that the owner's saved connection uses.
    changes += bool(prepare(owner, args.owner_email, args, db_password))
    existing = {a["email"].lower() for a in owner.call("GET", "/admin/accounts")}
    for email in args.visitor:
        try:
            if email not in existing:
                with open_passwords(args.passwords_file) as out:
                    made = owner.call("POST", "/admin/accounts", {"email": email})
                    SECRETS.append(made["password"])
                    out.write(f"{email}\t{made['password']}\n")
                passwords[email] = made["password"]
                changes += 1
                say(f"{email}: account added, password written to {args.passwords_file}")
            if email not in passwords:
                raise Stop(f"the account exists and {args.passwords_file} holds no password for it; not changed")
            visitor = Client(args.url)
            visitor.sign_in(email, passwords[email])
            changes += bool(prepare(visitor, email, args, db_password, owner))
        except Stop as problem:
            say(f"{email}: FAILED: {problem}")
            failed.append(email)
    if failed:
        raise Stop(f"{len(failed)} of {len(args.visitor)} visitor accounts are not ready.")
    say("Ready." if changes else "Ready. Nothing was changed.")


if __name__ == "__main__":
    try:
        main()
    except Stop as problem:
        say(f"FAILED: {problem}")
        sys.exit(1)
