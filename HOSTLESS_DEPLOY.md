# Hostless Deploy Runbook (agent-actionable)

Deploy the `aggregator/` Rust service to hostless.cloud. An AI agent can execute this end-to-end.

## Context
- Repo: `CodeSageAbhijit/raw-torrent`, branch `release` (already pushed, commit `0f6e978`).
- Platform config: `hostless.yaml` (repo root) — Docker build via `aggregator/Dockerfile`, build context `aggregator/`, 1 warm replica, `/healthz` health check, sizing 0.1 vCPU / 128 MB runtime + 0.1 / 256 MB build (fits Free plan 0.3 vCPU / 512 MB).
- Hostless CLI: installed at `~/.local/bin/hostless` (alias `hls`). User is authenticated via browser OAuth (credentials: `~/.config/hostless/credentials.json`).
- Project: "My Project", id `6b2f7b39cfa9d5ec62c7ae90`.
- App to create: `rawtorrent-aggregator`.

## Steps
```bash
cd /Users/abhi/Projects/raw-torrent

# 1. If any config/code changed: commit + push first (create app builds from origin).
git add -A && git commit -m "chore: <change>" && git push origin release

# 2. Create + deploy (streams build logs; Rust Docker build takes ~5-15 min):
~/.local/bin/hostless create app rawtorrent-aggregator --wait
# If the app already exists, redeploy instead:
~/.local/bin/hostless deploy --app rawtorrent-aggregator --wait

# 3. Set env:
~/.local/bin/hostless env set RAWTORRENT_MIRROR_MANIFEST_URL=https://rawtorrent.abhijeet-kad.dev/mirrors.json --app rawtorrent-aggregator

# 4. Verify (replace <url> with the printed app URL):
curl https://<url>/healthz                                    # expect 200
curl "https://<url>/api/v1/all/search?query=ubuntu&limit=5"    # expect JSON with data[]
~/.local/bin/hostless logs -f --app rawtorrent-aggregator      # if anything looks off
```

## Known blocker (as of 2026-12-26)
`create app` fails with: **"Your resources don't fit Free. Delete or resize some, or move to Lite ($5/mo)."**
Ruled out: project is empty (no apps/sites/workers/cron/db); four sizing configs all within Free-plan caps failed identically. Suspect account/plan activation state — user is checking the dashboard (plan page, quota, UI "Create app" error detail).

- If the user says the plan is fixed → rerun step 2.
- If still blocked → options: Hostless Lite ($5/mo), their Discord (discord.gg/z8nKdZB6g3), or another free host — see `aggregator/DEPLOY.md` (Cloud Run / Render / Koyeb / Oracle). The apps work **without** any server (in-process aggregator path), so deployment is optional for the test phase.