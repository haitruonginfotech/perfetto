# Ghi chú kỹ thuật (bàn giao)

## Kiến trúc
- `core` (Rust, cdylib/staticlib): frontend libretro tự viết.
  - `libretro/frontend.rs`: nạp core bằng `libloading`, callback qua `thread_local`, chạy trên luồng riêng
    (`Session`). Hỗ trợ SET_VARIABLES kiểu cũ (báo core-options v0), không HW render.
  - Video: Android vẽ thẳng lên `Surface` của Flutter `TextureRegistry.SurfaceProducer` bằng EGL/GLES2
    (`video.rs`, JNI `setSurface`). iOS/desktop: `rk_frame_copy` → Dart `decodeImageFromPixels`.
  - Audio: resample về 48 kHz, hàng đợi ~80 ms, điều tốc ±0.5% để không giật/không trễ; Android dùng AAudio.
  - Input: Kotlin chặn phím/joystick khi đang chơi, gửi JNI vào Rust; tay cầm → cổng theo thứ tự bấm đầu tiên.
  - `library.rs`: SQLite (games, sessions). Quét bỏ qua file không đổi; game mất file → `present=0`.
  - `cores.rs`: tải core từ buildbot.libretro.com (`android/latest/<abi>/`). iOS không được tải mã thực thi →
    phải đóng gói core vào app.
  - `sources.rs`: nguồn `dir` và `s3` (SigV4 presign, đã đối chiếu với botocore trong test).
- `app` (Flutter + `material_ui`): FFI JSON (`lib/core/native.dart`), MethodChannel `retrokit/platform`
  (surface, quyền, gốc lưu trữ), EventChannel `retrokit/events` (menu/storage/pause/resume).
- `tools/build_metadata.py`: sinh `app/assets/metadata.sqlite` từ libretro-database (khớp theo tên No-Intro,
  CRC không ổn định giữa bản có/không header) và mã nguồn FBNeo (`src/burn/drv`, thể loại/số người chơi).

## Đã kiểm
- Core thật + ROM thật (headless, `tests/emulate.rs`): dino (FBNeo 384x224 ~59.6 fps), Metal Slug Advance,
  Battletoads MD, Contra NES, Super Mario World — có khung hình, ảnh bìa, lưu để chơi tiếp.
- Quét 18 GB (5668 file) ~22 s; khớp metadata NES 91%, SNES 94%, GBA 93%, arcade cao hơn sau khi sửa parser.
- Giao diện chạy trên Linux desktop: lọc, điều hướng phím, chơi, menu, thoát → ảnh bìa + "Chơi tiếp".
- APK release (arm64-v8a + armeabi-v7a, minSdk 26) build + ký được.
- TV box thật X98Plus (Amlogic S4, Mali-G31, Android 11, userspace 32-bit armeabi-v7a, RAM 2 GB): quét 2783 ROM
  có sẵn trong /storage/emulated/0/RetroArch, NES 60 fps, FBNeo CPS1 59 fps, Mega Drive OK, AAudio MMAP 48 kHz,
  ảnh bìa + Chơi tiếp OK. Log có cảnh báo `EGL surface: EGL failed to allocate resources` lúc mở game nhưng
  hình vẫn ra (thử lại thành công) — theo dõi thêm.

## Cần làm tiếp
- Thử tay cầm thật (Bluetooth/USB) các hãng, 2 người chơi; thử box 64-bit.
- iOS: cần Mac/Xcode; đóng gói core dạng framework; dùng đường frame_copy (hoặc Metal sau).
- Neo Geo cần `neogeo.zip`.
- Có thể thêm: tải ảnh bìa libretro-thumbnails khi có mạng, cấu hình nút, shader scanline.

## Thử trên box qua ADB
```
adb connect <ip-box>:5555
adb install -r RetroKit-x.y.z.apk
adb logcat | grep -iE "retrokit|FATAL"      # log lõi Rust có tag "retrokit"
adb logcat -b crash                         # backtrace khi crash
```
