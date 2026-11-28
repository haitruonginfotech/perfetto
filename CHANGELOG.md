## 0.4.0 — Giao diện Netflix, logo hải cẩu, bản MIX

- Màn hình chính kiểu Netflix: các hàng poster dọc cuộn ngang (Chơi tiếp, Yêu thích, 2 người +, theo máy, theo thể loại); khi lọc/tìm kiếm chuyển sang lưới poster.
- Logo mới: hải cẩu cầm tay cầm + chữ RETROKIT (font Russo One). Màu chủ đạo `#d4fd52`, nền `#14191A`.
- Hộp chi tiết game: có nút X, nút B của tay cầm / Esc để đóng; nút viền trắng, khi focus đổi sang màu chủ đạo.
- **Bản MIX** (ROM arcade đã chỉnh sửa): đặt tên file `MIX-<tênbộrom>[-mô-tả].zip`, ví dụ `MIX-dino-Infinite-Weapons.zip`. App tự nhận là "MIX …", tự chép vào `system/fbneo/patched/<tênbộrom>.zip` và bật "Allow patched romsets" khi chơi.
- Kèm sẵn `MIX-dino-Infinite-Weapons.zip` (Cadillacs & Dinosaurs – súng vô hạn ngẫu nhiên) trong `app/assets/roms/arcade/`.

## 0.2.0 — Giao diện neon

- Giao diện làm lại: **bộ lọc nằm trên cùng** (lọc nhanh / Máy / Thể loại, cuộn ngang) thay cho thanh bên trái.
- Bỏ hẳn màu đỏ; dùng bảng màu **neon** (cyan chủ đạo, hồng/tím/xanh lá làm điểm nhấn), mỗi máy một màu neon riêng.
- Ô đang chọn bằng remote/tay cầm: viền trắng + vầng sáng neon; chip đang bật tô đặc màu neon.
- Công cụ: `rk scan <thư mục|sources.json>` và `rk play --sources` để kiểm tra nguồn R2 từ dòng lệnh.

# Changelog

Ghi lại các thay đổi đáng chú ý của RetroKit. Theo dạng [Keep a Changelog](https://keepachangelog.com/vi/1.1.0/),
số phiên bản theo [SemVer](https://semver.org/lang/vi/) (`version` trong `app/pubspec.yaml`).

## [Chưa phát hành]

## [0.1.1] - 2026-11-28

Thử trên TV box thật (X98Plus, Amlogic S4, Mali-G31, Android 11 32-bit, RAM 2 GB): NES 60 fps,
Arcade CPS1 (Cadillacs and Dinosaurs) 59 fps, Mega Drive chạy tốt.

### Sửa
- Crash (SIGSEGV) khi bấm Back lúc game đang tải core/ROM rồi mở lại game: phiên cũ vẫn chạy ngầm sau khi tải
  xong, đụng với phiên mới dùng chung core. Giờ thoát lúc đang chuẩn bị sẽ huỷ hẳn; các lần chuẩn bị chạy lần lượt.
- File tài liệu như `README.md` trong thư mục ROM bị nhận nhầm là game Mega Drive (trùng đuôi `.md`).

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

[Chưa phát hành]: https://github.com/haitruonginfotech/retrokit/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/haitruonginfotech/retrokit/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/haitruonginfotech/retrokit/releases/tag/v0.1.0
