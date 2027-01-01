# Hosted demo

The app and a sample PostgreSQL behind a TLS proxy (Traefik). Design: [ADR 0005](../docs/adr/0005-hosted-demo.md).
Phase A has no model; phase B adds a small one in an engine container of the demo's own ([below](#phase-b-the-model)).
The text sent to the server is one compose file, at most 8192 characters:

| File | What | Characters |
|---|---|---|
| `compose.phase-a.yml` | the demo without a model | 5,929 |
| `compose.phase-b-model.yml` | one-time project that downloads the model file | 3,684 |
| `compose.phase-b.yml` | the demo with the model | 7,498 |

Variable names: `env.prod.example` (phase B adds none; the one-time project needs no env values at all). The server needs Docker Engine 28 or later and Compose 2.26 or
later.

## Services

| Service | What | Limit |
|---|---|---|
| `seed` | app image, runs once: copies the seed in the image to the volume | 32 MB, 0.25 CPU, 16 processes |
| `db` | PostgreSQL 16, user 999, data in memory, loads the seed at each start | 256 MB, 0.5 CPU, 100 processes |
| `app` | user 10001, read-only root, health `GET /health/ready` | 256 MB, 0.5 CPU, 200 processes |
| `relay` | Traefik as a plain TCP forwarder to `app:5080`, user 65534 | 64 MB, 0.25 CPU, 64 processes |

## Networks

| Network | Members | What it allows |
|---|---|---|
| `edge` | relay, the server's proxy | internal: no route out |
| `front` | relay, app | internal, and no host address on the bridge |
| `backend` | app, db | internal, and no host address on the bridge |
| `model` (phase B) | app, engine | internal, and no host address on the bridge |

The app has no route to the internet, to the host or to metadata addresses. It needs none in phase A. An internal
network alone still lets a container reach the host through the bridge's own address, so the app is only on
networks without one, and the server's proxy therefore cannot reach it: `relay` does. It forwards bytes as they are,
so the proxy's `X-Forwarded-For` arrives unchanged. The app takes the last entry of that header: the server's proxy
must stay the only thing in front, and must keep its default of not trusting forwarded headers sent by clients.

## Request limits at the proxy

| Route | Limit |
|---|---|
| `/api/auth` | body at most 16 KB; 30 requests a minute per address, burst 15 |
| everything else | body at most 1.25 MB (the app's largest public-mode limit is 1 MB) |

The app has its own, tighter limits per route. These are a second layer.

## Data

One volume, two parts, mounted by subpath: `app` sees only `/data/app` (mode 0700), `db` sees only `/data/seed`,
read-only. Only the one-shot `seed` service sees both. The server takes no bind mounts and the seed is kept out of the
compose text, so it travels in the image. A changed seed needs a new image. Phase B adds a third part, `ollama`, for
the model file: only `engine` (read-only) and the one-time project use it, and `app` and `db` do not see it.

PostgreSQL temporary files go to their own memory area of 48 MB, apart from the 160 MB data area (`pg_default`'s
`pgsql_tmp` is a link to it). A statement that fills it fails; the data area is not touched. Both areas count
against the 256 MB of the container. The server options in the compose keep one statement well below these sizes.

## When `db` is unhealthy

Compose restarts a container only when it exits. After the first successful check, 6 failed checks in a row (about one
minute) make the health check stop PostgreSQL; the restart policy starts it again with empty memory areas and the seed
is loaded anew. The sample data is rebuilt; accounts and history are in `app`'s part of the volume. If `db` stays
unhealthy, restart the project by hand (no data of value is in `db`). A first start that never gets healthy is not
restarted: read its log.

## Build

Build from a clean export of a commit, never from the working tree, and remove the export afterwards:

```
rev=$(git rev-parse --short=8 HEAD); out=$(mktemp -d)
git archive HEAD | tar -x -C "$out"
docker buildx build --platform linux/amd64 --provenance=false --sbom=false \
  --build-arg REVISION=$rev -t OWNER/db-schema-chat:0.1.0-$rev --load "$out"
```

The base images are pinned by digest and the crates by `Cargo.lock`. The compiler packages that the build stage
installs with `apt-get` are not pinned; none of them is copied into the final image. The build needs about 4 GB of
free space in Docker when nothing is cached.

Scan before pushing, with a scanner that is installed (for example `docker scout cves --only-severity critical,high`).
Record the scan result outside the repository; do not push with an unfixed critical finding in the app's own layers.

## First deploy

1. Make the secrets on the deploying machine, into `.env.prod` at the project root (gitignored). Nothing is printed;
   `set -C` refuses to overwrite an existing file.

   ```
   umask 077; set -C
   { echo "APP_MASTER_KEY=$(openssl rand -base64 32)"
     echo "DEMO_PG_PASSWORD=$(openssl rand -hex 24)"
     echo "DEMO_RO_PASSWORD=$(openssl rand -hex 24)"
     echo "OwnerPassword=$(openssl rand -base64 24)"; } > .env.prod
   ```

2. Add `PUBLIC_HOST`, `APP_IMAGE` (`name:tag@sha256:digest` of the pushed image) and `OwnerEmail`. `OwnerEmail` must
   be an address that appears nowhere in this repository or its history.
3. Refuse an image without a digest. Do not deploy if this prints anything:

   ```
   grep -qE '^APP_IMAGE=[^@[:space:]]+@sha256:[0-9a-f]{64}$' .env.prod || echo "REFUSED: APP_IMAGE has no digest"
   ```

4. Send the compose text and the env text. Wait until `db`, `app` and `relay` are healthy and `seed` has exited with 0.
5. Sign in as the owner once over https.
6. Right away, send the env text again with both owner values blank. This prints the text with them blank; keep the
   copy outside the repository:

   ```
   sed -E 's/^(OwnerEmail|OwnerPassword)=.*/\1=/' .env.prod
   ```

   Proof: read the project's env back from the server; `grep -cE '^Owner(Email|Password)=.'` on it prints 0, the
   `app` container was created again, and the owner can still sign in. The values stay only in `.env.prod`, for the
   owner. With an empty volume and blank values the app does not start: set them again for that one start.

## Before the address is public

All must be true, each with its evidence.

- [ ] 1. The deployed image limits request bodies per route, tried against the built container.
- [ ] 2. The owner's email appears nowhere in the repository or its history; the owner password is random, 20
  characters or more; `OwnerEmail` and `OwnerPassword` were removed from the server env after the first start.
- [ ] 3. `DEMO_PG_PASSWORD`, `DEMO_RO_PASSWORD` and `APP_MASTER_KEY` are random and new for this server.
- [ ] 4. Sample data only. No real database is ever connected. The owner saves no connection but the sample one.
- [ ] 5. Accounts are for invited people only, and are turned off when their use of the demo ends.
- [ ] 6. The app container reaches no internet, host or metadata address, tested from inside on the server.
- [ ] 7. The request limit on `/api/auth` answers 429 on the server, and plain http is redirected to https or not served.
- [ ] 8. `PUBLIC_HOST` is set, `AllowRegistration` is not, no port is published, the image is given by digest and was
  built from a clean export.
- [ ] 9. Someone watches disk use and container health, and the stack can be removed in one step.
- [ ] 10. Visitors are told: demo, sample data, type nothing private, and what is kept.

## Rollback

Before each deploy, save the project's current compose text and env text.

- First deploy: delete the project on the server. The volume `dbchat-data` then holds only accounts and history of
  the demo and may be removed with it. Remove the DNS record if it was made for this.
- Later deploys: send the saved compose and env text again (the earlier `APP_IMAGE` digest). Keep `APP_MASTER_KEY`.

## Phase B: the model

Adds the service `engine` (Ollama, pinned by digest) with the model `qwen2.5-coder:1.5b`. The
app gets `EngineHost=engine` (port 11434). `engine` shares the network `model` with the app and with nothing else, so it and
the sample database cannot reach each other; it has no published port. The app does not wait for it: without a working
engine the demo runs as in phase A, and a new question says that the model is not available. `engine` is started after
the rest, so a start that fails outright does not hold the others back. For an engine on
another host the app downloads nothing and offers only the Light model.

| Service | Limit | Notes |
|---|---|---|
| `engine` | 1900 MB, 1 CPU (low weight), 128 processes | user 10002, model store read-only, first to be stopped when memory runs short |

| Engine setting | Value |
|---|---|
| Models loaded, requests at a time | 1 and 1, at most 4 waiting |
| Model unloaded when idle | after 5 minutes (the app's own setting wins, see below) |
| Context size | 8192 |
| Cloud features | off (`OLLAMA_NO_CLOUD`) |
| Cache of earlier prompts (`LLAMA_ARG_CACHE_RAM`) | off: with it on, a few different long questions used up the memory |

### Order

1. Build and push the app image that knows `EngineHost`, put its digest in `APP_IMAGE`, and deploy
   `compose.phase-a.yml` with it. Check that the demo works as before.
2. Read the server's memory and disk. The limits of phase B must fit beside what is already running, and the model file
   needs about 1 GB of disk. Do not go on if the deploy tool's memory check fails.
3. Deploy `compose.phase-b-model.yml` as a project of its own, `dbchat-model`, with no env values: it needs none.
   `fetch` may use up to 1 GB of memory while the engine is not yet running. It makes the folder `ollama` in the
   volume and downloads the model (986 MB, at most 30 minutes). `fetch` exits with 0 only when the stored model is the
   tested version: the full digest of its manifest, and every file matching its own checksum. Run again, it finds the
   model and downloads nothing. **Do not go on until `fetch` has exited with 0**; then remove the project (the volume
   stays), and only then start step 4. When it says that the stored model is not the tested version, it leaves the files
   where they are: do not deploy step 4, and have the folder `ollama` of the volume emptied before another try.
4. Deploy `compose.phase-b.yml` as the demo's project, with the same env text. Wait until `engine` is healthy.
5. Sign in as the owner. In AI setup choose the Light model. In Settings, Advanced, set **Processor threads** to 1 and
   **Keep the model loaded** to `5m`, and leave **Context size** at 8192. These are saved in the app; no setting of the
   compose sets them. A larger context does not fit the memory limit.

### Check

Right after the deploy:

- `engine` is healthy, was not restarted, and has no out-of-memory stop after several different questions.
- A new question gets an answer. Note how long the first and the later ones take.
- `engine` reaches nothing outside, and it and `db` cannot reach each other.
- A few idle minutes after the last question the memory of `engine` is low again.
- Saved questions still work, also while a question is being answered.

### When an answer takes too long

The demo gives the model at most 120 seconds. After that a visitor reads "The AI did not finish in time. Ask a shorter
question, or try again later." and the owner reads which limit was passed. A question may be 2,000 characters; with the
sample schema the longest one tried took about 22 seconds locally. The first question after an idle time also loads the
model. If ordinary questions pass the limit on the server, keep the model loaded longer (up to 30 minutes); if that is
not enough, go back to phase A.

### Back to phase A

Deploy `compose.phase-a.yml` again with the same env text, then check that no `engine` container is left: Compose
keeps a container of a service that is no longer in the file unless orphans are removed. Accounts,
history and saved questions are kept. The model file stays in the volume, unused.

If an `engine` container is still there: send `compose.phase-b.yml` again, delete the project (the volume must stay,
check that the server's delete keeps it), then send `compose.phase-a.yml`. This order was tried locally.

## Not yet proven

Phase B was first tried on a local Docker on ARM, then deployed on 2027-01-01. On the server the model download worked
and new questions were answered over https. Still to be seen there:

- the memory of `engine`;
- a long question against the time limit;
- that `engine` reaches nothing outside, and that it and `db` cannot reach each other;
- what a return to phase A does with the `engine` container.

Phase A was tried on a local Docker (Engine 29) with a local proxy before its deploy. That trial could not show the
following; on the server, answers over https and the redirect have since been seen:

- The server's proxy reaching `relay` over the internal `edge` network, and the routers, limits and certificate there.
- The networks without a host address on the server's Docker. An Engine older than 28 ignores the option without an
  error, so check the version before the deploy and condition 6 after it.
- The http to https redirect.
