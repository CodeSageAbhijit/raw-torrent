#!/usr/bin/env bash
set -euo pipefail

# Build rawtorrent_core for Android (arm64-v8a primary + armeabi-v7a + x86_64)
# Uses Android NDK installed at ~/Library/Android/sdk/ndk/28.2.13676358 by default.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
RUST_DIR="$ROOT_DIR/rust_core"
OUT_DIR="${1:-$ROOT_DIR/dist/android/jniLibs}"

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/28.2.13676358}"

if ! command -v cargo >/dev/null 2>&1; then
  echo "Error: cargo not found. Install Rust first: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
  exit 1
fi

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "Installing cargo-ndk..."
  cargo install cargo-ndk
fi

echo "Building rawtorrent_core with NDK: $ANDROID_NDK_HOME"
mkdir -p "$OUT_DIR"

cd "$RUST_DIR"
cargo ndk \
  -t arm64-v8a \
  --platform 24 \
  -o "$OUT_DIR" \
  build --lib --release \
  --no-default-features \
  --features "foss-unrestricted"

echo "Done. Android libraries written to: $OUT_DIR"
