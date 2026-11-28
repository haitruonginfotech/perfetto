# Build APK RetroKit tren Windows (PowerShell).
# Can: Rust (rustup target add aarch64-linux-android armv7-linux-androideabi),
#      cargo install cargo-ndk, Android Studio (SDK + NDK), Flutter.
# Chay: powershell -ExecutionPolicy Bypass -File tools\build_android.ps1
$ErrorActionPreference = 'Stop'
$Root = Split-Path -Parent $PSScriptRoot

if (-not $env:ANDROID_NDK_HOME) {
  $sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
  $ndk = Get-ChildItem (Join-Path $sdk 'ndk') -Directory -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1
  if (-not $ndk) { throw 'Khong tim thay Android NDK. Cai qua Android Studio > SDK Manager > NDK.' }
  $env:ANDROID_NDK_HOME = $ndk.FullName
}
Write-Host "NDK: $env:ANDROID_NDK_HOME"

if (Test-Path (Join-Path $Root '.env')) {
  python (Join-Path $Root 'tools\gen_sources.py') (Join-Path $Root '.env')
  if ($LASTEXITCODE -ne 0) { throw 'gen_sources.py loi' }
}

Push-Location (Join-Path $Root 'core')
cargo ndk -t arm64-v8a -t armeabi-v7a --platform 26 -o (Join-Path $Root 'app\android\app\src\main\jniLibs') build --release --lib
if ($LASTEXITCODE -ne 0) { Pop-Location; throw 'cargo ndk loi' }
Pop-Location

Push-Location (Join-Path $Root 'app')
flutter pub get
flutter build apk --release --target-platform android-arm,android-arm64
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { throw 'flutter build loi' }
Write-Host "APK: $Root\app\build\app\outputs\flutter-apk\app-release.apk"
