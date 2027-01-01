# ADR 0005: A hosted demo on the Hostinger server

Status: accepted, answered in section 11. Date: 2027-01-01. Designed from the code at `baebadc`, when nothing was built; sections 3, 5 to 9 now follow what is built (`e07cfe9`). Phase A is live at the demo address (2027-01-01). Phase B now uses a small model by the owner's choice, without waiting for a bigger server (confirmed again 2027-01-01: the demo's own model in its own engine container, not the server's shared one). Phase B was deployed on 2027-01-01 (dated notes in sections 4 and 8). Progress is in PLAN.md 13.

**Answer first:** run the demo as its own small stack (app, sample PostgreSQL, later its own Ollama from the image the server already has). Do not use the Ollama container already on the server, used by another app. A live model does **not** fit the deployment rules' memory rule on the chosen server: the smallest model needs about 2 GB (measured peak 1555 MiB) on top of the app and database, which is more than the rule leaves. So release in two phases: **A**, saved questions with no model (fits); **B**, the model, after the server is bigger. **Changed 2027-01-01:** B runs on the same server, with a 1900 MB limit for the engine, and is deployed (section 8).

## 1. Context

Request: release on Hostinger, and "on hostinger we already have ollama that we use".

The app today is made for one computer:

| Fact | Where |
|---|---|
| Listens on `127.0.0.1` only | `crates/dbsc-web/src/lib.rs:185-187` |
| Serves only `Host: 127.0.0.1:<port>`; `localhost` is redirected; all else is 400 | `crates/dbsc-web/src/http.rs:117-142`, `:200-209` |
| Cookie is `HttpOnly`, `SameSite=Strict`, not `Secure`; a key in `localStorage` must come with it | `crates/dbsc-web/src/secrets.rs:94-101`, `http.rs:165-169`, `web/app.js` `api()` |
| Engine is `http://127.0.0.1:<EnginePort>`; any non-loopback host is refused | `crates/dbsc-ai/src/ollama.rs:175-178`, `outbound.rs:31-41` |
| The app starts no engine process. It asks the engine to pull, load and unload, only for tags of its own list | `crates/dbsc-ai/src/ollama.rs:238-246`, `:286-290` |
| The first account can always be registered and is the owner | `crates/dbsc-web/src/auth.rs:103-107`, `:185-190`, `http.rs:243-246` |
| A saved question is answered before any model is asked | `crates/dbsc-web/src/ask.rs`, `saved_answer` comes before `answerer` |
| No Dockerfile; `docker-compose.yml` holds only the sample databases | repository root |

The server has a TLS proxy (Traefik with Let's Encrypt) and already holds an Ollama container that belongs to another app. That container is left as it is.

## 2. Options

**How to serve behind Traefik**

| Option | For | Against |
|---|---|---|
| **A. Two settings in the app (chosen)** | the host check stays in the app; cookie can be `Secure` | code change |
| B. A proxy beside the app that rewrites `Host` to `127.0.0.1:<port>` | no change to the host check | a second image; the DNS rebinding check no longer means anything; cookie and first account still need code |

**Where the model runs**

| Option | Memory | Risk |
|---|---|---|
| **A. Own Ollama in our stack (chosen for phase B)** | 1555 MiB peak (about 1.52 GB), of which the Ollama server process is 55 MiB (measured) | competes for CPU and memory only, with its own limit |
| B. The Ollama container already on the server, used by another app | about the same: the model needs the same room wherever it loads | another app's settings and network change, it restarts, and both apps share one CPU limit |
| **C. No model (chosen for phase A)** | none | new questions cannot be asked |

"We already have Ollama" saves little here: the image is reused in option A too. A shared engine saves only the idle overhead of a second process.

## 3. Decision 1: serving behind Traefik

Two new settings, both empty by default. With both empty the app behaves as on one computer, and tests must prove it; what the build changed there too is listed under "Added in the build".

| Setting | Default | Meaning |
|---|---|---|
| `BindAddress` | `127.0.0.1` | IP address to listen on. In the container `0.0.0.0` |
| `PublicHost` | empty | one exact host name, no scheme, no port. Setting it turns on **public mode** |

| Change | Code |
|---|---|
| Read and check the settings. Refuse to start when `BindAddress` is not loopback and `PublicHost` is empty, or when public mode has `AllowRegistration=true` | `crates/dbsc-web/src/env.rs:44-63`, `crates/dbsc-app/src/lib.rs:16-39`, `:66-71` |
| `serve` takes the address | `crates/dbsc-web/src/lib.rs:185-187`, `crates/dbsc-app/src/main.rs:39-41` |
| Public mode: `Host` equal to `PublicHost` (no port or 443) is ours. `127.0.0.1:<port>` serves only the health route (for the container check). No `localhost` redirect. All else stays 400 | `crates/dbsc-web/src/http.rs:117-142`, `:200-209`; `lib.rs:71-72`, `:96` |
| Public mode: cookie name `__Host-dbsc`, adds `Secure` (apps on sibling host names cannot then set it) | `crates/dbsc-web/src/secrets.rs:81`, `:96`, `:99-101`; `http.rs:163` |
| Public mode: `Strict-Transport-Security` header | `crates/dbsc-web/src/http.rs:210-216` |
| Add `GET /health/ready`, which the deployment rules' check calls | `crates/dbsc-web/src/lib.rs:133` |

**The per-port key stays unchanged.** `localStorage` is separate for each origin, so it works under https, and a stolen cookie alone is still not a sign-in.

**Stays refused:** other host names, non-GET without `X-Requested-With`, any request without cookie and key, registration, connections other than the owner's (for other accounts), and non-loopback engine hosts other than the one in `EngineHost` (phase B).

### Added in the build (public mode)

The exact values are in [API.md](../API.md), which is the contract.

| Rule | Design | Why |
|---|---|---|
| Failed sign-ins | counted per email and client address (5 in 15 minutes), with a higher count for all addresses together (100) | one person's mistakes do not make another wait |
| Client address | the last entry of `X-Forwarded-For`, which the proxy appends; the only forwarded header read, and only for that count | behind a proxy the connection's address is not the visitor's |
| Request bodies | a limit per route, refused with 413 before parsing: 8 KB for register, sign-in and password; 1 MB for other JSON; an upload its file limit plus its frame. The small limits also hold on one computer, where upload and `PUT knowledge` stay at 11 MB. A JSON body has 20 seconds to arrive | a small server keeps its memory |
| Per account | 5 workspaces; 10 uploaded files, 5 MB with their reports and stored schema knowledge; 1,000 chat turns | one account cannot fill the disk |
| History | a rolling window of the newest 1,000 lines for each account: a further line drops the oldest, and no query is refused for it; the name and date of a deleted workspace are kept only while one of its lines is | the disk stays bounded and the demo stays usable |
| Stored schema knowledge | the limits (768 KB, and the account's 5 MB) hold on every way of saving it: upload, edit, views and schema read; a save that does not make it larger is always taken | no route goes around a limit |
| List of saved questions (also on one computer) | two such requests are checked at a time in the whole app and the others wait; at most 4 under way for one account and 16 for all, a further one is 429 | checking the list costs memory and processor time |
| Uploads | at most 512 KB, a SQL file 128 KB; no PNG, JPG or PDF; one upload at a time for the owner and one for all others | bounded memory while reading |
| Statement timeout | at most 30 seconds | run places are few |
| Sign-in life | ends 24 hours after it was made (on one computer: 14 days, renewed while used) | short life on a public address |
| Other accounts' connection | host, port, database and user must be those of a saved connection of the owner | the demo is for the sample database |
| Screen | says "this server", and shows a demo notice: sample data only, type nothing private, what is kept, and how to read the dates of an answer. The sign-in page shows one short warning in full view, "Demo for sample data only. Type nothing private: the owner of this server can see what you enter.", with the whole notice behind "More" (**changed 2027-01-01**: the owner's review asked for a calmer sign-in screen; the essential warning stays visible); after sign-in one line shows, "Demo for sample data only. Type nothing private. Check dates in answers.", with the whole notice behind "More" | the visitor knows where the data is and what an answer can get wrong, and a phone still shows the screen |
| Prepared workspace | the account it was prepared for cannot delete it or remove its connection (the owner's choice, 2027-01-01, PLAN.md 15.7). Built, not yet deployed; workspaces prepared earlier are marked only by a new run of `prepare.py` | the visitor has no sample password and could not connect it again |
| Headers | `Strict-Transport-Security`, and the content security policy adds `base-uri` and `form-action`; `Referrer-Policy` on one computer too | browser side defences |

Password hashing and saved-question checks run off the async threads, so that they do not hold other requests.

**Condition for the client address:** the proxy must be the only way to the app, must append the client address itself, and must not trust forwarded headers sent by clients. If the stack changes so that this is no longer true, this rule has to change with it.

### The stack

TLS ends at the server's proxy. Inside the server the app speaks plain http. [compose.phase-a.yml](../../deploy/compose.phase-a.yml) and [deploy/README.md](../../deploy/README.md) hold the details.

- The app's networks are closed: no route out, and no host address on the bridge. The app needs no outbound access in phase A. This needs Docker Engine 28 or later.
- So the server's proxy cannot reach the app directly. A small `relay` container sits between them and forwards TCP to the app and to nothing else; the forwarded header passes unchanged.
- The proxy adds its own body limits (16 KB for `/api/auth`, 1.25 MB for the rest) and a rate limit on `/api/auth` (30 a minute per address, burst 15). They are a second layer over the app's.
- The app and the database see separate parts of the one volume (section 7).
- PostgreSQL temporary files have their own small memory area, apart from the data.
- Every container has a process limit, dropped capabilities, a read-only root and no new privileges.

## 4. Decision 2: the engine (phase B)

A second Ollama service `engine` in our stack, from an image already present on the server, pinned by digest, so no new image download.

**App changes**

| Change | Code |
|---|---|
| Setting `EngineHost`, default `127.0.0.1`, read once at start, host name or IP only | `crates/dbsc-web/src/env.rs:57-63`, `crates/dbsc-app/src/lib.rs:18`, `:28` |
| Build the address from host and port | `crates/dbsc-ai/src/ollama.rs:1`, `:175-195` |
| The engine client allows loopback or exactly that one host; redirect and proxy stay off | `crates/dbsc-ai/src/outbound.rs:19-41` |
| When the host is not loopback the engine is **remote**: no download and no stop (422 `CANNOT_DOWNLOAD`, "The person who runs the server adds models."), and the screen offers no button | `crates/dbsc-web/src/ai.rs:40-51`, `crates/dbsc-ai/src/service.rs:164-169`, `:222-246`, `web/app.js:605-615`, `:641` |

Load and unload stay: the engine is our own.

**Selectable models:** Light (`qwen2.5-coder:1.5b`) only. Standard needs a 12 GB machine (`crates/dbsc-ai/models.json`), so the app refuses it on a smaller server (it reads the host's memory, `machine.rs`; UNVERIFIED inside a container).

**Server changes**

- `engine`: `backend` network only, no port, no Traefik label; `OLLAMA_NUM_PARALLEL=1`, `OLLAMA_MAX_LOADED_MODELS=1`, `OLLAMA_NO_CLOUD=1` (UNVERIFIED for that image's version); not signed in to any account.
- The model is downloaded once by a one-shot service (`ollama pull qwen2.5-coder:1.5b`, 986 MB). Only in that deploy stage the engine also joins a network with internet access; the next stage removes it.
- In Settings, Advanced, the owner sets threads to 1 (matches the CPU limit). One model call at a time is already built (`crates/dbsc-web/src/ask.rs`, `Busy.model`).

**Risk to the server.** Limits stop one container from growing, not the host from running out. So every demo container gets `oom_score_adj: 800` or higher (dies first) and the engine gets a low `cpu_shares`. Answers will be slow on 1 CPU: about 6 to 13 seconds each (estimate from not measured on x86).

**Status note, 2027-01-01: built, then deployed the same day (section 8).**

- App (`70d0b52`, `c8e5c69`, `902721b`, `7d06faa`): the setting `EngineHost`. For an engine on another host the app downloads nothing, offers only the Light model and refuses model download and stop. In public mode the stored AI options are bounded (context 8192, threads 2, answer 2048, time limit 120 s, kept loaded 30 minutes), one account asks at most 30 new questions an hour, and visitors see no engine version or machine facts ([API.md](../API.md)).
- Server files (`d6f9496`): [compose.phase-b.yml](../../deploy/compose.phase-b.yml) and a one-time project [compose.phase-b-model.yml](../../deploy/compose.phase-b-model.yml) that downloads the model, in place of the temporary network above. The order and the checks are in [deploy/README.md](../../deploy/README.md), Phase B.

## 5. Decision 3: the first account

The owner is **seeded from the server environment at first start, before the app listens**.

- Public mode with no account: create the owner from `OwnerEmail` and `OwnerPassword` (same rules as registration, stored only as the PBKDF2 hash). Either missing or invalid: do not start.
- An account exists: both are ignored. The values are removed from the server environment right after the first start ([deploy/README.md](../../deploy/README.md), First deploy).
- Public mode never allows registration, so the "first account may always register" rule can no longer be reached.
- Code: a seeding function beside `give_new_password` (`crates/dbsc-web/src/admin.rs:121-135`) using `checked_email` and `checked_password` (`auth.rs:136-150`), called in `crates/dbsc-app/src/lib.rs:20` before the router is built.

Per the credential rule the values live in the project's gitignored `.env.prod` and the server environment, never in the compose text, image, logs or git: `APP_MASTER_KEY`, `OwnerEmail`, `OwnerPassword`, `DEMO_PG_PASSWORD`, `DEMO_RO_PASSWORD`. `.env.prod` is gitignored.

**Visitors are invite-only, one account each**, added by the owner (Admin, or `samples/hosted/prepare.py`; the app makes the password). A shared demo account would not work: one visitor's sign-out ends all sessions, and anyone could change its password.

## 6. Decision 4: the database

A sample PostgreSQL 16, pinned by digest, on the closed `backend` network, no published port, data in memory (reloaded at each start), 256 MB hard limit. The app connects with `dbsc_ro`. The seed is [samples/hosted/seed.sql](../../samples/hosted/seed.sql): it travels in the app image, and a one-shot `seed` service copies it to the volume.

The read-only role is limited: 8 connections, `temp_file_limit` 4 MB a session, `work_mem` 1 MB, no parallel workers or JIT, lock and idle timeouts, read-only by default ([samples/hosted/README.md](../../samples/hosted/README.md)). The server settings in the compose text match, and temporary files have a 48 MB memory area of their own. A database that stays unhealthy is restarted and loaded anew.

[prepare.py](../../samples/hosted/prepare.py) adds the invited accounts and prepares each workspace through the app's API. It saves every checked question with its SQL (the typed form of the save route), so it needs no model or engine.

**SQL Server is left out:** its 2 GB limit does not fit.

The README's six conditions for PostgreSQL were written for real data. Here 1, 3 and 4 are met, registration is off as 5 asks, and 6 (whoever reads the answers knows the date and timestamp warning) is covered for visitors by the demo notice, which carries that warning behind "More": on the sign-in page under the short warning, and after sign-in under a short line that says to check dates in answers. **Not met, two:** 2 (`vm.overcommit_memory=2` is a setting of the whole host) and TLS in 5 (the database connection stays on a closed internal network). This is acceptable for sample data only. **No real database is ever connected to the demo.** The owner saves no connection but the sample one.

## 7. Decision 5: data

One named volume (docker standard: one volume), mounted by subpath. `app` sees only `/data/app` (user 10001, folder 0700, `app.db` mode 0600). `db` sees only `/data/seed`, read-only. Only the one-shot `seed` service sees both. The image holds the two folders with these owners, and phase A creates the volume from it. Phase B adds `/data/ollama` (`OLLAMA_MODELS`, user 10002), which is not in the image yet; running the Ollama image as non-root is UNVERIFIED. As built: the one-time project [compose.phase-b-model.yml](../../deploy/compose.phase-b-model.yml) makes the folder `ollama` and downloads the model, and the engine runs as user 10002. `app.db` on this volume is a recorded exception to "no database files on the shared volume" (one writer, little traffic).

`APP_MASTER_KEY` is generated once and never changed: with another key the saved database password cannot be opened. **Backups are out of scope.** Losing the volume means setting the demo up again.

## 8. Decision 6: limits and budget

| Container | Memory | CPU | Processes | Phase |
|---|---|---|---|---|
| `seed` (one-shot, ends before the others start) | 32 MB | 0.25 | 16 | A |
| `db` (its memory areas count inside this) | 256 MB | 0.5 | 100 | A |
| `app` (non-root, read-only root, `tmpfs /tmp`) | 256 MB | 0.5 | 200 | A |
| `relay` | 64 MB | 0.25 | 64 | A |
| `engine` | 1900 MB (designed as **E**, below) | 1.0 | 128 | B |
| `fetch` (one-time project, downloads the model; the engine is not running then) | 1 GB | 0.5 | 128 | B, before the engine |

Phase A runs with 576 MB of limits (`db`, `app`, `relay`). `memswap_limit` equals `mem_limit` everywhere. App memory on Linux is UNVERIFIED (not measured).

**Measured** ([measurement](../analysis/hosted-memory.md), on a Mac, context 8192, CPU only as set by the app; 1 GB here is 1024 MiB):

| Model | Peak, Ollama server and model process | Seconds per answer, median (Mac) |
|---|---|---|
| Light, `qwen2.5-coder:1.5b` | 1555 MiB (1.52 GB) | 0.95 with 4 threads, 2.15 with 1 thread |
| `qwen3.5:2b-q4_K_M` | 2770 MiB (2.71 GB), does not fit | 4.0 with 4 threads |

**E = 2 GB** (2048 MiB): the Light peak plus a margin of 493 MiB (32 percent). The margin is for what is not verified: memory on Linux x86, where a container limit also counts file cache.

| Budget, against the room the hosting rule leaves (a ceiling on used memory plus new limits) | Result |
|---|---|
| Phase A: 576 MB running | **Fits**, less than half of the room |
| Phase B: 576 MB + E, about 2.6 GB | **Does not fit**, well over |

**Phase B does not fit.** Even with no margin at all (E = 1.52 GB) it is over the rule. Passing the rule needs a bigger server. Sharing an Ollama container that is already there does not change this: the model needs the same new memory wherever it loads.

CPU is also tight: the standard sets a ceiling on peak CPU, and inference on one full CPU is expected to pass it. On 1 shared x86 CPU expect about 6 to 13 seconds per answer (estimate, not measured). Linux memory and x86 speed are UNVERIFIED: measure once on the server before relying on the margin.

Read the server's memory again at deploy time; the budget here comes from one reading.

**Status note, 2027-01-01.** The text above is kept as the record of the design. It is changed in these points:

- The limit used for `engine` is **1900 MiB** with one CPU, not E = 2 GB. By the deploy tool's read-only check, the server's sum of limits then comes to 83 percent, within the rule of 85 percent. So "Phase B does not fit" no longer holds.
- The engine alone was run locally on arm64 with that limit: 1,528 MiB after the model loaded, 1,790 MiB at the peak, 48 MiB after the idle unload. It ran as user 10002.
- The earlier measurement (1555 MiB) repeated one schema and did not cover different questions. With the runner's default cache of earlier prompts, the engine ran out of memory on the fourth different question. The cache is now off.
- Changed after that run (`573c229`): the engine shares a network with the app only, not with the database; the app does not wait for it. [deploy/README.md](../../deploy/README.md) records a local trial of phase B on ARM, with the app image for x86 under emulation.
- Deployed on 2027-01-01: the image from the new code, the model download, then the stack with the engine. New questions were answered over https. Five short ones took 1.6 to 15.9 seconds (the first loads the model). Not all were right: one failed on a column that does not exist, and one added a filter nobody asked for.
- Not yet measured on the server: the engine's memory, and a long question against the time limit.
- Open: one long question took 127 s on one thread locally, above the 120 s limit of public mode. The deploy notes give about 22 seconds for the longest question tried with the sample schema. To be settled on the server.

## 9. Decision 7: security review before the address is public

Earlier reviews assumed one computer, so the demo gets its own. security reviewer reviewed the built demo on 2027-01-01: the hosted review (kept outside this repository). Its findings were fixed in `31625df`, `fb0900f`, `30c02af`, `0f81d96`, `2706244`, `774f1b8`, `bc314f4`, `d55e8a3`, `0ad8c59`, `f0a7ddf` and `950f2fb`. The second reading of the fixes was done on 2027-01-01. Result: phase A may go public with conditions, and none of them is a Critical or High finding. Its one Medium and the smaller notes are fixed in `55a276a`, `2ffa5ff`, `8a01264`, `a20f963`, `efaa02e` and `e07cfe9`. The reports are not part of this repository.

The conditions that must all be true before the address is public are:

- the checklist in [deploy/README.md](../../deploy/README.md), "Before the address is public";
- the server's Docker Engine is 28 or later and its Compose 2.26 or later, for the closed networks and the split mounts;
- the proxy passes the real client address (the condition in section 3).

Status, 2027-01-01: the image is published, the stack runs on the server, and it was checked over https and in a browser (8 checks passed, 3 failed; fixes were built and went out with the later deploy). Still not proven on the server: that the app sees each visitor's own address when several clients connect (one client was used), and that outbound traffic is refused from inside the app container (proven only locally).

**Out of scope for a demo:** open sign-up, mail, password recovery by mail, two-factor sign-in, backups, high availability, real customer data, cloud models (parked, ADR 0002 section 12).

## 10. Consequences

- One build serves both: without the new settings a person's own computer behaves as before, except the smaller body limits on the small routes, the bound on requests for the list of saved questions and one more response header (`Referrer-Policy`).
- Phase A shows sign-in, schema, saved questions with checked answers, history and the demo notice. A new question answers "The AI engine is not running". Saved questions belong to a workspace of one account, so each invited account's workspace is prepared through the API after the deploy.
- The app's own limits, the proxy's limits and the closed networks are kept together: a change to the stack is checked against the condition in section 3.
- A changed seed needs a new image.
- Phase B needs a bigger server (changed 2027-01-01: see the status note in section 8). Even then a new question gets a draft that the visitor must check (README): the demo must not promise more. In the measured runs the Light model answered only 4 of 12 easy `shop` questions correctly.

## 11. What needed the owner's approval (answered 2027-01-01)

**Answered.** The owner approved to: phase A now (no model on the server; the model after a bigger server), the Ollama container already on the server left untouched, a public image on Docker Hub, and the recommended host name. The options are kept below as they were put to him.

**1. The model and the memory (business call)**

| Option | Impact |
|---|---|
| **a. Phase A now, model after a bigger server (recommended, chosen)** | fits today, no cost, safe for the rest of the server, can be removed in one call. New questions come only in phase B |
| b. Model on today's server, over the rule | answers sooner; far over the hosting rule; real risk to the server's other workloads; about 6 to 13 seconds per answer (estimate) |
| c. Bigger server first, release everything at once | monthly cost (price not checked); nothing public until then |
| d. No hosted demo | no risk, no demo |

**2. New things on the server and outside**

| Item | Phase | Recommendation |
|---|---|---|
| Our app image, published as a public image on Docker Hub (the deployment rules' way; size not measured) | A | yes, after the secret scan |
| The `postgres` image, if the server does not already have that version | A | yes |
| The model file `qwen2.5-coder:1.5b`, 986 MB | B | yes, when B starts |
| The `ollama/ollama` image | B | nothing new, already on the server |

**3. The limit of the Ollama container already on the server**

| Option | Impact |
|---|---|
| **Leave it as it is (recommended, chosen)** | no risk to the apps that use it |
| Use it: raise its limit, restart, network join | short stop of those apps; the risks of section 2 |

**4. The public host name**

| Option | Impact |
|---|---|
| **A short name (recommended, chosen)**: the demo's public host name (the `PublicHost` setting) | short, one new DNS A record, removable |
| A longer name that says it is a demo | says it is a demo; same work |
