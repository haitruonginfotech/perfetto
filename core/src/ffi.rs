//! API C cho Flutter (dart:ffi) và Swift. Dữ liệu phức tạp truyền bằng JSON (chuỗi UTF-8).
//! Mọi chuỗi trả về phải được giải phóng bằng rk_free.

use crate::engine::{self, Config};
use crate::library::Filter;
use crate::sources::SourceCfg;
use crate::systems;
use serde_json::{json, Value};
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};

fn out(v: Value) -> *mut c_char {
    CString::new(v.to_string()).unwrap_or_default().into_raw()
}

fn ok<T: serde::Serialize>(r: anyhow::Result<T>) -> *mut c_char {
    match r {
        Ok(v) => out(json!({ "ok": true, "data": v })),
        Err(e) => out(json!({ "ok": false, "error": format!("{e:#}") })),
    }
}

unsafe fn arg(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

fn guard<F: FnOnce() -> *mut c_char + std::panic::UnwindSafe>(f: F) -> *mut c_char {
    std::panic::catch_unwind(f).unwrap_or_else(|_| out(json!({ "ok": false, "error": "lỗi nội bộ (panic)" })))
}

#[no_mangle]
pub unsafe extern "C" fn rk_free(p: *mut c_char) {
    if !p.is_null() {
        drop(CString::from_raw(p));
    }
}

#[no_mangle]
pub unsafe extern "C" fn rk_init(cfg: *const c_char) -> *mut c_char {
    crate::init_logging();
    let s = arg(cfg);
    guard(move || ok((|| {
        let c: Config = serde_json::from_str(&s)?;
        engine::init(c)?;
        Ok(json!({ "version": env!("CARGO_PKG_VERSION") }))
    })()))
}

#[no_mangle]
pub unsafe extern "C" fn rk_set_sources(js: *const c_char) -> *mut c_char {
    let s = arg(js);
    guard(move || ok((|| {
        let v: Vec<SourceCfg> = serde_json::from_str(&s)?;
        engine::get()?.set_sources(v);
        Ok(json!(null))
    })()))
}

#[no_mangle]
pub extern "C" fn rk_systems() -> *mut c_char {
    out(json!(systems::SYSTEMS))
}

#[no_mangle]
pub extern "C" fn rk_scan_start() -> *mut c_char {
    guard(|| ok(engine::get().map(|e| { e.scan_start(); json!(null) })))
}

#[no_mangle]
pub extern "C" fn rk_scan_status() -> *mut c_char {
    guard(|| ok(engine::get().map(|e| e.scan_status())))
}

#[no_mangle]
pub unsafe extern "C" fn rk_query(filter: *const c_char) -> *mut c_char {
    let s = arg(filter);
    guard(move || ok((|| {
        let f: Filter = if s.trim().is_empty() { Filter::default() } else { serde_json::from_str(&s)? };
        engine::get()?.query(&f)
    })()))
}

#[no_mangle]
pub extern "C" fn rk_facets() -> *mut c_char {
    guard(|| ok(engine::get().and_then(|e| e.lib.facets())))
}

#[no_mangle]
pub extern "C" fn rk_game(id: i64) -> *mut c_char {
    guard(move || ok(engine::get().and_then(|e| e.lib.get(id))))
}

#[no_mangle]
pub extern "C" fn rk_set_favorite(id: i64, fav: c_int) -> *mut c_char {
    guard(move || ok(engine::get().and_then(|e| e.lib.set_favorite(id, fav != 0))))
}

#[no_mangle]
pub unsafe extern "C" fn rk_set_system(id: i64, sys: *const c_char) -> *mut c_char {
    let s = arg(sys);
    guard(move || ok(engine::get().and_then(|e| e.lib.set_system(id, if s.is_empty() { None } else { Some(&s) }))))
}

#[no_mangle]
pub extern "C" fn rk_clear_history(id: i64) -> *mut c_char {
    guard(move || ok(engine::get().and_then(|e| e.lib.clear_history(if id < 0 { None } else { Some(id) }))))
}

#[no_mangle]
pub extern "C" fn rk_play_start(id: i64, resume: c_int) -> *mut c_char {
    guard(move || ok(engine::get().and_then(|e| e.play_start(id, resume != 0))))
}

#[no_mangle]
pub extern "C" fn rk_play_status() -> *mut c_char {
    guard(|| ok(engine::get().map(|e| e.play_status().map(|(id, s)| json!({ "gameId": id, "status": s })))))
}

#[no_mangle]
pub unsafe extern "C" fn rk_play_cmd(cmd: *const c_char, slot: i64) -> *mut c_char {
    let c = arg(cmd);
    guard(move || ok(engine::get().and_then(|e| e.play_cmd(&c, slot))))
}

/// Phím từ nền tảng (mã phím Android). Trả về 1 nếu là nút game.
#[no_mangle]
pub extern "C" fn rk_input_key(device: c_int, gamepad: c_int, keycode: c_int, down: c_int) -> c_int {
    engine::get().map(|e| e.input.android_key_event(device, gamepad != 0, keycode, down != 0) as c_int).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn rk_input_axis(device: c_int, axis: c_int, value: f32) {
    if let Ok(e) = engine::get() { e.input.android_axis(device, axis, value); }
}

#[no_mangle]
pub extern "C" fn rk_input_set(port: c_int, mask: u32) {
    if let Ok(e) = engine::get() { e.input.set_buttons(port.max(0) as usize, mask as u16); }
}

/// Nút RetroPad đang giữ (mọi người chơi) — để giao diện bắt tổ hợp mở menu.
#[no_mangle]
pub extern "C" fn rk_input_buttons() -> u32 {
    engine::get().map(|e| e.input.any_buttons() as u32).unwrap_or(0)
}

/// Chép khung hình mới nhất (RGBA) vào buf (cap byte). Trả về số thứ tự khung (0 = chưa có),
/// ghi kích thước vào w/h. Dùng khi không vẽ thẳng lên Surface (iOS, máy tính).
#[no_mangle]
pub unsafe extern "C" fn rk_frame_copy(buf: *mut u8, cap: usize, w: *mut u32, h: *mut u32) -> u64 {
    let s = crate::video::shared();
    let g = s.0.lock().unwrap();
    if !w.is_null() { *w = g.1; }
    if !h.is_null() { *h = g.2; }
    let n = g.0.len();
    if n == 0 || n > cap || buf.is_null() { return 0; }
    std::ptr::copy_nonoverlapping(g.0.as_ptr(), buf, n);
    s.1.load(std::sync::atomic::Ordering::Relaxed)
}

// ---------------- JNI (Android): Surface để vẽ và phím/trục từ Kotlin ----------------

#[cfg(target_os = "android")]
mod jni_api {
    use jni::objects::{JClass, JObject};
    use jni::sys::{jboolean, jfloat, jint};
    use jni::JNIEnv;
    use ndk::native_window::NativeWindow;

    #[no_mangle]
    pub extern "system" fn Java_com_haitruongit_retrokit_NativeBridge_setSurface(env: JNIEnv, _c: JClass, surface: JObject) {
        let w = unsafe { NativeWindow::from_surface(env.get_raw(), surface.as_raw()) };
        *crate::video::android::WINDOW.lock().unwrap() = w;
    }

    #[no_mangle]
    pub extern "system" fn Java_com_haitruongit_retrokit_NativeBridge_clearSurface(_env: JNIEnv, _c: JClass) {
        *crate::video::android::WINDOW.lock().unwrap() = None;
    }

    #[no_mangle]
    pub extern "system" fn Java_com_haitruongit_retrokit_NativeBridge_key(_env: JNIEnv, _c: JClass, device: jint, gamepad: jboolean, code: jint, down: jboolean) -> jboolean {
        (super::rk_input_key(device, gamepad as i32, code, down as i32) != 0) as jboolean
    }

    #[no_mangle]
    pub extern "system" fn Java_com_haitruongit_retrokit_NativeBridge_axis(_env: JNIEnv, _c: JClass, device: jint, axis: jint, value: jfloat) {
        super::rk_input_axis(device, axis, value);
    }
}
