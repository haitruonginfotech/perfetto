# RetroKit

Ứng dụng chơi game retro bằng tay cầm cho **Android TV box** (iOS làm sau). Không dùng WebView: giao diện
**Flutter**, lõi giả lập viết bằng **Rust** nạp trực tiếp các core libretro — giống RetroArch nhưng đơn giản:
cắm USB → chọn game → chơi.

> Phiên bản hiện tại: **0.1.0** — xem [CHANGELOG.md](CHANGELOG.md).

## Tính năng

- Tự nhận máy và **tự tải core** phù hợp lần đầu chơi.
- **Bộ lọc**: 1 người / 2 người trở lên, máy, thể loại, đã chơi, yêu thích, tìm kiếm, sắp xếp.
- Thông tin game (tên, thể loại, số người chơi, năm, hãng) có sẵn trong app, không cần mạng.
- **Ảnh bìa tự chụp** khi đang chơi để nhận ra game.
- **Lịch sử + Chơi tiếp**: thoát là tự lưu, lần sau vào lại đúng chỗ.
- **Yêu thích**, lưu nhanh / tải bản lưu nhanh, chơi lại từ đầu.
- Nguồn ROM: USB / thư mục trên máy, ROM đóng gói sẵn trong APK, bucket **Cloudflare R2 / S3**.

### Máy được hỗ trợ

| Máy | Core | Đuôi file | Tên thư mục nhận diện |
|---|---|---|---|
| NES / Famicom | FCEUmm | `.nes` `.fds` `.unf` | `nes` `fc` `famicom` `fds` |
| SNES | Snes9x | `.sfc` `.smc` `.fig` `.swc` | `snes` `sfc` `superfamicom` |
| Game Boy | Gambatte | `.gb` | `gb` `gameboy` |
| Game Boy Color | Gambatte | `.gbc` | `gbc` `gameboycolor` |
| Game Boy Advance | mGBA | `.gba` | `gba` `gameboyadvance` |
| Mega Drive / Genesis | Genesis Plus GX | `.md` `.gen` `.smd` `.bin` | `md` `megadrive` `genesis` |
| Master System | Genesis Plus GX | `.sms` | `sms` `mastersystem` |
| Game Gear | Genesis Plus GX | `.gg` | `gg` `gamegear` |
| Arcade | FBNeo | `.zip` (giữ nguyên tên bộ) | `arcade` `fbneo` `fba` `mame` `neogeo` `cps1` `cps2` `cps3` |

ROM console có thể để nguyên hoặc nén `.zip` (chưa hỗ trợ `.7z`). File `.zip`/`.bin` không rõ máy sẽ được đoán theo thư mục và nội dung;
đoán không ra thì app hỏi **Chọn máy** khi mở game.

---

## Hướng dẫn sử dụng

### 1. Cài đặt

Yêu cầu: Android TV box **ARM** (hầu hết các box), **Android 8.0** trở lên.

- **Qua USB**: chép `RetroKit-x.y.z.apk` vào USB → mở bằng trình quản lý file trên box (vd. *File Commander*,
  *X-plore*) → cài. Nếu box hỏi, bật *Cho phép cài ứng dụng không rõ nguồn* cho trình quản lý file đó.
- **Qua máy tính**: bật *Gỡ lỗi USB/mạng* trên box rồi `adb connect <ip-box>` và `adb install -r RetroKit-x.y.z.apk`.

App xuất hiện trên màn hình chính Android TV với biểu tượng **RetroKit**.

### 2. Lần đầu mở

1. Ở cột trái bấm **Cho phép đọc USB/bộ nhớ**. Android 11+ mở trang *Quyền truy cập tất cả tệp* → bật cho
   RetroKit → bấm Back để quay lại app.
2. Cắm USB chứa ROM. App tự quét lại mỗi khi cắm USB hoặc quay lại app; muốn quét ngay bấm **Quét lại**.
3. Lần đầu chơi mỗi máy, app tải core (vài trăm KB – vài MB) nên box cần có mạng **một lần**.

### 3. Chuẩn bị ROM trên USB

Nên xếp theo thư mục máy (không bắt buộc, nhưng nhận diện chính xác hơn):

```
USB/
├── nes/        Contra (USA).zip, ...
├── snes/       Super Mario World (USA).zip, ...
├── gba/        Metal Slug Advance (U).gba, ...
├── megadrive/  Battletoads (World).md, ...
└── arcade/     dino.zip, kof98.zip, neogeo.zip, ...
```

- **Arcade** dùng bộ ROM **FBNeo**: giữ nguyên tên file gốc (`dino.zip`, không đổi thành tên game), không giải nén.
- Game **Neo Geo** cần thêm `neogeo.zip` (BIOS) trong cùng thư mục.
- Tên đẹp, thể loại, số người chơi được tra theo tên chuẩn No-Intro / tên bộ FBNeo; ROM đặt tên lạ vẫn chơi được
  nhưng có thể thiếu thông tin.

### 4. Thư viện game

- **Cột trái**: Tìm kiếm · Tất cả game · Đã chơi · Yêu thích · Số người chơi · Máy · Thể loại · Sắp xếp · Quét lại.
  Chọn một mục để lọc, chọn lại để bỏ lọc. Các bộ lọc kết hợp được (vd. *2 người* + *Arcade* + *Đánh theo màn*).
- **Hàng "Chơi tiếp"**: các game chơi gần đây có bản lưu tự động.
- **Lưới game**: mỗi thẻ ghi máy, số người chơi, khu vực. Game chưa chơi có thẻ màu theo máy; chơi rồi sẽ có
  ảnh bìa chụp từ game.
- Bấm **Back** khi đang lọc để xoá bộ lọc; Back ở màn chính để thoát app.

### 5. Chi tiết game

Bấm OK/A trên một game để xem thông tin và chọn:
- **Chơi tiếp** (nếu đã có bản lưu) hoặc **Chơi từ đầu**.
- **Yêu thích / Bỏ yêu thích**.
- **Đổi máy** nếu app nhận nhầm máy.

### 6. Khi đang chơi

Mở **menu** bằng: **Select + Start** cùng lúc, nút **Back** hoặc **Menu** trên remote/tay cầm (Esc trên bàn phím).

| Mục menu | Tác dụng |
|---|---|
| Tiếp tục | Quay lại game |
| Lưu nhanh | Lưu vị trí hiện tại |
| Tải bản lưu nhanh | Quay về chỗ đã lưu nhanh |
| Chụp làm ảnh bìa | Lấy khung hình hiện tại làm ảnh bìa |
| Chơi lại từ đầu | Khởi động lại game |
| Thoát (lưu để chơi tiếp) | Tự lưu rồi về thư viện |

Ảnh bìa được tự chụp sau khoảng 15 giây chơi. Save trong game (pin/SRAM) cũng được lưu tự động.

### 7. Điều khiển

| Tay cầm | Bàn phím (bản máy tính) | Tác dụng |
|---|---|---|
| D-pad / cần trái | Mũi tên | Di chuyển |
| A / B / X / Y | X / Z / S / A | Nút game |
| L / R | Q / W | Nút vai |
| Start / Select | Enter / Shift phải | |
| Select + Start, Back, Menu | Esc | Menu trong game |

- Nhiều tay cầm: tay cầm nào bấm nút trước là **Người chơi 1**, tiếp theo là Người chơi 2...
- Remote TV điều khiển được thư viện và Người chơi 1.
- Arcade: **Select = bỏ xu (Coin)**, **Start = bắt đầu**.

### 8. Câu hỏi thường gặp

- **Không thấy game trên USB** → kiểm tra đã cấp quyền đọc bộ nhớ, bấm *Quét lại*. Nếu box không đọc được USB,
  thử định dạng **FAT32/exFAT**.
- **"Không tải được core"** → box chưa có mạng, hoặc mạng chặn buildbot.libretro.com. Kết nối mạng rồi chơi lại.
- **Game arcade báo thiếu file** → ROM không khớp bộ FBNeo hiện tại, hoặc thiếu BIOS (`neogeo.zip`, `pgm.zip`...).
- **Game bị nhận nhầm máy** → mở chi tiết game → **Đổi máy**.
- **Giật / tiếng rè** → đóng các app chạy nền; box yếu nên ưu tiên NES/SNES/GBA/Mega Drive. Arcade CPS1/CPS2
  cần box mạnh hơn.
- **Muốn xoá dữ liệu (lịch sử, ảnh bìa, bản lưu)** → Cài đặt Android → Ứng dụng → RetroKit → Xoá dữ liệu.
  Gỡ app cũng xoá toàn bộ bản lưu.

---

## ROM trên Cloudflare R2 / S3

1. Tạo bucket (vd. `roms`), tải ROM lên theo thư mục máy như phần 3.
2. Tạo khoá API **chỉ đọc (Object Read)**, giới hạn đúng bucket đó.
3. Chép `.env.example` thành `.env`, điền `R2_ACCOUNT_ID` (hoặc `RK_S3_ENDPOINT`), `RK_S3_BUCKET`,
   `RK_S3_ACCESS_KEY_ID`, `RK_S3_SECRET_ACCESS_KEY`.
4. Build lại APK (script build tự chạy `tools/gen_sources.py` để sinh `app/assets/sources.json`).

App liệt kê ROM trên bucket như một nguồn riêng và tải game về bộ nhớ đệm khi bấm chơi.

> ⚠️ Khoá nằm trong APK — ai có file APK đều đọc được. **Chỉ dùng khoá chỉ đọc**, không chia sẻ APK có khoá
> ra ngoài. `.env` và `sources.json` đã nằm trong `.gitignore`.

## Đóng gói sẵn ROM trong APK

```
python tools/bundle_roms.py D:\games\RetroArch\roms --systems nes,snes --max-mb 200
```

Chép ROM vào `app/assets/roms/` và tự cập nhật `app/pubspec.yaml`. APK càng lớn cài càng chậm; bộ ROM đầy đủ
nên để trên USB hoặc R2. ROM không bao giờ được đưa lên git (đã chặn trong `.gitignore`).

Để build lại **không** kèm ROM: xoá các thư mục con trong `app/assets/roms/` (giữ `.keep`) rồi chạy
`python tools/bundle_roms.py <thư mục trống> --max-mb 0` để làm sạch `pubspec.yaml`.

---

## Dành cho lập trình viên

### Yêu cầu

- Rust (stable) + `rustup target add aarch64-linux-android armv7-linux-androideabi`
- `cargo install cargo-ndk`
- Android Studio: Android SDK 35, **NDK 27** (SDK Manager → SDK Tools → NDK)
- Flutter 3.38+ · Python 3.9+ · JDK 17

### Build APK

- **Windows**: `powershell -ExecutionPolicy Bypass -File tools\build_android.ps1`
- **Linux / macOS / WSL**: `tools/build_android.sh`

Kết quả: `app/build/app/outputs/flutter-apk/app-release.apk` (chỉ ARM: arm64-v8a, armeabi-v7a).

### Khoá ký APK

Để bản cập nhật cài đè được lên bản cũ, mọi bản phải ký **cùng một khoá**. Đặt trong `app/android/`
(cả hai file đã bị `.gitignore` chặn — **hãy sao lưu riêng**, mất khoá thì người dùng phải gỡ app cũ mới cài được):

```
keytool -genkeypair -keystore app/android/retrokit.jks -alias retrokit -keyalg RSA -keysize 2048 -validity 10000
```

`app/android/key.properties`:
```
storeFile=retrokit.jks
storePassword=...
keyAlias=retrokit
keyPassword=...
```

Không có hai file này thì build dùng khoá debug.

### Phát hành phiên bản mới

1. Tăng `version` trong `app/pubspec.yaml` (vd. `0.2.0+2` — số sau `+` phải tăng mỗi lần).
2. Ghi thay đổi vào `CHANGELOG.md`.
3. Build APK, đổi tên thành `RetroKit-x.y.z.apk` (thư mục `dist/` đã bị bỏ qua khỏi git).
4. `git tag vX.Y.Z` và đính kèm APK vào GitHub Release.

### Chạy thử trên máy tính (Linux)

```
cd core && cargo build --release
cd ../app && LD_LIBRARY_PATH=../core/target/release RETROKIT_ROMS=/đường/dẫn/roms flutter run -d linux
```

Kiểm thử lõi với ROM thật: `RETROKIT_TEST_ROMS=<thư mục> cargo test --release -- --nocapture` (trong `core/`).

Sinh lại cơ sở dữ liệu game: `python tools/build_metadata.py` (cần git + mạng, ~1–2 phút).

### Cấu trúc

```
core/     Rust: frontend libretro (video/audio/input), thư viện game SQLite, quét ROM, tải core, R2/S3, FFI + JNI
app/      Flutter: giao diện TV (thư viện, bộ lọc, chi tiết, màn chơi); Kotlin cho Surface, tay cầm, quyền bộ nhớ
tools/    build_metadata.py, gen_sources.py, bundle_roms.py, build_android.ps1/.sh
NOTES.md  Ghi chú kỹ thuật, việc cần làm tiếp
```

## Ghi công

- Core giả lập: [libretro](https://www.libretro.com/) — FCEUmm, Snes9x, Gambatte, mGBA, Genesis Plus GX, FBNeo
  (mỗi core có giấy phép riêng; app tải bản dựng chính thức từ buildbot.libretro.com, không đóng gói sẵn).
- Dữ liệu game: [libretro-database](https://github.com/libretro/libretro-database), [FBNeo](https://github.com/finalburnneo/FBNeo).
- RetroKit không cung cấp ROM. Chỉ dùng ROM bạn sở hữu hợp pháp.
