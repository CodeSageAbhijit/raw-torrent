# Deploying `rawtorrent.abhijeet-kad.dev` (Namecheap + Vercel)

This site is built as a standalone Vite + React + Three.js app (`website/`) sharing the exact same stack as `abhijeet-kad.dev`.

## 1. Deploy `website/` on Vercel
1. Push your `release` branch to GitHub (`CodeSageAbhijit/raw-torrent`).
2. Open **Vercel → Add New Project → Import `raw-torrent`**.
3. Configure:
   - **Production Branch:** `release`
   - **Framework Preset:** `Vite`
   - **Root Directory:** `website`
   - **Build Command:** `npm run build`
   - **Output Directory:** `dist`
4. Click **Deploy**.

## 2. Attach Your Subdomain in Vercel
1. In your Vercel project go to **Settings → Domains**.
2. Add `rawtorrent.abhijeet-kad.dev` (or `get.abhijeet-kad.dev` / `downloads.abhijeet-kad.dev`).
3. Vercel will show a **CNAME** target (usually `cname.vercel-dns.com`).

## 3. Add the DNS Record in Namecheap
1. Log in to **Namecheap → Domain List → Manage** (`abhijeet-kad.dev`) → **Advanced DNS**.
2. Under **Host Records**, click **Add New Record**:
   - **Type:** `CNAME Record`
   - **Host:** `rawtorrent` *(just the subdomain prefix — Namecheap appends `.abhijeet-kad.dev` automatically)*
   - **Value:** `cname.vercel-dns.com.` *(use the exact value Vercel shows you)*
   - **TTL:** `Automatic`
3. Save. DNS propagates in ~2–15 minutes and Vercel issues the SSL certificate automatically.

## 4. Drop In Real Screenshots & Screen Recordings
Place your real captures inside `website/public/media/` using these filenames and they automatically replace the interactive previews:
- `android-home.png`
- `android-reels.png`
- `macos-live.png`
- `macos-learn.png`
- `demo-walkthrough.mp4`
- `demo-speed.mp4`

## 5. Plug Into Your Main Portfolio (`abhijeet-kad.dev`)
Simply link your RawTorrent project card in `../abhijeet-kad.dev/src/constants/index.js` to:
```js
live_url: 'https://rawtorrent.abhijeet-kad.dev',
```
(Or copy `website/src/components/*` directly into `../abhijeet-kad.dev` if you prefer a single-domain `/rawtorrent` route.)
