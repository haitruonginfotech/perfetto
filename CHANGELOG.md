# Changelog

Ghi lại các thay đổi đáng chú ý của RetroKit. Theo dạng [Keep a Changelog](https://keepachangelog.com/vi/1.1.0/),
số phiên bản theo [SemVer](https://semver.org/lang/vi/) (`version` trong `app/pubspec.yaml`).

## [Chưa phát hành]

## [0.1.0] - 2026-11-28

Bản đầu tiên, viết lại từ RetroC (Tizen + WebView/EmulatorJS) thành app native cho Android TV box.

### Thêm
- Lõi **Rust** tự nạp core libretro (không WebView): video EGL/GLES2 vẽ thẳng lên Surface, âm thanh AAudio
  48 kHz có điều tốc chống giật, tay cầm qua JNI (nhiều tay cầm, remote TV điều khiển người chơi 1).
- Hỗ trợ NES/Famicom, SNES, Game Boy, Game Boy Color, GBA, Mega Drive/Genesis, Master System, Game Gear,
  Arcade (FBNeo).
- **Tự nhận máy** theo đuôi file, thư mục, nội dung zip và header; **tự tải core** từ buildbot.libretro.com
  lần đầu chơi.
- Giao diện **Flutter** cho TV (điều khiển bằng remote/tay cầm): thư viện dạng lưới, cột lọc, hộp chi tiết game.
- **Bộ lọc**: tìm kiếm, đã chơi, yêu thích, 1 người / 2 người trở lên, theo máy, theo thể loại; sắp xếp
  theo tên, mới chơi, chơi nhiều, năm phát hành, mới thêm.
- **Thông tin game offline** (tên, thể loại, số người chơi, năm, hãng) từ libretro-database và mã nguồn FBNeo,
  đóng gói sẵn (`metadata.sqlite`, ~30.000 game arcade).
- **Ảnh bìa tự chụp** sau ~15 giây chơi; chụp lại thủ công trong menu.
- **Lịch sử chơi** (số lần, tổng thời gian, lần cuối), hàng **Chơi tiếp**, tự lưu trạng thái khi thoát.
- **Yêu thích**, lưu nhanh / tải bản lưu nhanh, chơi lại từ đầu, lưu SRAM (pin) của game.
- Nguồn ROM: thư mục/USB (tự quét lại khi cắm USB), ROM đóng gói trong APK, bucket **R2/S3** (SigV4).
- Công cụ: `build_metadata.py`, `gen_sources.py` (.env → nguồn cloud), `bundle_roms.py`,
  `build_android.ps1` / `build_android.sh`.
- APK release ký bằng khoá riêng, kèm 5 game thử.

### Đã biết
- Chưa chạy thử trên TV box thật (đã kiểm trên Linux desktop và chạy headless với core thật).
- Game Neo Geo cần thêm BIOS `neogeo.zip`.
- Chưa có bản iOS; chỉ hỗ trợ box ARM (arm64-v8a, armeabi-v7a), Android 8.0 trở lên.

[Chưa phát hành]: https://github.com/haitruonginfotech/retrokit/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/haitruonginfotech/retrokit/releases/tag/v0.1.0
