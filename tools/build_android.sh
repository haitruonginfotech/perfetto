#!/usr/bin/env bash
# Build APK RetroKit (Linux/macOS/WSL).
# Cần: Rust + rustup target aarch64-linux-android armv7-linux-androideabi, cargo-ndk,
#      Android SDK + NDK (ANDROID_NDK_HOME), Flutter.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [ -f "$ROOT/.env" ]; then python3 "$ROOT/tools/gen_sources.py" "$ROOT/.env"; fi

cd "$ROOT/core"
cargo ndk -t arm64-v8a -t armeabi-v7a --platform 26 \
  -o "$ROOT/app/android/app/src/main/jniLibs" build --release --lib

cd "$ROOT/app"
flutter pub get
flutter build apk --release --target-platform android-arm,android-arm64
echo "APK: $ROOT/app/build/app/outputs/flutter-apk/app-release.apk"
