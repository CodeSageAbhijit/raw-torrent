# UPDATE.md — RawTorrent Release & Update Runbook

Step-by-step checklist to commit changes, bump versions, build every platform, and publish a new GitHub Release so **Android**, **macOS**, **Windows**, and the **website** all update automatically.

> **Important:** Pushing commits to `release` or `main` does **not** trigger in-app updates. All apps check:
> `https://api.github.com/repos/CodeSageAbhijit/raw-torrent/releases/latest`
> You must bump the version **and** publish a GitHub Release tagged `vX.Y.Z` marked as **Latest**.

---

## Branch Rules

| Branch | Role |
|---|---|
| **`release`** | Primary working & release branch. Make and commit changes here first. |
| **`main`** | Default branch on GitHub. Always fast-forward `main` to `release` after pushing so `README.md`, `.github/ISSUE_TEMPLATE/`, and CI stay in sync. |

---

## Step 1 — Bump Version Across All 7 Files

Replace `X.Y.Z` (e.g. `0.2.6`) and increment the Android build number `+N` (e.g. `+8`):

| File | What to update |
|---|---|
| `app_desktop/Cargo.toml` | `version = "X.Y.Z"` *(source of truth for Desktop CI)* |
| `rust_core/Cargo.toml` | `version = "X.Y.Z"` |
| `app_flutter/pubspec.yaml` | `version: X.Y.Z+N` |
| `scripts/package_macos_app.sh` | Both `CFBundleVersion` and `CFBundleShortVersionString` → `<string>X.Y.Z</string>` |
| `app_flutter/lib/main.dart` | Both fallback `'X.Y.Z'` strings (`_version = 'X.Y.Z'` and `?? 'X.Y.Z'`) |
| `app_flutter/lib/updater.dart` | `static const currentVersion = 'X.Y.Z';` |
| `website/src/data/release.js` | `export const APP_VERSION = 'vX.Y.Z';` *(offline fallback; live site auto-fetches GitHub)* |

---

## Step 2 — Run Checks & Build Platforms

### A. Android ARM64 APK (required locally — CI builds Desktop only)
```bash
cd /Users/abhi/Projects/raw-torrent

# 1. Cross-compile native Rust engine for arm64-v8a
bash scripts/build_android_rust.sh dist/android/jniLibs

# 2. Copy freshly built .so (NEVER copy into app_flutter/android/app/src/main/jniLibs/ — causes duplicate error)
mkdir -p dist/android/jniLibs/arm64-v8a
cp rust_core/dist/android/jniLibs/arm64-v8a/librawtorrent_core.so \
   dist/android/jniLibs/arm64-v8a/librawtorrent_core.so
rm -f app_flutter/android/app/src/main/jniLibs/arm64-v8a/librawtorrent_core.so

# 3. Run Flutter tests and build release APK
cd app_flutter
flutter test
flutter build apk --release --target-platform android-arm64

# 4. Stage APK + SHA-256 checksum
mkdir -p ../dist/android
cp build/app/outputs/flutter-apk/app-release.apk ../dist/android/rawtorrent-android-arm64.apk
(cd ../dist/android && shasum -a 256 rawtorrent-android-arm64.apk > android-sha256.txt)
cd ..
```

### B. macOS ARM64 DMG (optional locally — CI also builds & attaches it)
```bash
cd /Users/abhi/Projects/raw-torrent/app_desktop
cargo test --quiet
cargo build --release

cd /Users/abhi/Projects/raw-torrent
bash scripts/package_macos_app.sh
rm -f dist/macos/RawTorrent-macOS-arm64.dmg dist/macos/macos-sha256.txt
hdiutil create -volname "RawTorrent" -srcfolder dist/macos/RawTorrent.app -ov -format UDZO dist/macos/RawTorrent-macOS-arm64.dmg
(cd dist/macos && shasum -a 256 RawTorrent-macOS-arm64.dmg > macos-sha256.txt)
```

> **Note:** Always run `cargo build --release` **before** `scripts/package_macos_app.sh`. The script skips rebuilding if an older release binary already exists.

### C. Windows x64 EXE (automated by GitHub Actions)
- Handled automatically by `.github/workflows/build_windows.yml` when you push to `release` / `main`.
- The workflow reads `version` directly from `app_desktop/Cargo.toml` and attaches:
  - `rawtorrent-desktop-windows-x64.exe`
  - `windows-sha256.txt`
  - `RawTorrent-macOS-arm64.dmg`
  - `macos-sha256.txt`

### D. Website verification (optional quick check)
```bash
cd /Users/abhi/Projects/raw-torrent/website
npm run build
```
*(Vercel auto-deploys on push, and `website/src/data/useLatestRelease.js` automatically syncs the version badge, asset sizes, and download URLs from GitHub's `releases/latest` API.)*

---

## Step 3 — Commit & Push (`release` → `main`)

```bash
cd /Users/abhi/Projects/raw-torrent
git checkout release
git status

git add app_desktop/Cargo.toml rust_core/Cargo.toml \
        app_flutter/pubspec.yaml scripts/package_macos_app.sh \
        app_flutter/lib/main.dart app_flutter/lib/updater.dart \
        website/src/data/release.js
# Add any other changed source files (+ Cargo.lock if modified by Cargo)

git commit -m "release: vX.Y.Z <short summary>"
git push origin release

# Fast-forward main to match release
git checkout main
git merge --ff-only release
git push origin main
git checkout release
```

---

## Step 4 — Publish the GitHub Release (`vX.Y.Z`)

Create the release marked **Latest** (if CI hasn't created `vX.Y.Z` yet), or upload with `--clobber` if CI already created it:

```bash
VERSION="X.Y.Z"
cd /Users/abhi/Projects/raw-torrent

if gh release view "v${VERSION}" >/dev/null 2>&1; then
  gh release upload "v${VERSION}" \
    dist/android/rawtorrent-android-arm64.apk \
    dist/android/android-sha256.txt \
    --clobber
  gh release edit "v${VERSION}" --latest
else
  gh release create "v${VERSION}" \
    dist/android/rawtorrent-android-arm64.apk \
    dist/android/android-sha256.txt \
    --target release \
    --title "RawTorrent v${VERSION}" \
    --latest \
    --notes "RawTorrent v${VERSION} — <highlights>"
fi
```

*(If you also built the macOS DMG locally, include `dist/macos/RawTorrent-macOS-arm64.dmg` and `dist/macos/macos-sha256.txt` in the command above.)*

---

## Step 5 — Verify Everything Is Live

1. **Check GitHub `releases/latest`** (wait ~60s for GitHub's API cache if just updated):
   ```bash
   curl -s -H "Cache-Control: no-cache" \
     https://api.github.com/repos/CodeSageAbhijit/raw-torrent/releases/latest \
     | python3 -c "import sys,json; d=json.load(sys.stdin); print(d.get('tag_name'), [a['name'] for a in d.get('assets',[])])"
   ```
   Confirm all **6 assets** appear once CI finishes (~13 min):
   - `rawtorrent-android-arm64.apk` + `android-sha256.txt`
   - `RawTorrent-macOS-arm64.dmg` + `macos-sha256.txt`
   - `rawtorrent-desktop-windows-x64.exe` + `windows-sha256.txt`

2. **Check CI runs:**
   ```bash
   gh run list --limit 4
   ```

3. **Test in-app updates:**
   - **Android:** open previous version → **Settings → Check for Updates** → confirm animated update sheet installs `vX.Y.Z`.
   - **macOS:** open previous version → **Settings → Check for Updates** (or relaunch) → confirm `Update vX.Y.Z is available`.
   - **Website:** open `https://apps.abhijit-kad.dev/rawtorrent` → confirm version badge and download sizes auto-updated to `vX.Y.Z`.

---

## Common Gotchas

- **Duplicate `librawtorrent_core.so` Gradle error:** only keep the `.so` in `dist/android/jniLibs/arm64-v8a/` (not inside `app_flutter/android/app/src/main/jniLibs/`).
- **`package_macos_app.sh` packaged an old binary:** always run `cargo build --release` inside `app_desktop/` before running `scripts/package_macos_app.sh`.
- **Apps say "already on latest version":** verify `gh release list` shows `vX.Y.Z` tagged **`Latest`**, and wait 60 seconds for GitHub's `releases/latest` cache to expire.
- **GitHub issue templates look blank:** `.github/ISSUE_TEMPLATE/` is only read from the default branch (`main`). Always fast-forward `main` to `release` in Step 3.
