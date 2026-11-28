//! Bộ máy dùng chung cho giao diện: cấu hình, thư viện, quét nền, phiên chơi đang chạy.

use crate::audio::{self, AudioOut};
use crate::cores;
use crate::input::InputState;
use crate::libretro::frontend::{Cmd, Event, PlayStatus, Session, StartParams};
use crate::library::{self, Filter, Game, Library, ScanReport};
use crate::sources::{self, SourceCfg};
use crate::systems;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Dữ liệu lâu dài: thư viện, save, poster, core đã tải.
    pub data_dir: String,
    /// Bộ nhớ đệm: ROM tải từ cloud, ROM giải nén.
    pub cache_dir: String,
    /// metadata.sqlite (thể loại, số người chơi...).
    #[serde(default)]
    pub metadata: Option<String>,
    /// Thư mục core đóng gói sẵn (iOS / bản offline).
    #[serde(default)]
    pub bundled_cores: Option<String>,
    #[serde(default)]
    pub sources: Vec<SourceCfg>,
    /// Tự chụp poster sau bao nhiêu giây chơi (mặc định 20).
    #[serde(default)]
    pub poster_after_secs: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStatus {
    pub running: bool,
    pub message: String,
    pub report: Option<ScanReport>,
    pub generation: u64,
}

/// Phiên đang chuẩn bị/chạy. `None` trong mutex + cờ `cancelled` = đã bị huỷ trước khi kịp chạy.
struct Slot {
    session: Option<Session>,
    cancelled: bool,
}

struct Active {
    game_id: i64,
    status: Arc<Mutex<PlayStatus>>,
    session: Arc<Mutex<Slot>>,
    _audio: Option<audio::device::Device>,
}

pub struct Engine {
    pub cfg: Mutex<Config>,
    pub lib: Library,
    scan: Arc<Mutex<ScanStatus>>,
    active: Mutex<Option<Active>>,
    /// Chỉ một luồng chuẩn bị (tải core/ROM) tại một thời điểm.
    prep: Mutex<()>,
    pub input: Arc<InputState>,
    audio: Arc<AudioOut>,
}

static ENGINE: OnceLock<Engine> = OnceLock::new();

pub fn get() -> Result<&'static Engine> {
    ENGINE.get().ok_or_else(|| anyhow!("chưa gọi rk_init"))
}

pub fn init(cfg: Config) -> Result<&'static Engine> {
    if let Some(e) = ENGINE.get() {
        *e.cfg.lock().unwrap() = cfg;
        return Ok(e);
    }
    let data = PathBuf::from(&cfg.data_dir);
    let lib = Library::open(&data, cfg.metadata.as_deref().map(Path::new))?;
    let e = Engine {
        cfg: Mutex::new(cfg),
        lib,
        scan: Arc::new(Mutex::new(ScanStatus::default())),
        active: Mutex::new(None),
        prep: Mutex::new(()),
        input: Arc::new(InputState::new()),
        audio: Arc::new(AudioOut::new()),
    };
    let _ = ENGINE.set(e);
    Ok(ENGINE.get().unwrap())
}

impl Engine {
    pub fn data_dir(&self) -> PathBuf { PathBuf::from(&self.cfg.lock().unwrap().data_dir) }

    pub fn set_sources(&self, s: Vec<SourceCfg>) { self.cfg.lock().unwrap().sources = s; }

    // ---------- quét ----------
    pub fn scan_start(&'static self) {
        {
            let mut st = self.scan.lock().unwrap();
            if st.running { return; }
            st.running = true;
            st.message = "Bắt đầu quét…".into();
        }
        let srcs = self.cfg.lock().unwrap().sources.clone();
        let st = self.scan.clone();
        std::thread::spawn(move || {
            let rep = self.lib.scan(&srcs, &mut |m| st.lock().unwrap().message = m.to_string());
            let mut s = st.lock().unwrap();
            s.running = false;
            s.message = format!("{} game", rep.identified);
            s.report = Some(rep);
            s.generation += 1;
        });
    }

    pub fn scan_status(&self) -> ScanStatus { self.scan.lock().unwrap().clone() }

    pub fn query(&self, f: &Filter) -> Result<Vec<Game>> { self.lib.query(f) }

    // ---------- chơi ----------
    pub fn play_start(&'static self, id: i64, resume: bool) -> Result<()> {
        self.play_stop(true).ok();
        let game = self.lib.get(id)?;
        let sys = game.system.as_deref().and_then(systems::get).ok_or_else(|| anyhow!("Chưa rõ game này của máy nào"))?;
        let status = Arc::new(Mutex::new(PlayStatus { state: "loading".into(), message: "Đang chuẩn bị…".into(), ..Default::default() }));
        let session = Arc::new(Mutex::new(Slot { session: None, cancelled: false }));
        self.input.reset_devices();
        let audio_dev = audio::device::start(self.audio.clone()).map_err(|e| log::warn!("không mở được âm thanh: {e:#}")).ok();
        self.audio.set_paused(false);
        *self.active.lock().unwrap() = Some(Active { game_id: id, status: status.clone(), session: session.clone(), _audio: audio_dev });

        std::thread::spawn(move || {
            let _prep = self.prep.lock().unwrap_or_else(|e| e.into_inner());
            if session.lock().unwrap().cancelled { return; }
            let r = self.prepare_and_run(&game, sys, resume, &status, &session);
            if let Err(e) = r {
                let mut s = status.lock().unwrap();
                s.state = "error".into();
                s.message = format!("{e:#}");
            }
        });
        Ok(())
    }

    fn prepare_and_run(&'static self, g: &Game, sys: &'static systems::System, resume: bool,
                       status: &Arc<Mutex<PlayStatus>>, session: &Arc<Mutex<Slot>>) -> Result<()> {
        let set = |m: String| status.lock().unwrap().message = m;
        let (data, cache, bundled, srcs, poster_after) = {
            let c = self.cfg.lock().unwrap();
            (PathBuf::from(&c.data_dir), PathBuf::from(&c.cache_dir), c.bundled_cores.clone().map(PathBuf::from), c.sources.clone(), c.poster_after_secs.unwrap_or(20.0))
        };
        set(format!("Đang chuẩn bị core {}…", sys.core));
        let core = cores::ensure(sys.core, bundled.as_deref(), &data.join("cores"), &mut |got, total| {
            set(if total > 0 { format!("Đang tải core {} {}%", sys.core, got * 100 / total) } else { format!("Đang tải core {} {} KB", sys.core, got / 1024) });
        })?;
        set("Đang đọc ROM…".into());
        let mut rom = sources::local_path(&srcs, &g.path, g.size as u64, &cache.join("roms"), &mut |got, total| {
            set(if total > 0 { format!("Đang tải ROM {}%", got * 100 / total) } else { format!("Đang tải ROM {} KB", got / 1024) });
        })?;
        if sys.id == "arcade" && g.path.starts_with("s3:") {
            // bộ ROM gốc + BIOS phải nằm cùng thư mục
            let dir_key = &g.path[..g.path.rfind('/').map(|i| i + 1).unwrap_or(0)];
            for extra in [g.parent.as_deref(), g.bios.as_deref()].into_iter().flatten() {
                let k = format!("{dir_key}{extra}.zip");
                if let Err(e) = sources::local_path(&srcs, &k, 0, &cache.join("roms"), &mut |_, _| {}) {
                    log::warn!("không tải được {k}: {e:#}");
                }
            }
        }
        if systems::ext_of(&g.file_name) == "zip" && !sys.keep_zip {
            set("Đang giải nén ROM…".into());
            rom = extract_rom(&rom, g.rom_name.as_deref(), sys, &cache.join("extract"))?;
        } else if !sys.exts.is_empty() && !sys.exts.contains(&systems::ext_of(&g.file_name).as_str()) && sys.id != "arcade" {
            // .bin của Master System / GBC...: lõi phân biệt máy theo đuôi
            let fixed = cache.join("extract").join(format!("{}.{}", g.id, sys.exts[0]));
            std::fs::create_dir_all(fixed.parent().unwrap())?;
            std::fs::copy(&rom, &fixed)?;
            rom = fixed;
        }
        let mut overrides = core_overrides(sys.core);
        if sys.id == "arcade" && systems::mix_parse(&g.file_name).is_some() {
            // Bản MIX: FBNeo chỉ nhận ROM đã sửa khi nó nằm ở <system>/fbneo/patched/<tênbộrom>.zip và bật "Allow patched romsets".
            if let Some(rn) = g.rom_name.as_deref() {
                let dst = data.join("system").join("fbneo").join("patched").join(format!("{rn}.zip"));
                std::fs::create_dir_all(dst.parent().unwrap())?;
                let same = std::fs::metadata(&dst).map(|m| m.len() == std::fs::metadata(&rom).map(|r| r.len()).unwrap_or(0)).unwrap_or(false);
                if !same { std::fs::copy(&rom, &dst)?; }
                rom = dst;
                overrides.insert("fbneo-allow-patched-romsets".into(), "enabled".into());
            }
        }
        let gdir = library::game_dir(&data, g);
        let poster = gdir.join("poster.png");
        let resume_path = gdir.join("resume.state");
        let started_at = crate::util::now();
        let id = g.id;
        let video: Box<dyn crate::video::VideoSink> = {
            #[cfg(target_os = "android")]
            { Box::new(crate::video::android::WindowSink::new()) }
            #[cfg(not(target_os = "android"))]
            { Box::new(crate::video::shared().clone()) }
        };
        let params = StartParams {
            core_path: core,
            rom_path: rom,
            system_dir: data.join("system"),
            save_dir: gdir.clone(),
            sram_path: gdir.join("save.srm"),
            resume_state: if resume && resume_path.exists() { Some(resume_path) } else { None },
            var_overrides: overrides,
            video: Some(video),
            audio: Some(self.audio.clone()),
            input: self.input.clone(),
            unthrottled: false,
            max_frames: None,
            poster_after: if g.poster.is_none() { Some((poster_after, poster)) } else { None },
            on_event: Box::new(move |ev| {
                let Ok(e) = get() else { return };
                match ev {
                    Event::PosterSaved(p) => { let _ = e.lib.set_poster(id, &p.to_string_lossy()); }
                    Event::Ended { seconds } => { let _ = e.lib.record_play(id, started_at, seconds.max(1)); }
                }
            }),
        };
        // Khởi động phiên dưới khoá: nếu người dùng đã thoát trong lúc chuẩn bị thì không chạy nữa.
        let mut slot = session.lock().unwrap();
        if slot.cancelled {
            log::info!("huỷ chạy game {id}: đã thoát trong lúc chuẩn bị");
            return Ok(());
        }
        let s = Session::start(params);
        // trạng thái của phiên thay cho trạng thái chuẩn bị
        let st = s.status.clone();
        slot.session = Some(s);
        drop(slot);
        std::thread::spawn({
            let status = status.clone();
            move || loop {
                let v = st.lock().unwrap().clone();
                let done = v.state == "ended" || v.state == "error";
                *status.lock().unwrap() = v;
                if done { break; }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        });
        Ok(())
    }

    pub fn play_status(&self) -> Option<(i64, PlayStatus)> {
        self.active.lock().unwrap().as_ref().map(|a| (a.game_id, a.status.lock().unwrap().clone()))
    }

    fn with_session<R>(&self, f: impl FnOnce(&Session, i64) -> Result<R>) -> Result<R> {
        let a = self.active.lock().unwrap();
        let a = a.as_ref().ok_or_else(|| anyhow!("không có game đang chạy"))?;
        let s = a.session.lock().unwrap();
        let s = s.session.as_ref().ok_or_else(|| anyhow!("game chưa chạy xong bước chuẩn bị"))?;
        f(s, a.game_id)
    }

    pub fn play_cmd(&self, cmd: &str, slot: i64) -> Result<String> {
        let data = self.data_dir();
        let gdir = |id: i64| data.join("games").join(id.to_string());
        match cmd {
            "pause" => self.with_session(|s, _| { s.tx.send(Cmd::Pause).ok(); Ok("ok".into()) }),
            "resume" => self.with_session(|s, _| { s.tx.send(Cmd::Resume).ok(); Ok("ok".into()) }),
            "reset" => self.with_session(|s, _| { s.tx.send(Cmd::Reset).ok(); Ok("ok".into()) }),
            "save" => self.with_session(|s, id| s.call(|r| Cmd::SaveState(gdir(id).join(format!("slot{slot}.state")), r)).map(|_| "Đã lưu".into())),
            "load" => self.with_session(|s, id| s.call(|r| Cmd::LoadState(gdir(id).join(format!("slot{slot}.state")), r)).map(|_| "Đã tải bản lưu".into())),
            "poster" => self.with_session(|s, id| {
                let p = gdir(id).join("poster.png");
                s.call(|r| Cmd::Screenshot(p.clone(), r))?;
                self.lib.set_poster(id, &p.to_string_lossy())?;
                Ok("Đã đặt làm ảnh bìa".into())
            }),
            "stop" => self.play_stop(true).map(|_| "ok".into()),
            "quit" => self.play_stop(false).map(|_| "ok".into()),
            _ => bail!("lệnh không hợp lệ: {cmd}"),
        }
    }

    /// Dừng game. save_resume: lưu trạng thái để lần sau "Chơi tiếp".
    pub fn play_stop(&self, save_resume: bool) -> Result<()> {
        let Some(a) = self.active.lock().unwrap().take() else { return Ok(()) };
        let sess = {
            let mut slot = a.session.lock().unwrap();
            slot.cancelled = true;
            slot.session.take()
        };
        if let Some(s) = sess {
            let rs = if save_resume { Some(self.data_dir().join("games").join(a.game_id.to_string()).join("resume.state")) } else { None };
            let ok = s.call(|r| Cmd::Stop { resume_state: rs.clone(), done: r }).is_ok();
            s.join();
            if ok && save_resume {
                let _ = self.lib.set_resume(a.game_id, rs.map(|p| p.exists()).unwrap_or(false));
            }
        }
        self.audio.set_paused(true);
        Ok(())
    }
}

/// Tuỳ chọn core khác mặc định.
fn core_overrides(core: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    if core == "gambatte" {
        m.insert("gambatte_gb_colorization".into(), "auto".into());
    }
    m
}

/// Lấy file ROM trong zip (cho các core không tự đọc zip).
pub fn extract_rom(zip_path: &Path, inner: Option<&str>, sys: &systems::System, out_dir: &Path) -> Result<PathBuf> {
    let f = std::fs::File::open(zip_path)?;
    let mut z = zip::ZipArchive::new(f).context("file zip hỏng")?;
    let mut pick = None;
    for i in 0..z.len() {
        let n = z.by_index(i)?.name().to_string();
        let leaf = n.rsplit('/').next().unwrap_or(&n).to_string();
        if inner.map(|x| x == leaf).unwrap_or(false) { pick = Some((i, leaf)); break; }
        if pick.is_none() && (sys.exts.contains(&systems::ext_of(&leaf).as_str()) || systems::ext_of(&leaf) == "bin") {
            pick = Some((i, leaf));
        }
    }
    let (i, leaf) = pick.ok_or_else(|| anyhow!("trong zip không có file ROM của {}", sys.name))?;
    let key = format!("{:08x}", crc32fast::hash(zip_path.to_string_lossy().as_bytes()));
    let dir = out_dir.join(key);
    std::fs::create_dir_all(&dir)?;
    // đổi đuôi .bin theo máy để lõi nhận đúng
    let leaf = if systems::ext_of(&leaf) == "bin" && !sys.exts.is_empty() { format!("{}.{}", systems::base_of(&leaf), sys.exts[0]) } else { leaf };
    let dest = dir.join(&leaf);
    if !dest.exists() {
        let mut e = z.by_index(i)?;
        let mut buf = Vec::with_capacity(e.size() as usize);
        e.read_to_end(&mut buf)?;
        std::fs::write(&dest, buf)?;
    }
    Ok(dest)
}
