# Hosted demo, phase A

The app and a sample PostgreSQL behind a TLS proxy (Traefik), no model. Design: [ADR 0005](../docs/adr/0005-hosted-demo.md).
`compose.phase-a.yml` is the text sent to the server, at most 8192 characters (5,929 now). Variable names:
`env.prod.example`. The server needs Docker Engine 28 or later and Compose 2.26 or later.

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
compose text, so it travels in the image. A changed seed needs a new image.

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

## Not yet proven

Tried on a local Docker (Engine 29) with a local proxy, not on a server:

- The server's proxy reaching `relay` over the internal `edge` network, and the routers, limits and certificate there.
- The networks without a host address on the server's Docker. An Engine older than 28 ignores the option without an
  error, so check the version before the deploy and condition 6 after it.
- The http to https redirect.
