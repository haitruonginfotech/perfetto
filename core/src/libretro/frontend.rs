//! Frontend libretro: nạp core (.so), cấp các callback, chạy vòng giả lập trên một luồng riêng.
//! Callback C của libretro không có con trỏ ngữ cảnh, nên trạng thái nằm trong thread_local của luồng giả lập.

use super::sys::*;
use crate::audio::AudioOut;
use crate::input::InputState;
use crate::video::VideoSink;
use anyhow::{anyhow, bail, Context, Result};
use libloading::{Library, Symbol};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_uint, c_void};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Các hàm của một core đã nạp.
struct Core {
    _lib: Library,
    init: unsafe extern "C" fn(),
    deinit: unsafe extern "C" fn(),
    run: unsafe extern "C" fn(),
    reset: unsafe extern "C" fn(),
    get_system_info: unsafe extern "C" fn(*mut retro_system_info),
    get_system_av_info: unsafe extern "C" fn(*mut retro_system_av_info),
    load_game: unsafe extern "C" fn(*const retro_game_info) -> bool,
    unload_game: unsafe extern "C" fn(),
    serialize_size: unsafe extern "C" fn() -> usize,
    serialize: unsafe extern "C" fn(*mut c_void, usize) -> bool,
    unserialize: unsafe extern "C" fn(*const c_void, usize) -> bool,
    get_memory_data: unsafe extern "C" fn(c_uint) -> *mut c_void,
    get_memory_size: unsafe extern "C" fn(c_uint) -> usize,
    set_controller_port_device: unsafe extern "C" fn(c_uint, c_uint),
}

unsafe fn sym<T: Copy>(lib: &Library, name: &[u8]) -> Result<T> {
    let s: Symbol<T> = lib.get(name).with_context(|| format!("core thiếu hàm {}", String::from_utf8_lossy(&name[..name.len() - 1])))?;
    Ok(*s)
}

impl Core {
    unsafe fn load(path: &Path) -> Result<Core> {
        let lib = Library::new(path).with_context(|| format!("không nạp được core {}", path.display()))?;
        let api: unsafe extern "C" fn() -> c_uint = sym(&lib, b"retro_api_version\0")?;
        if api() != RETRO_API_VERSION {
            bail!("core dùng API libretro khác (v{})", api());
        }
        let set_env: unsafe extern "C" fn(retro_environment_t) = sym(&lib, b"retro_set_environment\0")?;
        let set_video: unsafe extern "C" fn(retro_video_refresh_t) = sym(&lib, b"retro_set_video_refresh\0")?;
        let set_sample: unsafe extern "C" fn(retro_audio_sample_t) = sym(&lib, b"retro_set_audio_sample\0")?;
        let set_batch: unsafe extern "C" fn(retro_audio_sample_batch_t) = sym(&lib, b"retro_set_audio_sample_batch\0")?;
        let set_poll: unsafe extern "C" fn(retro_input_poll_t) = sym(&lib, b"retro_set_input_poll\0")?;
        let set_state: unsafe extern "C" fn(retro_input_state_t) = sym(&lib, b"retro_set_input_state\0")?;
        set_env(cb_environment);
        set_video(cb_video);
        set_sample(cb_audio_sample);
        set_batch(cb_audio_batch);
        set_poll(cb_input_poll);
        set_state(cb_input_state);
        Ok(Core {
            init: sym(&lib, b"retro_init\0")?,
            deinit: sym(&lib, b"retro_deinit\0")?,
            run: sym(&lib, b"retro_run\0")?,
            reset: sym(&lib, b"retro_reset\0")?,
            get_system_info: sym(&lib, b"retro_get_system_info\0")?,
            get_system_av_info: sym(&lib, b"retro_get_system_av_info\0")?,
            load_game: sym(&lib, b"retro_load_game\0")?,
            unload_game: sym(&lib, b"retro_unload_game\0")?,
            serialize_size: sym(&lib, b"retro_serialize_size\0")?,
            serialize: sym(&lib, b"retro_serialize\0")?,
            unserialize: sym(&lib, b"retro_unserialize\0")?,
            get_memory_data: sym(&lib, b"retro_get_memory_data\0")?,
            get_memory_size: sym(&lib, b"retro_get_memory_size\0")?,
            set_controller_port_device: sym(&lib, b"retro_set_controller_port_device\0")?,
            _lib: lib,
        })
    }
}

// ---------------- trạng thái dùng chung với callback ----------------

struct CbState {
    pixel_format: u32,
    frame: Vec<u8>, // RGBA8888, chặt (width*4 mỗi dòng)
    width: u32,
    height: u32,
    video: Option<Box<dyn VideoSink>>,
    audio: Option<Arc<AudioOut>>,
    input: Arc<InputState>,
    vars: HashMap<String, CString>,
    var_overrides: HashMap<String, String>,
    system_dir: CString,
    save_dir: CString,
    av: retro_system_av_info,
    av_changed: bool,
    shutdown: bool,
    username: CString,
}

thread_local! {
    static CB: RefCell<Option<CbState>> = const { RefCell::new(None) };
}

fn with_cb<R>(f: impl FnOnce(&mut CbState) -> R) -> Option<R> {
    CB.with(|c| c.borrow_mut().as_mut().map(f))
}

unsafe fn cstr(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
}

unsafe extern "C" fn cb_environment(cmd: c_uint, data: *mut c_void) -> bool {
    let cmd = cmd & !0x10000;
    match cmd {
        ENV_GET_CAN_DUPE => {
            if !data.is_null() { *(data as *mut bool) = true; }
            true
        }
        ENV_GET_OVERSCAN => {
            if !data.is_null() { *(data as *mut bool) = false; }
            true
        }
        ENV_SET_PIXEL_FORMAT => {
            let f = *(data as *const u32);
            if f > 2 { return false; }
            with_cb(|s| s.pixel_format = f);
            true
        }
        ENV_GET_SYSTEM_DIRECTORY | ENV_GET_CORE_ASSETS_DIRECTORY => {
            with_cb(|s| *(data as *mut *const c_char) = s.system_dir.as_ptr()).is_some()
        }
        ENV_GET_SAVE_DIRECTORY => with_cb(|s| *(data as *mut *const c_char) = s.save_dir.as_ptr()).is_some(),
        ENV_GET_USERNAME => with_cb(|s| *(data as *mut *const c_char) = s.username.as_ptr()).is_some(),
        ENV_GET_LANGUAGE => {
            *(data as *mut c_uint) = 0; // tiếng Anh
            true
        }
        ENV_SET_VARIABLES => {
            // Mảng {key, "Mô tả; giá_trị_mặc_định|giá_trị_2|..."} kết thúc bằng key NULL.
            let mut p = data as *const retro_variable;
            with_cb(|s| {
                while !(*p).key.is_null() {
                    let key = cstr((*p).key);
                    let desc = cstr((*p).value);
                    let default = desc.split_once("; ").map(|(_, v)| v).unwrap_or(&desc).split('|').next().unwrap_or("").to_string();
                    let val = s.var_overrides.get(&key).cloned().unwrap_or(default);
                    s.vars.insert(key, CString::new(val).unwrap_or_default());
                    p = p.add(1);
                }
            });
            true
        }
        ENV_GET_VARIABLE => {
            let v = data as *mut retro_variable;
            if v.is_null() || (*v).key.is_null() { return false; }
            let key = cstr((*v).key);
            with_cb(|s| match s.vars.get(&key) {
                Some(val) => {
                    (*v).value = val.as_ptr();
                    true
                }
                None => {
                    (*v).value = std::ptr::null();
                    false
                }
            }).unwrap_or(false)
        }
        ENV_GET_VARIABLE_UPDATE => {
            *(data as *mut bool) = false;
            true
        }
        ENV_GET_CORE_OPTIONS_VERSION => {
            *(data as *mut c_uint) = 0; // core dùng SET_VARIABLES kiểu cũ
            true
        }
        ENV_GET_INPUT_BITMASKS => true,
        ENV_GET_AUDIO_VIDEO_ENABLE => {
            if !data.is_null() { *(data as *mut i32) = 3; }
            true
        }
        ENV_GET_FASTFORWARDING => {
            if !data.is_null() { *(data as *mut bool) = false; }
            true
        }
        ENV_GET_INPUT_MAX_USERS => {
            *(data as *mut c_uint) = 4;
            true
        }
        ENV_GET_MESSAGE_INTERFACE_VERSION => {
            *(data as *mut c_uint) = 0;
            true
        }
        ENV_SET_SYSTEM_AV_INFO => {
            let av = *(data as *const retro_system_av_info);
            with_cb(|s| {
                s.av = av;
                s.av_changed = true;
            });
            true
        }
        ENV_SET_GEOMETRY => {
            let g = *(data as *const retro_game_geometry);
            with_cb(|s| {
                s.av.geometry = g;
                s.av_changed = true;
            });
            true
        }
        ENV_SHUTDOWN => {
            with_cb(|s| s.shutdown = true);
            true
        }
        ENV_SET_INPUT_DESCRIPTORS | ENV_SET_CONTROLLER_INFO | ENV_SET_MEMORY_MAPS | ENV_SET_PERFORMANCE_LEVEL
        | ENV_SET_SUPPORT_NO_GAME | ENV_SET_SERIALIZATION_QUIRKS | ENV_SET_CORE_OPTIONS_DISPLAY => true,
        ENV_SET_MESSAGE => {
            let m = data as *const retro_message;
            if !m.is_null() { log::info!("core: {}", cstr((*m).msg)); }
            true
        }
        // Không hỗ trợ: render phần cứng (OpenGL), xoay khung hình (core tự xoay), giao diện log (hàm variadic).
        _ => false,
    }
}

unsafe extern "C" fn cb_video(data: *const c_void, width: c_uint, height: c_uint, pitch: usize) {
    with_cb(|s| {
        if !data.is_null() && width > 0 && height > 0 {
            let (w, h) = (width as usize, height as usize);
            s.frame.resize(w * h * 4, 0);
            s.width = width;
            s.height = height;
            let src = data as *const u8;
            for y in 0..h {
                let row = src.add(y * pitch);
                let out = &mut s.frame[y * w * 4..(y + 1) * w * 4];
                match s.pixel_format {
                    PIXEL_XRGB8888 => {
                        let px = std::slice::from_raw_parts(row as *const u32, w);
                        for (x, p) in px.iter().enumerate() {
                            out[x * 4] = (p >> 16) as u8;
                            out[x * 4 + 1] = (p >> 8) as u8;
                            out[x * 4 + 2] = *p as u8;
                            out[x * 4 + 3] = 255;
                        }
                    }
                    PIXEL_RGB565 => {
                        let px = std::slice::from_raw_parts(row as *const u16, w);
                        for (x, p) in px.iter().enumerate() {
                            let r = ((p >> 11) & 0x1F) as u8;
                            let g = ((p >> 5) & 0x3F) as u8;
                            let b = (p & 0x1F) as u8;
                            out[x * 4] = (r << 3) | (r >> 2);
                            out[x * 4 + 1] = (g << 2) | (g >> 4);
                            out[x * 4 + 2] = (b << 3) | (b >> 2);
                            out[x * 4 + 3] = 255;
                        }
                    }
                    _ => {
                        let px = std::slice::from_raw_parts(row as *const u16, w);
                        for (x, p) in px.iter().enumerate() {
                            let r = ((p >> 10) & 0x1F) as u8;
                            let g = ((p >> 5) & 0x1F) as u8;
                            let b = (p & 0x1F) as u8;
                            out[x * 4] = (r << 3) | (r >> 2);
                            out[x * 4 + 1] = (g << 3) | (g >> 2);
                            out[x * 4 + 2] = (b << 3) | (b >> 2);
                            out[x * 4 + 3] = 255;
                        }
                    }
                }
            }
        }
        // data == NULL: khung hình trùng lặp, vẽ lại khung cũ.
        if s.width > 0 {
            if let Some(v) = s.video.as_mut() {
                v.present(&s.frame, s.width, s.height);
            }
        }
    });
}

unsafe extern "C" fn cb_audio_sample(l: i16, r: i16) {
    with_cb(|s| {
        if let Some(a) = &s.audio {
            a.push(&[l, r]);
        }
    });
}

unsafe extern "C" fn cb_audio_batch(data: *const i16, frames: usize) -> usize {
    with_cb(|s| {
        if let Some(a) = &s.audio {
            a.push(std::slice::from_raw_parts(data, frames * 2));
        }
    });
    frames
}

unsafe extern "C" fn cb_input_poll() {}

unsafe extern "C" fn cb_input_state(port: c_uint, device: c_uint, index: c_uint, id: c_uint) -> i16 {
    with_cb(|s| {
        let dev = device & 0xFF;
        match dev {
            RETRO_DEVICE_JOYPAD => {
                let mask = s.input.buttons(port as usize);
                if id == RETRO_DEVICE_ID_JOYPAD_MASK { mask as i16 } else { ((mask >> id) & 1) as i16 }
            }
            RETRO_DEVICE_ANALOG => s.input.analog(port as usize, index as usize, id as usize),
            _ => 0,
        }
    }).unwrap_or(0)
}

// ---------------- phiên chơi ----------------

pub struct StartParams {
    pub core_path: PathBuf,
    pub rom_path: PathBuf,
    pub system_dir: PathBuf,
    pub save_dir: PathBuf,
    pub sram_path: PathBuf,
    pub resume_state: Option<PathBuf>,
    pub var_overrides: HashMap<String, String>,
    pub video: Option<Box<dyn VideoSink>>,
    pub audio: Option<Arc<AudioOut>>,
    pub input: Arc<InputState>,
    /// Chạy hết tốc độ, không đồng bộ thời gian thực (dùng cho test).
    pub unthrottled: bool,
    pub max_frames: Option<u64>,
    /// Tự chụp poster sau ngần này giây chơi (None = không).
    pub poster_after: Option<(f64, PathBuf)>,
    pub on_event: Box<dyn Fn(Event) + Send>,
}

#[derive(Debug, Clone)]
pub enum Event {
    PosterSaved(PathBuf),
    Ended { seconds: i64 },
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayStatus {
    /// loading | running | paused | error | ended
    pub state: String,
    pub message: String,
    pub core_name: String,
    pub width: u32,
    pub height: u32,
    pub aspect: f32,
    pub fps: f64,
    pub frames: u64,
    pub measured_fps: f64,
}

pub enum Cmd {
    Pause,
    Resume,
    Reset,
    SaveState(PathBuf, Sender<Result<()>>),
    LoadState(PathBuf, Sender<Result<()>>),
    Screenshot(PathBuf, Sender<Result<()>>),
    Stop { resume_state: Option<PathBuf>, done: Sender<Result<()>> },
}

pub struct Session {
    pub tx: Sender<Cmd>,
    pub status: Arc<Mutex<PlayStatus>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Session {
    pub fn start(p: StartParams) -> Session {
        let (tx, rx) = channel();
        let status = Arc::new(Mutex::new(PlayStatus { state: "loading".into(), ..Default::default() }));
        let st = status.clone();
        let thread = std::thread::Builder::new()
            .name("retrokit-emu".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                let r = run_session(p, rx, &st);
                if let Err(e) = r {
                    log::error!("giả lập lỗi: {e:#}");
                    let mut s = st.lock().unwrap();
                    s.state = "error".into();
                    s.message = format!("{e:#}");
                }
            })
            .expect("spawn");
        Session { tx, status, thread: Some(thread) }
    }

    pub fn call(&self, f: impl FnOnce(Sender<Result<()>>) -> Cmd) -> Result<()> {
        let (tx, rx) = channel();
        self.tx.send(f(tx)).map_err(|_| anyhow!("game đã dừng"))?;
        rx.recv_timeout(Duration::from_secs(10)).map_err(|_| anyhow!("hết thời gian chờ"))?
    }

    pub fn join(mut self) {
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }

    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().map(|t| t.is_finished()).unwrap_or(true)
    }
}

fn write_png(path: &Path, rgba: &[u8], w: u32, h: u32) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("png.tmp");
    {
        let f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        let mut enc = png::Encoder::new(f, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()?.write_image_data(rgba)?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn run_session(mut p: StartParams, rx: Receiver<Cmd>, status: &Arc<Mutex<PlayStatus>>) -> Result<()> {
    std::fs::create_dir_all(&p.system_dir).ok();
    std::fs::create_dir_all(&p.save_dir).ok();
    let set_status = |f: &dyn Fn(&mut PlayStatus)| f(&mut status.lock().unwrap());
    CB.with(|c| {
        *c.borrow_mut() = Some(CbState {
            pixel_format: PIXEL_0RGB1555,
            frame: Vec::new(),
            width: 0,
            height: 0,
            video: p.video.take(),
            audio: p.audio.clone(),
            input: p.input.clone(),
            vars: HashMap::new(),
            var_overrides: std::mem::take(&mut p.var_overrides),
            system_dir: CString::new(p.system_dir.to_string_lossy().as_bytes()).unwrap_or_default(),
            save_dir: CString::new(p.save_dir.to_string_lossy().as_bytes()).unwrap_or_default(),
            av: Default::default(),
            av_changed: false,
            shutdown: false,
            username: CString::new("RetroKit").unwrap(),
        })
    });
    let core = unsafe { Core::load(&p.core_path)? };
    unsafe { (core.init)() };
    let mut info = retro_system_info {
        library_name: std::ptr::null(), library_version: std::ptr::null(), valid_extensions: std::ptr::null(),
        need_fullpath: false, block_extract: false,
    };
    unsafe { (core.get_system_info)(&mut info) };
    let core_name = format!("{} {}", unsafe { cstr(info.library_name) }, unsafe { cstr(info.library_version) });
    log::info!("core: {core_name}, need_fullpath={}", info.need_fullpath);

    let path_c = CString::new(p.rom_path.to_string_lossy().as_bytes())?;
    let data = if info.need_fullpath { Vec::new() } else { std::fs::read(&p.rom_path).with_context(|| format!("không đọc được ROM {}", p.rom_path.display()))? };
    let gi = retro_game_info {
        path: path_c.as_ptr(),
        data: if data.is_empty() { std::ptr::null() } else { data.as_ptr() as *const c_void },
        size: data.len(),
        meta: std::ptr::null(),
    };
    if !unsafe { (core.load_game)(&gi) } {
        unsafe { (core.deinit)() };
        CB.with(|c| *c.borrow_mut() = None);
        bail!("Core không mở được ROM này (file hỏng, sai máy, hoặc thiếu BIOS / bộ ROM gốc).");
    }
    for port in 0..2 {
        unsafe { (core.set_controller_port_device)(port, RETRO_DEVICE_JOYPAD) };
    }
    let mut av = retro_system_av_info::default();
    unsafe { (core.get_system_av_info)(&mut av) };
    with_cb(|s| s.av = av);
    if let Some(a) = &p.audio {
        a.set_input_rate(av.timing.sample_rate);
    }

    // SRAM (save trong game)
    let sram = |core: &Core| -> Option<&'static mut [u8]> {
        let size = unsafe { (core.get_memory_size)(RETRO_MEMORY_SAVE_RAM) };
        let ptr = unsafe { (core.get_memory_data)(RETRO_MEMORY_SAVE_RAM) } as *mut u8;
        if size == 0 || ptr.is_null() { None } else { Some(unsafe { std::slice::from_raw_parts_mut(ptr, size) }) }
    };
    if let (Some(mem), Ok(saved)) = (sram(&core), std::fs::read(&p.sram_path)) {
        let n = mem.len().min(saved.len());
        mem[..n].copy_from_slice(&saved[..n]);
    }
    let save_sram = |core: &Core| {
        if let Some(mem) = sram(core) {
            if mem.iter().any(|&b| b != 0) || p.sram_path.exists() {
                if let Some(d) = p.sram_path.parent() { let _ = std::fs::create_dir_all(d); }
                let _ = std::fs::write(&p.sram_path, &*mem);
            }
        }
    };
    let save_state = |core: &Core, path: &Path| -> Result<()> {
        let size = unsafe { (core.serialize_size)() };
        if size == 0 { bail!("core không hỗ trợ lưu trạng thái"); }
        let mut buf = vec![0u8; size];
        if !unsafe { (core.serialize)(buf.as_mut_ptr() as *mut c_void, size) } { bail!("lưu trạng thái thất bại"); }
        if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
        std::fs::write(path, &buf)?;
        Ok(())
    };
    let load_state = |core: &Core, path: &Path| -> Result<()> {
        let buf = std::fs::read(path).context("chưa có bản lưu")?;
        if !unsafe { (core.unserialize)(buf.as_ptr() as *const c_void, buf.len()) } { bail!("bản lưu không hợp lệ với core này"); }
        Ok(())
    };
    if let Some(rs) = &p.resume_state {
        // Chạy vài khung để core ổn định rồi mới nạp trạng thái.
        for _ in 0..2 { unsafe { (core.run)() }; }
        if let Err(e) = load_state(&core, rs) { log::warn!("không nạp được trạng thái chơi tiếp: {e:#}"); }
    }

    set_status(&|s| {
        s.state = "running".into();
        s.core_name = core_name.clone();
        s.fps = av.timing.fps;
        s.aspect = if av.geometry.aspect_ratio > 0.0 { av.geometry.aspect_ratio } else { av.geometry.base_width as f32 / av.geometry.base_height.max(1) as f32 };
        s.width = av.geometry.base_width;
        s.height = av.geometry.base_height;
    });

    let started = Instant::now();
    let mut pause_total = Duration::ZERO;
    let mut pause_start: Option<Instant> = None;
    let mut paused = false;
    let mut frames: u64 = 0;
    let mut next = Instant::now();
    let mut fps_t = Instant::now();
    let mut fps_n = 0u64;
    let mut poster_done = p.poster_after.is_none();
    let mut last_sram = Instant::now();
    let frame_dur = |fps: f64| Duration::from_secs_f64(1.0 / if fps > 1.0 { fps } else { 60.0 });
    let mut stop_reply: Option<Sender<Result<()>>> = None;

    'main: loop {
        // lệnh từ giao diện
        loop {
            let cmd = if paused { rx.recv_timeout(Duration::from_millis(50)).ok() } else { rx.try_recv().ok() };
            let Some(cmd) = cmd else {
                if paused { continue; } else { break; }
            };
            match cmd {
                Cmd::Pause => {
                    if !paused { pause_start = Some(Instant::now()); }
                    paused = true;
                    if let Some(a) = &p.audio { a.set_paused(true); }
                    set_status(&|s| s.state = "paused".into());
                }
                Cmd::Resume => {
                    if let Some(ps) = pause_start.take() { pause_total += ps.elapsed(); }
                    paused = false;
                    next = Instant::now();
                    if let Some(a) = &p.audio { a.set_paused(false); }
                    set_status(&|s| s.state = "running".into());
                    break;
                }
                Cmd::Reset => unsafe { (core.reset)() },
                Cmd::SaveState(path, r) => { let _ = r.send(save_state(&core, &path)); }
                Cmd::LoadState(path, r) => { let _ = r.send(load_state(&core, &path)); }
                Cmd::Screenshot(path, r) => {
                    let res = with_cb(|s| if s.width == 0 { Err(anyhow!("chưa có hình")) } else { write_png(&path, &s.frame, s.width, s.height) }).unwrap_or_else(|| Err(anyhow!("chưa chạy")));
                    let _ = r.send(res);
                }
                Cmd::Stop { resume_state, done } => {
                    if let Some(rs) = resume_state {
                        if let Err(e) = save_state(&core, &rs) { log::warn!("không lưu được trạng thái chơi tiếp: {e:#}"); }
                    }
                    stop_reply = Some(done);
                    break 'main;
                }
            }
        }
        if paused { continue; }

        unsafe { (core.run)() };
        frames += 1;
        fps_n += 1;
        let (shutdown, av_changed, av_now) = with_cb(|s| {
            let c = s.av_changed;
            s.av_changed = false;
            (s.shutdown, c, s.av)
        }).unwrap_or((true, false, av));
        if av_changed {
            if let Some(a) = &p.audio { a.set_input_rate(av_now.timing.sample_rate); }
            set_status(&|s| {
                s.fps = av_now.timing.fps;
                if av_now.geometry.aspect_ratio > 0.0 { s.aspect = av_now.geometry.aspect_ratio; }
            });
        }
        if shutdown || p.max_frames.map(|m| frames >= m).unwrap_or(false) {
            break;
        }
        if fps_t.elapsed() >= Duration::from_secs(1) {
            let m = fps_n as f64 / fps_t.elapsed().as_secs_f64();
            let (w, h) = with_cb(|s| (s.width, s.height)).unwrap_or((0, 0));
            set_status(&|s| { s.frames = frames; s.measured_fps = m; s.width = w; s.height = h; });
            fps_n = 0;
            fps_t = Instant::now();
        }
        if !poster_done {
            if let Some((secs, path)) = &p.poster_after {
                if frames as f64 >= secs * av_now.timing.fps.max(1.0) {
                    poster_done = true;
                    let ok = with_cb(|s| write_png(path, &s.frame, s.width, s.height)).map(|r| r.is_ok()).unwrap_or(false);
                    if ok { (p.on_event)(Event::PosterSaved(path.clone())); }
                }
            }
        }
        if last_sram.elapsed() > Duration::from_secs(30) {
            save_sram(&core);
            last_sram = Instant::now();
        }
        // nhịp khung hình: theo fps của core, chỉnh nhẹ theo bộ đệm âm thanh
        if !p.unthrottled {
            let mut dur = frame_dur(av_now.timing.fps);
            if let Some(a) = &p.audio {
                dur = dur.mul_f64(a.pacing_factor());
            }
            next += dur;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else if now - next > Duration::from_millis(100) {
                next = now; // tụt quá xa (máy chậm): bỏ qua, không cố đuổi
            }
        }
    }
    if let Some(ps) = pause_start.take() { pause_total += ps.elapsed(); }
    let played = started.elapsed().saturating_sub(pause_total);

    save_sram(&core);
    unsafe {
        (core.unload_game)();
        (core.deinit)();
    }
    CB.with(|c| *c.borrow_mut() = None);
    drop(core);
    set_status(&|s| { s.state = "ended".into(); s.frames = frames; });
    (p.on_event)(Event::Ended { seconds: played.as_secs() as i64 });
    if let Some(r) = stop_reply { let _ = r.send(Ok(())); }
    Ok(())
}

/// Ảnh khung hình hiện tại (dùng cho test).
pub fn last_frame_stats(frame: &[u8]) -> (usize, usize) {
    let nonblack = frame.chunks(4).filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 30).count();
    (nonblack, frame.len() / 4)
}
