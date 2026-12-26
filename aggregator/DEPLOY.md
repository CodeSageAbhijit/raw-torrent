# Deploying the RawTorrent Aggregator (free tier)

The aggregator has **two ways to run**, so you are never blocked on a server:

- **In-process (default, $0, no server):** the apps call `rawtorrent_aggregator::client::search`
  directly. This already works — GPUI and Flutter both ship this path. Use it during the test
  phase; no deployment needed.
- **HTTP service (optional, scale path):** run the axum server below when you want centralized
  caching, one shared IP for all users, and parser fixes without app releases.

Everything here is free. Pick the option that fits your effort tolerance.

---

## Your provider — Hostless (hostless.cloud)

Hostless is a Heroku-style PaaS ("free tier that never sleeps", no credit card). The repo already
ships the two files it needs: [`hostless.yaml`](../hostless.yaml) at the repo root (Docker build,
`aggregator/` as build context, 1 warm replica, `/healthz` health check) and
[`aggregator/Dockerfile`](Dockerfile) (multi-stage Rust build, binds `$PORT`, which Hostless
injects).

### One-time setup

```bash
# 1. Install the Hostless CLI (macOS/Linux; alias `hls`)
curl -fsSL https://hostless.cloud/install.sh | bash

# 2. Log in (opens browser OAuth)
hostless auth login

# 3. Commit & push the aggregator work — `create app` builds from a commit on origin
git add aggregator hostless.yaml website/public/mirrors.json app_desktop app_flutter
git commit -m "feat: multi-source torrent aggregator (hostless-ready)"
git push origin release
```

### Deploy

```bash
# From the repo root (raw-torrent/):
hostless create app rawtorrent-aggregator --wait   # creates the app + first deploy, streams build logs
hostless env set RAWTORRENT_MIRROR_MANIFEST_URL=https://rawtorrent.abhijeet-kad.dev/mirrors.json
```

`create app` reads `hostless.yaml`, builds `aggregator/Dockerfile` with `aggregator/` as the build
context, and keeps one replica warm (free plan: 0.3 vCPU / 512 MB — set in the yaml).

### Verify & operate

```bash
curl https://<your-app-url>/healthz                      # → 200 OK
curl "https://<your-app-url>/api/v1/all/search?query=ubuntu&limit=10&language=hindi"
hostless logs -f            # follow runtime logs
hostless deploy list        # deployment history
hostless deploy rollback <id> --wait   # roll back a bad deploy
hostless domains add        # optional custom domain
```

Future deploys are just `git push` + `hostless deploy --wait` (or dashboard auto-deploy if
enabled). Without git, `hostless deploy --from-directory aggregator` packs the folder and builds
it in one shot (note: `hostless.yaml` is ignored for that mode, so the Docker defaults apply).

---

## Option A — Google Cloud Run (recommended: truly free, scale-to-zero)

Free tier: **2M requests/month**, 1 vCPU / 512 MiB, scales to zero when idle (you pay nothing
between requests). Rust binaries cold-start in ~1–3 s, and the TTL cache makes repeat queries
instant.

```bash
# one-time
gcloud auth login
gcloud projects create rawtorrent-aggregator --name="RawTorrent Aggregator"
gcloud config set project rawtorrent-aggregator
gcloud services run enable run.cloudbuild.googleapis.com

# deploy straight from the Dockerfile (Cloud Build builds it for you)
cd aggregator
gcloud run deploy rawtorrent-aggregator \
  --source . \
  --region us-central1 \
  --allow-unauthenticated \
  --memory 512Mi \
  --cpu 1 \
  --min-instances 0 \
  --max-instances 1 \
  --set-env-vars "RAWTORRENT_MIRROR_MANIFEST_URL=https://rawtorrent.abhijeet-kad.dev/mirrors.json"
```

You get a URL like `https://rawtorrent-aggregator-xxxx.uc.r.appspot.com`. Cloud Run sets `PORT`
automatically and the server already reads `$PORT`.

> Note: a GCP account needs a card for identity verification, but you are not charged within the
> free tier. Set a billing budget alert to be safe.

---

## Option B — Render (easiest, but sleeps when idle)

Free Web Service: 750 hours/month. **Spins down after 15 min idle**, so the first request after a
quiet period has a ~10–30 s cold start (Docker pull + boot). Fine for low-traffic testing.

1. Push the repo to GitHub (it's already a git repo).
2. Render → **New** → **Web Service** → connect the repo.
3. Settings:
   - **Environment:** Docker
   - **Dockerfile path:** `aggregator/Dockerfile`
   - **Instance type:** Free
   - **Env var:** `RAWTORRENT_MIRROR_MANIFEST_URL = https://rawtorrent.abhijeet-kad.dev/mirrors.json`
4. Deploy. Render injects `$PORT`; the server binds to it.

---

## Option C — Oracle Cloud "Always Free" (24/7 free VM, no spin-down)

Best if you want the aggregator **always warm** (no cold starts) at $0. Always Free tier includes
up to 4 ARM VMs (24/7). Needs a card for verification but no charges on Always Free resources.

```bash
# on the Oracle VM (Ubuntu/Amazon Linux), after installing Docker:
git clone <your-repo> && cd raw-torrent/aggregator
docker build -t rawtorrent-aggregator .
docker run -d --restart unless-stopped -p 3000:3000 \
  -e RAWTORRENT_MIRROR_MANIFEST_URL=https://rawtorrent.abhijeet-kad.dev/mirrors.json \
  --name aggregator rawtorrent-aggregator
```

Put it behind a free reverse proxy (Caddy/Nginx) or use the VM's public IP + a free DNS record.

---

## Option D — Koyeb (free web service, scale-to-zero)

Koyeb's free tier gives one small web service. Connect the GitHub repo, set the build method to
**Docker** (path `aggregator/Dockerfile`), add the env var, deploy. Scale-to-zero like Cloud Run.

---

## After deploying: point the apps at the service

The in-process path is the default. To use the hosted service instead, call
`rawtorrent_aggregator::client::search_via_service(<your-url>, query, opts)` from the app, or keep
the in-process path and let the service warm a shared cache. The response shape is identical
(`UnifiedTorrent` JSON), so no UI changes are needed.

## Mirror manifest (domain-churn resilience)

`website/public/mirrors.json` is served free from your existing site at
`https://rawtorrent.abhijeet-kad.dev/mirrors.json`. When a torrent site changes domains, edit that
file and redeploy the website (or push to any static host and set
`RAWTORRENT_MIRROR_MANIFEST_URL`). The aggregator fetches it in the background and falls back to
compiled-in defaults if unreachable — so a stale manifest never breaks search.

## Performance notes

- **Cold search** (first query for a term): ~2–6 s depending on how many sources respond. Sources
  run in parallel with a 5 s per-request budget; slow sources degrade gracefully and the rest still
  contribute results.
- **Warm search** (repeat/typo): ~1 ms from the in-process/server TTL cache (15 min client, 30 min
  server).
- **Stale-while-revalidate** (server): repeat queries after cache expiry return instantly from stale
  cache while a background task refreshes it — the user never waits on a slow fan-out twice.
- **Loading UX**: both apps show a spinner/`Searching…` indicator during cold searches, so the wait
  is visible but the internal fan-out/fallback is hidden from the user.