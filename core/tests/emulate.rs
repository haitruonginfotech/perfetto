//! Chạy core libretro thật (tải từ buildbot, bản Linux x86_64) với ROM thử, không cần màn hình.
//! Cần mạng. Chạy: RETROKIT_TEST_ROMS=<thư mục ROM thử> cargo test --release --test emulate -- --nocapture
//! Thư mục ROM thử cần: nes/nestest.nes, gba/arm.gba, misc/cpu_instrs.gb, misc/snes_red.sfc (sinh bằng tools/make_test_roms.py)

use retrokit::audio::AudioOut;
use retrokit::input::InputState;
use retrokit::libretro::frontend::{Cmd, Event, Session, StartParams};
use retrokit::video::Headless;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

fn roms() -> Option<PathBuf> {
    std::env::var("RETROKIT_TEST_ROMS").ok().map(PathBuf::from).filter(|p| p.exists())
}

fn run(core: &str, rom: &str, frames: u64) -> (Headless, Vec<Event>, PathBuf, String) {
    let base = PathBuf::from(std::env::var("RETROKIT_TEST_CACHE").unwrap_or_else(|_| "/tmp/retrokit-test".into()));
    let core_path = retrokit::cores::ensure(core, None, &base.join("cores"), &mut |_, _| {}).expect("tải core");
    let work = base.join("run").join(core);
    let _ = std::fs::remove_dir_all(&work);
    let video = Headless::default();
    let events = Arc::new(Mutex::new(Vec::new()));
    let ev2 = events.clone();
    let poster = work.join("poster.png");
    let s = Session::start(StartParams {
        core_path,
        rom_path: roms().unwrap().join(rom),
        system_dir: work.join("system"),
        save_dir: work.clone(),
        sram_path: work.join("save.srm"),
        resume_state: None,
        var_overrides: Default::default(),
        video: Some(Box::new(video.clone())),
        audio: Some(Arc::new(AudioOut::new())),
        input: Arc::new(InputState::new()),
        unthrottled: true,
        max_frames: Some(frames),
        poster_after: Some((1.0, poster.clone())),
        on_event: Box::new(move |e| ev2.lock().unwrap().push(e)),
    });
    // lưu / nạp trạng thái giữa chừng
    std::thread::sleep(std::time::Duration::from_millis(40));
    let st = work.join("slot1.state");
    let (tx, rx) = channel();
    let saved = if s.tx.send(Cmd::SaveState(st.clone(), tx)).is_ok() { rx.recv().ok().map(|r| r.is_ok()).unwrap_or(false) } else { false };
    if saved {
        let (tx, rx) = channel();
        if s.tx.send(Cmd::LoadState(st.clone(), tx)).is_ok() {
            assert!(rx.recv().unwrap().is_ok(), "nạp trạng thái");
        }
    }
    let status = s.status.clone();
    s.join();
    let st = status.lock().unwrap().clone();
    let ev = events.lock().unwrap().clone();
    (video, ev, poster, format!("{} state={} msg={} {}x{} fps={:.2} saved={}", st.core_name, st.state, st.message, st.width, st.height, st.fps, saved))
}

fn check(core: &str, rom: &str, min_nonblack: f64) {
    if roms().is_none() {
        eprintln!("bỏ qua: chưa đặt RETROKIT_TEST_ROMS");
        return;
    }
    let (video, ev, poster, info) = run(core, rom, 3000);
    let (frame, w, h) = video.0.lock().unwrap().clone();
    let (nb, total) = retrokit::libretro::frontend::last_frame_stats(&frame);
    eprintln!("{core:16} {rom:22} {info} khung {w}x{h} sáng={:.0}% poster={}", nb as f64 * 100.0 / total.max(1) as f64, poster.exists());
    assert!(w > 0 && h > 0, "{core}: không có khung hình");
    assert!(nb as f64 / total as f64 >= min_nonblack, "{core}: khung hình gần như đen");
    assert!(poster.exists(), "{core}: không chụp poster");
    assert!(ev.iter().any(|e| matches!(e, Event::Ended { .. })), "{core}: không có sự kiện kết thúc");
    assert!(info.contains("saved=true"), "{core}: lưu trạng thái thất bại");
}

#[test] fn nes() { check("fceumm", "nes/nestest.nes", 0.01); }
#[test] fn gba() { check("mgba", "gba/arm.gba", 0.3); }
#[test] fn gb() { check("gambatte", "misc/cpu_instrs.gb", 0.3); }
#[test] fn snes() { check("snes9x", "misc/snes_red.sfc", 0.5); }
