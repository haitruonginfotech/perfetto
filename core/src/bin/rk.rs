//! Công cụ dòng lệnh để thử lõi trên máy tính:
//!   rk scan <thư mục ROM> [--data <thư mục dữ liệu>] [--meta <metadata.sqlite>]   quét + thống kê nhận diện
//!   rk query '<json bộ lọc>' [--data ...]                                       in danh sách game
//!   rk play <id game> [--frames N] [--data ...]                                 chạy không màn hình, lưu poster

use retrokit::engine::{self, Config};
use retrokit::library::Filter;
use retrokit::sources::SourceCfg;
use std::collections::BTreeMap;

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() -> anyhow::Result<()> {
    retrokit::init_logging();
    let args: Vec<String> = std::env::args().collect();
    let data = opt(&args, "--data").unwrap_or_else(|| "/tmp/rk-data".into());
    let meta = opt(&args, "--meta");
    let cmd = args.get(1).map(String::as_str).unwrap_or("");
    let sources = if cmd == "scan" {
        vec![SourceCfg::Dir { id: "dir".into(), name: "ROM".into(), path: args.get(2).cloned().unwrap_or_default() }]
    } else { vec![] };
    let e = engine::init(Config {
        data_dir: data.clone(), cache_dir: format!("{data}/cache"), metadata: meta, bundled_cores: None, sources, poster_after_secs: Some(5.0),
    })?;
    match cmd {
        "scan" => {
            let t = std::time::Instant::now();
            let rep = e.lib.scan(&e.cfg.lock().unwrap().sources.clone(), &mut |m| eprint!("\r{m:60}"));
            eprintln!();
            println!("{}", serde_json::to_string_pretty(&rep)?);
            println!("thời gian quét: {:.1}s", t.elapsed().as_secs_f64());
            let all = e.lib.query(&Filter { limit: Some(5000), ..Default::default() })?;
            let mut by: BTreeMap<String, (usize, usize, usize, usize)> = BTreeMap::new();
            for g in &all {
                let k = by.entry(g.system.clone().unwrap_or("?".into())).or_default();
                k.0 += 1;
                if g.genre.is_some() { k.1 += 1; }
                if g.players.is_some() { k.2 += 1; }
                if g.crc.is_some() { k.3 += 1; }
            }
            println!("{:<8} {:>6} {:>9} {:>9} {:>6}", "máy", "game", "thể loại", "số người", "CRC");
            for (k, v) in by { println!("{:<8} {:>6} {:>9} {:>9} {:>6}", k, v.0, v.1, v.2, v.3); }
            println!("{}", serde_json::to_string(&e.lib.facets()?)?);
        }
        "query" => {
            let f: Filter = serde_json::from_str(args.get(2).map(String::as_str).unwrap_or("{}"))?;
            for g in e.lib.query(&f)? {
                println!("{:>5} {:<7} {:<45} {:<18} {:?}p {}", g.id, g.system.unwrap_or_default(), g.title, g.genre_key.unwrap_or_default(), g.players, g.file_name);
            }
        }
        "play" => {
            let id: i64 = args[2].parse()?;
            let secs: u64 = opt(&args, "--secs").and_then(|v| v.parse().ok()).unwrap_or(8);
            e.play_start(id, false)?;
            for _ in 0..secs * 4 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if let Some((_, s)) = e.play_status() {
                    eprint!("\r{:8} {:50} {}x{} {:.1} fps", s.state, s.message, s.width, s.height, s.measured_fps);
                    if s.state == "error" { eprintln!(); anyhow::bail!("{}", s.message); }
                }
            }
            eprintln!();
            println!("{}", e.play_cmd("poster", 0)?);
            e.play_stop(true)?;
            let g = e.lib.get(id)?;
            println!("{}", serde_json::to_string_pretty(&g)?);
        }
        _ => eprintln!("dùng: rk scan <thư mục> | rk query '<json>' | rk play <id> [--secs N]  [--data d] [--meta m]"),
    }
    Ok(())
}
