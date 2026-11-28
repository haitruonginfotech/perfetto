//! Tìm / tải core libretro cho từng máy.
//! Thứ tự: thư mục core đóng gói kèm app (iOS bắt buộc, Android tuỳ chọn) -> core đã tải -> tải từ buildbot libretro.

use anyhow::{anyhow, bail, Context, Result};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Tên file core trên nền tảng hiện tại.
pub fn file_name(core: &str) -> String {
    if cfg!(target_os = "android") {
        format!("{core}_libretro_android.so")
    } else if cfg!(target_os = "macos") || cfg!(target_os = "ios") {
        format!("{core}_libretro.dylib")
    } else if cfg!(target_os = "windows") {
        format!("{core}_libretro.dll")
    } else {
        format!("{core}_libretro.so")
    }
}

/// URL tải core (zip) trên buildbot libretro. None: nền tảng không cho tải (iOS).
pub fn download_url(core: &str) -> Option<String> {
    let base = "https://buildbot.libretro.com/nightly";
    if cfg!(target_os = "android") {
        let abi = if cfg!(target_arch = "aarch64") { "arm64-v8a" } else if cfg!(target_arch = "arm") { "armeabi-v7a" }
            else if cfg!(target_arch = "x86_64") { "x86_64" } else { "x86" };
        Some(format!("{base}/android/latest/{abi}/{core}_libretro_android.so.zip"))
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
        Some(format!("{base}/linux/x86_64/latest/{core}_libretro.so.zip"))
    } else if cfg!(target_os = "windows") && cfg!(target_arch = "x86_64") {
        Some(format!("{base}/windows/x86_64/latest/{core}_libretro.dll.zip"))
    } else if cfg!(target_os = "macos") {
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
        Some(format!("{base}/apple/osx/{arch}/latest/{core}_libretro.dylib.zip"))
    } else {
        None // iOS: Apple không cho tải code thực thi; core phải đóng gói sẵn
    }
}

/// Đường dẫn core, tải về nếu cần. progress(byte đã tải, tổng).
pub fn ensure(core: &str, bundled_dir: Option<&Path>, cores_dir: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
    let fname = file_name(core);
    if let Some(b) = bundled_dir {
        for cand in [b.join(&fname), b.join(format!("lib{core}_libretro_android.so")), b.join(format!("{core}_libretro.so"))] {
            if cand.exists() {
                return Ok(cand);
            }
        }
    }
    let dest = cores_dir.join(&fname);
    if dest.exists() {
        return Ok(dest);
    }
    let url = download_url(core).ok_or_else(|| anyhow!("Thiết bị này không tải core được; core {core} phải được đóng gói kèm app"))?;
    log::info!("tải core {url}");
    let resp = crate::util::http().get(&url).timeout(std::time::Duration::from_secs(300)).call().map_err(|e| anyhow!("Không tải được core {core}: {e}"))?;
    let total: u64 = resp.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut zipped = Vec::with_capacity(total as usize);
    let mut r = resp.into_reader();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        zipped.extend_from_slice(&buf[..n]);
        progress(zipped.len() as u64, total);
    }
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zipped)).context("file core tải về không phải zip")?;
    let idx = (0..z.len()).find(|&i| z.by_index(i).map(|f| f.name().ends_with(&fname) || f.name().ends_with(".so") || f.name().ends_with(".dylib") || f.name().ends_with(".dll")).unwrap_or(false))
        .ok_or_else(|| anyhow!("zip core không có file thư viện"))?;
    let mut f = z.by_index(idx)?;
    std::fs::create_dir_all(cores_dir)?;
    let tmp = dest.with_extension("part");
    let mut out = std::fs::File::create(&tmp)?;
    std::io::copy(&mut f, &mut out)?;
    drop(out);
    if std::fs::metadata(&tmp)?.len() < 1024 {
        bail!("file core tải về bị hỏng");
    }
    std::fs::rename(&tmp, &dest)?;
    Ok(dest)
}
