//! RetroKit: lõi dùng chung cho app Android / iOS (giao diện Flutter).
//! - `library`: thư viện ROM (SQLite), nhận diện máy, thể loại / số người chơi, yêu thích, lịch sử.
//! - `sources`: thư mục / USB / ROM đóng gói / bucket S3-R2.
//! - `cores`: tìm / tải core libretro.
//! - `libretro`: frontend chạy core (video, âm thanh, tay cầm, save).
//! - `ffi`: API C (JSON) cho Flutter.

pub mod audio;
pub mod cores;
pub mod engine;
pub mod ffi;
pub mod input;
pub mod libretro;
pub mod library;
pub mod sources;
pub mod systems;
pub mod util;
pub mod video;

pub fn init_logging() {
    #[cfg(target_os = "android")]
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("retrokit"));
    #[cfg(not(target_os = "android"))]
    let _ = env_logger::builder().is_test(false).try_init();
}
