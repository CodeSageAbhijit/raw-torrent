---
name: flutter-rust-bridge
description: Configure, generate, and maintain zero-copy `flutter_rust_bridge` v2 bindings between `rust_core` and `app_flutter`, including Android `cargo-ndk` and iOS `.xcframework` build pipelines.
---

# Flutter Rust Bridge v2 Skill

Use this skill when adding/changing Dart ↔ Rust APIs, streaming telemetry, or editing Android/iOS native build scripts.

## Boundary Design Rules
1. **Minimize FFI crossings:** Expose coarse-grained commands and throttled snapshot streams (2–4 Hz foreground, 0.5–1 Hz background/Turbo). Never emit per-block or per-packet events to Dart.
2. **Use Zero-Copy for byte buffers:**
   - Enable `features = ["zero-copy"]` on `flutter_rust_bridge = "2"` in `rust_core/Cargo.toml`.
   - Pass packed piece bitfields and raw `.torrent` payloads using `ZeroCopyBuffer<Vec<u8>>` (`external typed data` via `Dart_PostCObject` on native targets).
   - Example: 50,000 pieces = **6.25 KB** packed bitfield vs. ~5 MB of JSON objects.
3. **Never block the Flutter UI isolate:**
   - All engine, disk, DB, and parse calls must be `async` (dispatched onto Tokio / FRB thread pool).
   - Use sync calls only for trivial in-memory getters (<100 µs).
4. **Keep opaque handles on the Rust heap:** Store `SessionHandle` / engine state inside Rust (`Arc<EngineCoordinator>`); pass lightweight `SessionId` strings/u64s across FFI.

## Codegen Workflow
From `app_flutter/`:
```bash
flutter_rust_bridge_codegen generate
```
- Never hand-edit generated files under `app_flutter/lib/src/rust/`.
- Keep public FRB API structs flat and serializable in `rust_core/src/api/`.

## Android Build (`cargo-ndk`)
Prerequisites:
```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
```
Build `.so` slices into Flutter JNI directory (from `rust_core/`):
```bash
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --platform 24 --release \
  output -d ../app_flutter/android/app/src/main/jniLibs
```
- Ensure `ANDROID_HOME` and `ANDROID_NDK_HOME` are pinned cleanly so `ring`'s C/asm build picks up the right `clang`/`ar`.
- Hook Gradle `preBuild` to invoke the build script only when Rust sources change (avoid slow no-op rebuilds in dev).

## iOS Build (`.xcframework`)
Prerequisites:
```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
```
Build static libs, `lipo` simulator slices, and bundle with `xcodebuild -create-xcframework` into `app_flutter/ios/Frameworks/rust_core.xcframework`.
- **Prevent dead-code stripping:** Export a dummy `pub extern "C" fn enforce_binding() {}` in Rust and reference it from a Swift file (`EnforceBinding.swift`) so Xcode doesn't strip FRB C symbols.
- In `*.podspec`, set:
  ```ruby
  s.vendored_frameworks = 'Frameworks/rust_core.xcframework'
  s.pod_target_xcconfig = {
    'DEFINES_MODULE' => 'YES',
    'EXCLUDED_ARCHS[sdk=iphonesimulator*]' => 'i386'
  }
  ```

## Initialization Check
In `app_flutter/lib/main.dart`:
```dart
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  runApp(const RawTorrentApp());
}
```
Verify both Android and iOS builds compile in release mode and check final APK/IPA size budgets (<30 MB arm64 target).
