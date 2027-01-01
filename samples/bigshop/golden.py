#!/usr/bin/env python3
"""Runs questions.md on the bigshop database against a started app. Standard library only; needs ../../.env.

Any provider the app has, same questions and scoring:
  golden.py --provider claude     --model claude-haiku-5-5
  golden.py --provider ollama     --model <name> [--server http://127.0.0.1:11434] [--num-ctx 8192]
  golden.py --provider compatible --model <name> --server http://127.0.0.1:8000
  golden.py --measure-only        (no model at all: only the prompt size and table count per question)
Every run first measures what the app would send: the app is pointed at a tiny loopback stub inside this script
(as an OpenAI-compatible server), which records the message sizes and answers "cannot_answer". The app itself
does not expose this.

Same pattern as ../shop/golden.py, but the reference SQL runs straight in the database (psql in the sample
container, as dbsc_ro), so scoring does not depend on the app's guard or row cap. One pass per model.
"""
import argparse, http.cookiejar, http.server, itertools, json, re, secrets, subprocess, threading, time, urllib.error, urllib.request, uuid
from collections import Counter
from pathlib import Path

HERE = Path(__file__).parent
ENV = dict(l.split("=", 1) for l in (HERE / "../../.env").read_text().splitlines() if "=" in l and not l.startswith("#"))
TOLERANCE = 0.011


def questions():
    for block in re.split(r"^## ", (HERE / "questions.md").read_text(), flags=re.M)[1:]:
        item = {"id": block.split()[0]}
        item.update(re.findall(r"^(type|question|expect|reply|void): (.+)$", block, flags=re.M))
        item["sql"] = re.search(r"^```sql\n(.+?)\n```", block, flags=re.M | re.S).group(1)
        yield item


def reference(sql):
    """Rows of the reference query. psql CSV, NULL written as \\N."""
    run = subprocess.run(["docker", "exec", "dbsc-samples-postgres-1", "psql", "-U", "postgres", "-d", "bigshop", "-q", "--csv", "-t",
                          "-P", "null=\\N", "-v", "ON_ERROR_STOP=1", "-c", "SET ROLE dbsc_ro", "-c", sql],
                         capture_output=True, text=True, check=True)
    import csv, io
    return [[None if v == "\\N" else v for v in row] for row in csv.reader(io.StringIO(run.stdout))]


def value(v):
    if v is None:
        return None
    try:
        return float(v)
    except ValueError:
        v = v.strip()
        month = re.fullmatch(r"(\d{4}-\d{2})(-01)?( 00:00:00(\.0+)?(\+\d\d(:\d\d)?)?)?", v)
        if re.fullmatch(r"(?i)(no|unassigned|without)\b.*\b(rep|representative|carrier)\b.*|unassigned", v):
            return "(none)"  # the wording of a "nobody" line is free
        return month.group(1) if month else v


def close(a, b):
    if isinstance(a, float) and isinstance(b, float):
        return abs(a - b) <= TOLERANCE
    return a == b


def key(row):
    return tuple((v is None, 0 if isinstance(v, float) else 1, v if isinstance(v, float) else 0.0, str(v)) for v in row)


def rescore(files):
    """Scores saved answers again from their SQL (no model call). Only SQL the app itself ran is executed."""
    expected = {q["id"]: (q["expect"], reference(q["sql"])) for q in questions()}
    void = {q["id"] for q in questions() if "void" in q}
    for name in files:
        records = json.loads(Path(name).read_text())
        for r in records:
            if r["id"] in void:
                r["outcome"] = "void"
            if r["outcome"] not in ("correct", "wrong", "no-clarify"):
                continue
            expect, want = expected[r["id"]]
            got = reference(r["sql"])
            right = len(got) <= 500 and same(want, got)
            if r["outcome"] == "no-clarify":
                r["matches_intended"] = right
                continue
            new = "correct" if right else "wrong"
            if new != r["outcome"]:
                print(Path(name).name, r["id"], r["outcome"], "->", new)
                r["outcome"] = new
        Path(name).write_text(json.dumps(records, indent=1))
        print(Path(name).name, sum(r["outcome"] == "correct" for r in records), "/", sum(r["outcome"] != "void" for r in records))


def same(want, got):
    """Same rows in any order; extra columns in the answer are fine."""
    if len(want) != len(got):
        return False
    if not want:
        return True
    want = sorted(([value(v) for v in row] for row in want), key=key)
    got = [[value(v) for v in row] for row in got]
    # candidate answer columns for each reference column: same values as a multiset
    columns = []
    for i in range(len(want[0])):
        w = sorted((row[i] for row in want), key=lambda v: key([v]))
        columns.append([j for j in range(len(got[0])) if all(close(a, b) for a, b in zip(w, sorted((r[j] for r in got), key=lambda v: key([v]))))])
    for pick in itertools.product(*columns):
        if len(set(pick)) != len(pick):
            continue
        left = [[row[j] for j in pick] for row in got]
        for row in want:
            hit = next((n for n, other in enumerate(left) if all(close(a, b) for a, b in zip(row, other))), None)
            if hit is None:
                break
            left.pop(hit)
        else:
            return True
    return False


class Stub(http.server.BaseHTTPRequestHandler):
    """Stands where a model server would: notes the size of what the app sent. Calls nothing."""
    last = {}

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        system, user = (m["content"] for m in body["messages"])
        schema = json.dumps(body["response_format"]["json_schema"]["schema"], separators=(",", ":"))
        block = system[system.find("<schema>"):system.find("</schema>")]
        Stub.last = {"prompt_chars": len(system) + len(user), "system_chars": len(system), "user_chars": len(user),
                     "schema_chars": len(block), "output_schema_chars": len(schema),
                     "tables_sent": len(re.findall(r"^table ", block, flags=re.M))}
        answer = json.dumps({"status": "cannot_answer", "sql": "", "explanation": "size only", "assumptions": [],
                             "question": "", "options": [], "tables_used": []})
        reply = json.dumps({"choices": [{"finish_reason": "stop", "message": {"content": answer}}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)

    def log_message(self, *args):
        pass


def main():
    args = argparse.ArgumentParser()
    args.add_argument("--provider", default="claude", choices=["claude", "ollama", "compatible"])
    args.add_argument("--model", default="claude-haiku-5-5")
    args.add_argument("--server", default="", help="address of the Ollama or OpenAI-compatible server")
    args.add_argument("--num-ctx", type=int, default=32768, help="Ollama context size (app default)")
    args.add_argument("--measure-only", action="store_true")
    args.add_argument("--rescore", nargs="+", default=[], help="result files to score again from their SQL")
    args.add_argument("--effort", default="medium", help="the app's default")
    args.add_argument("--only", default="", help="for example J1,U1")
    args.add_argument("--base", default="http://127.0.0.1:5080/api")
    args.add_argument("--out", default="", help="write one JSON record per question")
    args = args.parse_args()
    if args.rescore:
        return rescore(args.rescore)
    opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))

    signed = {}  # the header of the sign-in key, once the sign-in answer holds a `key`
    def call(method, path, body=None, content_type="application/json"):
        data = body if isinstance(body, bytes) else json.dumps(body).encode() if body is not None else None
        request = urllib.request.Request(args.base + path, data, {"Content-Type": content_type, "X-Requested-With": "dbsc", **signed}, method=method)
        try:
            with opener.open(request, timeout=600) as response:
                text = response.read()
        except urllib.error.HTTPError as error:
            raise RuntimeError(f"{path}: {error.code} {error.read().decode()[:300]}")
        answer = json.loads(text) if text else None
        if path == "/auth/login" and "key" in answer:
            signed["X-Dbsc-Key"] = answer["key"]
        return answer

    expected = {q["id"]: reference(q["sql"]) for q in questions()}
    user = {"email": f"golden-{uuid.uuid4().hex[:8]}@example.com", "password": secrets.token_urlsafe(16)}
    call("POST", "/auth/register", user)
    call("POST", "/auth/login", user)
    workspace = call("POST", "/workspaces", {"name": f"bigshop {args.model}"})["id"]
    base = f"/workspaces/{workspace}"
    call("PUT", base + "/connection", {"kind": "postgres", "host": "127.0.0.1", "port": 55432, "database": "bigshop",
                                       "username": "dbsc_ro", "password": ENV["DEMO_RO_PASSWORD"], "useTls": False, "trustCert": False})
    print("introspect", json.dumps(call("POST", base + "/introspect")))
    for name in ("dictionary.csv", "description.md", "er.mmd"):
        boundary = uuid.uuid4().hex
        body = (f'--{boundary}\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\n\r\n'.encode()
                + (HERE / name).read_bytes() + f"\r\n--{boundary}--\r\n".encode())
        print(name, json.dumps(call("POST", base + "/sources", body, f"multipart/form-data; boundary={boundary}"))[:700])
    def settings(provider, model):
        call("PUT", base + "/settings", {"provider": provider, "model": model, "effort": args.effort, "temperature": 0,
                                         "numCtx": args.num_ctx, "maxRows": 500, "timeoutSeconds": 30, "shareDataValues": False})

    def chosen():
        return [q for q in questions() if (not args.only or q["id"] in args.only.split(",")) and "void" not in q]

    stub = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Stub)
    threading.Thread(target=stub.serve_forever, daemon=True).start()
    call("PUT", "/providers/compatible", {"baseUrl": f"http://127.0.0.1:{stub.server_port}"})
    settings("compatible", "size-only")
    sizes = {}
    for q in chosen():
        Stub.last = {}
        call("POST", base + "/ask", {"question": q["question"]})
        sizes[q["id"]] = Stub.last
    stub.shutdown()
    if args.measure_only:
        if args.out:
            Path(args.out).write_text(json.dumps(sizes, indent=1))
        for i, size in sizes.items():
            print(i, json.dumps(size))
        return
    if args.server:
        call("PUT", f"/providers/{args.provider}", {"baseUrl": args.server})
    elif args.provider == "compatible":
        raise SystemExit("--provider compatible needs --server")
    elif args.provider == "ollama":
        call("PUT", "/providers/ollama", {"baseUrl": "http://127.0.0.1:11434"})
    settings(args.provider, args.model)

    records = []
    for q in chosen():
        record = {"id": q["id"], "type": q["type"], "provider": args.provider, "model": args.model, "asked": False, **sizes[q["id"]]}
        answer, started = {}, time.time()
        try:
            answer = call("POST", base + "/ask", {"question": q["question"]})
            if answer["status"] == "clarify":
                record.update(asked=True, clarify=answer["question"], options=answer["options"])
                if q["expect"] == "clarify":
                    answer = call("POST", base + "/ask", {"conversationId": answer["conversationId"], "replyTo": answer["messageId"], "question": q["reply"]})
            status = answer["status"]
            if status == "answered":
                right = same(expected[q["id"]], answer["rows"]) and not answer["truncated"]
                if q["expect"] == "clarify" and not record["asked"]:
                    outcome = "no-clarify"
                    record["matches_intended"] = right
                else:
                    outcome = "correct" if right else "wrong"
                record["rows"] = [len(answer["rows"]), len(expected[q["id"]])]
            else:
                outcome = "asked" if status == "clarify" else status
        except (RuntimeError, OSError) as error:
            outcome = "timeout" if "too long" in str(error) or isinstance(error, TimeoutError) else "error"
            record["note"] = str(error)
        record.update(outcome=outcome, seconds=round(time.time() - started, 1), sql=answer.get("sql", ""), repairs=answer.get("repairs", 0),
                      reason=answer.get("reason", ""), explanation=answer.get("explanation", ""), assumptions=answer.get("assumptions", []))
        records.append(record)
        if args.out:
            Path(args.out).write_text(json.dumps(records, indent=1))
        print(f"{q['id']:3} {outcome:10} {record['seconds']:6}s {'(asked) ' if record['asked'] else ''}{record.get('note', '') or record['reason']}"[:250], flush=True)
        if "usage limit" in record.get("note", ""):
            print("usage limit: stopping this model")
            break
    print(f"TOTAL {sum(r['outcome'] == 'correct' for r in records)}/{len(records)} on {args.model}")


if __name__ == "__main__":
    main()
