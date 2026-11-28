//! Thư viện game (SQLite): quét nguồn, nhận diện máy + CRC, tra thể loại / số người chơi, bộ lọc,
//! yêu thích, lịch sử chơi, poster, trạng thái "chơi tiếp".

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::sources::{self, Item, SourceCfg};
use crate::systems::{self, System};
use crate::util::{self, now, ZIP_TAIL};

pub struct Library {
    db: Mutex<Connection>,
    meta: Mutex<Option<Connection>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: i64,
    pub path: String,
    pub source: String,
    pub file_name: String,
    pub size: i64,
    pub crc: Option<String>,
    pub system: Option<String>,
    pub title: String,
    pub genre: Option<String>,
    pub genre_key: Option<String>,
    pub players: Option<i64>,
    pub year: Option<String>,
    pub developer: Option<String>,
    pub rom_name: Option<String>,
    pub parent: Option<String>,
    pub bios: Option<String>,
    pub favorite: bool,
    pub last_played: Option<i64>,
    pub play_count: i64,
    pub play_seconds: i64,
    pub poster: Option<String>,
    pub has_resume: bool,
    /// Phiên bản: vùng / bản sửa / bootleg, vd "USA", "bootleg, Asia TW 930223".
    pub variant: Option<String>,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Filter {
    pub system: Option<String>,
    pub genre: Option<String>,
    /// 1 = chỉ 1 người chơi, 2 = chơi được 2 người trở lên.
    pub players: Option<i64>,
    pub favorite: bool,
    /// Chỉ game đã chơi (lịch sử).
    pub played: bool,
    pub search: Option<String>,
    /// title | recent | played | year
    pub sort: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub sources: Vec<SourceReport>,
    pub total: usize,
    pub identified: usize,
    pub with_meta: usize,
    pub added: usize,
    pub removed: usize,
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceReport {
    pub id: String,
    pub name: String,
    pub files: usize,
    pub error: Option<String>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS games (
  id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, source TEXT, file_name TEXT, size INTEGER, mtime INTEGER,
  crc TEXT, system TEXT, system_override TEXT, title TEXT, genre TEXT, genre_key TEXT, players INTEGER, year TEXT, developer TEXT,
  rom_name TEXT, parent TEXT, bios TEXT, variant TEXT, favorite INTEGER NOT NULL DEFAULT 0, last_played INTEGER,
  play_count INTEGER NOT NULL DEFAULT 0, play_seconds INTEGER NOT NULL DEFAULT 0, poster TEXT,
  has_resume INTEGER NOT NULL DEFAULT 0, hidden INTEGER NOT NULL DEFAULT 0, added_at INTEGER, present INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX IF NOT EXISTS games_system ON games(system);
CREATE INDEX IF NOT EXISTS games_genre ON games(genre_key);
CREATE INDEX IF NOT EXISTS games_last ON games(last_played);
CREATE TABLE IF NOT EXISTS sessions (id INTEGER PRIMARY KEY, game_id INTEGER, started_at INTEGER, seconds INTEGER);
";

const COLS: &str = "id, path, source, file_name, size, crc, COALESCE(system_override, system), title, genre, genre_key, players, year,
  developer, rom_name, parent, bios, favorite, last_played, play_count, play_seconds, poster, has_resume, variant";

fn row_to_game(r: &rusqlite::Row) -> rusqlite::Result<Game> {
    Ok(Game {
        id: r.get(0)?, path: r.get(1)?, source: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
        file_name: r.get::<_, Option<String>>(3)?.unwrap_or_default(), size: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
        crc: r.get(5)?, system: r.get(6)?, title: r.get::<_, Option<String>>(7)?.unwrap_or_default(), genre: r.get(8)?,
        genre_key: r.get(9)?, players: r.get(10)?, year: r.get(11)?, developer: r.get(12)?, rom_name: r.get(13)?,
        parent: r.get(14)?, bios: r.get(15)?, favorite: r.get::<_, i64>(16)? != 0, last_played: r.get(17)?,
        play_count: r.get(18)?, play_seconds: r.get(19)?, poster: r.get(20)?, has_resume: r.get::<_, i64>(21)? != 0,
        variant: r.get(22)?,
    })
}

/// Kết quả nhận diện một file.
#[derive(Debug, Default)]
struct Ident {
    system: Option<&'static System>,
    crc: Option<String>,
    rom_name: Option<String>,
    file_name: Option<String>,
}

#[derive(Debug, Default)]
struct Meta {
    title: Option<String>,
    variant: Option<String>,
    genre: Option<String>,
    genre_key: Option<String>,
    players: Option<i64>,
    year: Option<String>,
    developer: Option<String>,
    parent: Option<String>,
    bios: Option<String>,
}

impl Library {
    pub fn open(data_dir: &Path, metadata: Option<&Path>) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let db = Connection::open(data_dir.join("library.sqlite"))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
        db.execute_batch(SCHEMA)?;
        // nâng cấp CSDL cũ
        let _ = db.execute("ALTER TABLE games ADD COLUMN variant TEXT", []);
        let meta = match metadata {
            Some(p) if p.exists() => Some(Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?),
            _ => None,
        };
        Ok(Library { db: Mutex::new(db), meta: Mutex::new(meta) })
    }

    // ---------------- quét ----------------

    pub fn scan(&self, srcs: &[SourceCfg], progress: &mut dyn FnMut(&str)) -> ScanReport {
        let mut rep = ScanReport::default();
        let mut seen: HashSet<String> = HashSet::new();
        let mut items: Vec<(String, Item)> = Vec::new();
        for s in srcs {
            progress(&format!("Đang quét {}…", s.name()));
            let mut sr = SourceReport { id: s.id().into(), name: s.name().into(), ..Default::default() };
            let name = s.name().to_string();
            match sources::list(s, &mut |n| progress(&format!("{name}: {n} file"))) {
                Ok(list) => {
                    sr.files = list.len();
                    for it in list {
                        items.push((s.id().to_string(), it));
                    }
                }
                Err(e) => sr.error = Some(format!("{e:#}")),
            }
            rep.sources.push(sr);
        }
        rep.total = items.len();
        let existing: HashMap<String, (i64, i64)> = {
            let db = self.db.lock().unwrap();
            let mut st = db.prepare("SELECT path, size, mtime FROM games").unwrap();
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, Option<i64>>(1)?.unwrap_or(-1), r.get::<_, Option<i64>>(2)?.unwrap_or(0)))))
                .unwrap().flatten().collect();
            rows
        };
        let bios_names = self.bios_names();
        let t0 = now();
        for (i, (src_id, it)) in items.iter().enumerate() {
            if i % 25 == 0 {
                progress(&format!("Đang nhận diện… {}/{}", i, items.len()));
            }
            seen.insert(it.key.clone());
            if let Some((size, mtime)) = existing.get(&it.key) {
                if *size == it.size as i64 && *mtime == it.mtime {
                    continue; // không đổi: giữ nguyên
                }
            }
            let mut id = self.identify(srcs, it);
            id.file_name = Some(it.name.clone());
            let meta = self.lookup(&id);
            if id.system.map(|s| s.id) == Some("arcade") {
                if let Some(rn) = &id.rom_name {
                    if bios_names.contains(rn) {
                        continue; // file BIOS (neogeo.zip...): không hiện như game, nhưng vẫn phải nằm cùng thư mục
                    }
                }
            }
            let mut title = meta.title.clone().unwrap_or_else(|| systems::clean_title(&it.name));
            let mut variant = meta.variant.clone().or_else(|| tags_of(systems::base_of(&it.name)));
            if id.system.map(|s| s.id) == Some("arcade") {
                if let Some((_, desc)) = systems::mix_parse(&it.name) {
                    title = if desc.is_empty() { format!("MIX {title}") } else { format!("MIX {title} – {desc}") };
                    variant = Some("MIX".into());
                }
            }
            let db = self.db.lock().unwrap();
            let r = db.execute(
                "INSERT INTO games (path, source, file_name, size, mtime, crc, system, title, genre, genre_key, players, year, developer,
                    rom_name, parent, bios, added_at, variant, present)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,1)
                 ON CONFLICT(path) DO UPDATE SET source=?2, file_name=?3, size=?4, mtime=?5, crc=?6, system=?7, title=?8, genre=?9,
                    genre_key=?10, players=?11, year=?12, developer=?13, rom_name=?14, parent=?15, bios=?16, variant=?18, present=1",
                params![it.key, src_id, it.name, it.size as i64, it.mtime, id.crc, id.system.map(|s| s.id), title, meta.genre,
                    meta.genre_key, meta.players, meta.year, meta.developer, id.rom_name, meta.parent, meta.bios, t0, variant],
            );
            if r.is_ok() && !existing.contains_key(&it.key) {
                rep.added += 1;
            }
        }
        // Đánh dấu file không còn (giữ lịch sử / yêu thích nếu cắm lại USB).
        {
            let db = self.db.lock().unwrap();
            let scanned: HashSet<&str> = srcs.iter().filter(|s| !rep.sources.iter().any(|r| r.id == s.id() && r.error.is_some())).map(|s| s.id()).collect();
            let mut st = db.prepare("SELECT id, path, source FROM games WHERE present=1").unwrap();
            let gone: Vec<i64> = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)))
                .unwrap().flatten()
                .filter(|(_, p, s)| !seen.contains(p) && s.as_deref().map(|s| scanned.contains(s) || !srcs.iter().any(|x| x.id() == s)).unwrap_or(true))
                .map(|(id, _, _)| id).collect();
            for id in &gone {
                let _ = db.execute("UPDATE games SET present=0 WHERE id=?1", [id]);
            }
            rep.removed = gone.len();
            rep.identified = db.query_row("SELECT COUNT(*) FROM games WHERE present=1 AND system IS NOT NULL", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize;
            rep.with_meta = db.query_row("SELECT COUNT(*) FROM games WHERE present=1 AND (genre IS NOT NULL OR players IS NOT NULL)", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize;
        }
        progress("Xong");
        rep
    }

    fn bios_names(&self) -> HashSet<String> {
        let mut out: HashSet<String> = ["neogeo", "pgm", "isgsm", "nmk004", "skns", "decocass", "cchip", "ym2608", "bubsys", "midssio", "namcoc69", "namcoc70", "namcoc75", "coleco", "msx", "spectrum"]
            .iter().map(|s| s.to_string()).collect();
        if let Some(m) = self.meta.lock().unwrap().as_ref() {
            if let Ok(mut st) = m.prepare("SELECT DISTINCT bios FROM arcade WHERE bios IS NOT NULL") {
                for b in st.query_map([], |r| r.get::<_, String>(0)).unwrap().flatten() {
                    out.insert(b);
                }
            }
        }
        out
    }

    fn arcade_known(&self, name: &str) -> bool {
        self.meta.lock().unwrap().as_ref()
            .map(|m| m.query_row("SELECT 1 FROM arcade WHERE name=?1", [name], |_| Ok(())).optional().ok().flatten().is_some())
            .unwrap_or(false)
    }

    fn identify(&self, srcs: &[SourceCfg], it: &Item) -> Ident {
        let ext = systems::ext_of(&it.name);
        let dir_hint = systems::by_dirs(&it.dirs);
        let base = systems::base_of(&it.name).to_ascii_lowercase();
        let local = it.key.starts_with("file:");
        if let Some(s) = systems::by_ext(&it.name) {
            // ROM thường: CRC cả file (file local); trên cloud thì để trống (tra theo tên).
            let crc = if local { util::crc32_file(Path::new(&it.key[5..])).ok().map(|c| format!("{c:08X}")) } else { None };
            return Ident { system: Some(s), crc, rom_name: None, file_name: None };
        }
        if ext == "zip" {
            if let Some((rom, _)) = systems::mix_parse(&it.name) {
                return Ident { system: systems::get("arcade"), crc: None, rom_name: Some(rom), file_name: None };
            }
            // Bộ ROM arcade trong thư mục arcade: nhận ngay theo tên, khỏi đọc file.
            if dir_hint.map(|s| s.id) == Some("arcade") && self.arcade_known(&base) {
                return Ident { system: systems::get("arcade"), crc: None, rom_name: Some(base), file_name: None };
            }
            if let Ok(tail) = sources::read_range(srcs, &it.key, 0, ZIP_TAIL.min(it.size.max(22)), true) {
                if let Some(entries) = util::zip_entries(&tail) {
                    for e in &entries {
                        let inner = e.name.rsplit('/').next().unwrap_or(&e.name);
                        if let Some(s) = systems::by_ext(inner) {
                            return Ident { system: Some(s), crc: Some(format!("{:08X}", e.crc)), rom_name: Some(inner.to_string()), file_name: None };
                        }
                    }
                    // Không có file ROM console bên trong: arcade (theo tên bộ ROM hoặc thư mục).
                    if self.arcade_known(&base) || dir_hint.map(|s| s.id) == Some("arcade") {
                        return Ident { system: systems::get("arcade"), crc: None, rom_name: Some(base), file_name: None };
                    }
                    // Zip chứa .bin: theo thư mục.
                    if let (Some(s), Some(e)) = (dir_hint, entries.first()) {
                        return Ident { system: Some(s), crc: Some(format!("{:08X}", e.crc)), rom_name: Some(e.name.clone()), file_name: None };
                    }
                }
            }
            if self.arcade_known(&base) {
                return Ident { system: systems::get("arcade"), crc: None, rom_name: Some(base), file_name: None };
            }
            return Ident { system: dir_hint, crc: None, rom_name: None, file_name: None };
        }
        // .bin / .rom / .7z: đọc header.
        if ext != "7z" {
            if let Ok(head) = sources::read_range(srcs, &it.key, 0, 0x10400u64.min(it.size.max(16)), false) {
                if let Some(s) = systems::by_header(&head).or(dir_hint) {
                    let crc = if local { util::crc32_file(Path::new(&it.key[5..])).ok().map(|c| format!("{c:08X}")) } else { None };
                    return Ident { system: Some(s), crc, rom_name: None, file_name: None };
                }
            }
        }
        Ident { system: dir_hint, crc: None, rom_name: None, file_name: None }
    }

    fn lookup(&self, id: &Ident) -> Meta {
        let guard = self.meta.lock().unwrap();
        let Some(m) = guard.as_ref() else { return Meta::default() };
        let Some(sys) = id.system else { return Meta::default() };
        if sys.id == "arcade" {
            let Some(name) = &id.rom_name else { return Meta::default() };
            return m.query_row(
                "SELECT title, genre, genre_key, players, year, developer, parent, bios, full_title FROM arcade WHERE name=?1", [name],
                |r| Ok(Meta { title: r.get(0)?, genre: r.get(1)?, genre_key: r.get(2)?, players: r.get(3)?, year: r.get(4)?,
                    developer: r.get(5)?, parent: r.get(6)?, bios: r.get(7)?, variant: r.get::<_, Option<String>>(8)?.and_then(|f| tags_of(&f)) }),
            ).unwrap_or_default();
        }
        // GB/GBC dùng chung lõi; thử cả hệ còn lại.
        let alt = match sys.id { "gb" => Some("gbc"), "gbc" => Some("gb"), _ => None };
        let row = |s: &str, sql: &str, key: &str| -> Option<(String, Meta)> {
            m.query_row(sql, params![s, key], |r| Ok((r.get::<_, String>(0)?, Meta {
                title: None, variant: None, genre: r.get(1)?, genre_key: r.get(2)?, players: r.get(3)?, year: r.get(4)?, developer: r.get(5)?,
                parent: None, bios: None,
            }))).optional().ok().flatten()
        };
        const BY_NAME: &str = "SELECT name, genre, genre_key, players, year, developer FROM console WHERE system=?1 AND name=?2";
        // nhiều bản (vùng / bản sửa) cùng khoá: ưu tiên bản có thể loại, rồi có số người chơi
        const BY_KEY: &str = "SELECT name, genre, genre_key, players, year, developer FROM console WHERE system=?1 AND key=?2
            ORDER BY (genre IS NULL), (players IS NULL), (name NOT LIKE '%(USA%'), length(name) LIMIT 1";
        let file_base = id.file_name.as_deref().map(systems::base_of).unwrap_or("");
        let inner_base = id.rom_name.as_deref().map(systems::base_of).unwrap_or("");
        for s in std::iter::once(sys.id).chain(alt) {
            // 1) CRC -> tên chuẩn No-Intro
            if let Some(crc) = &id.crc {
                if let Ok(Some(name)) = m.query_row("SELECT name FROM console_crc WHERE system=?1 AND crc=?2", params![s, crc], |r| r.get::<_, String>(0)).optional() {
                    if let Some((n, mut meta)) = row(s, BY_NAME, &name) {
                        if meta.genre.is_none() && meta.players.is_none() {
                            if let Some((_, k)) = row(s, BY_KEY, &systems::norm_key(&n)) { meta = Meta { ..k }; }
                        }
                        meta.title = Some(systems::clean_title(&format!("{n}.x")));
                        return meta;
                    }
                }
            }
            // 2) tên file trùng tên chuẩn (bộ ROM No-Intro)
            for b in [file_base, inner_base] {
                if b.is_empty() { continue; }
                if let Some((n, meta)) = row(s, BY_NAME, b) {
                    if meta.genre.is_some() || meta.players.is_some() {
                        return Meta { title: Some(systems::clean_title(&format!("{n}.x"))), ..meta };
                    }
                }
            }
            // 3) gần đúng theo tên đã bỏ thẻ vùng (bộ GoodTools, tên tự đặt...)
            for b in [file_base, inner_base] {
                if b.is_empty() { continue; }
                if let Some((_, meta)) = row(s, BY_KEY, &systems::norm_key(b)) {
                    return meta; // giữ tiêu đề theo tên file
                }
            }
        }
        Meta::default()
    }

    // ---------------- truy vấn ----------------

    pub fn query(&self, f: &Filter) -> Result<Vec<Game>> {
        let mut sql = format!("SELECT {COLS} FROM games WHERE present=1 AND hidden=0");
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(s) = &f.system {
            if s == "unknown" {
                sql += " AND COALESCE(system_override, system) IS NULL";
            } else {
                sql += " AND COALESCE(system_override, system)=?";
                args.push(s.clone().into());
            }
        }
        if let Some(g) = &f.genre {
            sql += " AND genre_key=?";
            args.push(g.clone().into());
        }
        match f.players {
            Some(1) => sql += " AND players=1",
            Some(n) if n >= 2 => {
                sql += " AND players>=?";
                args.push(n.into());
            }
            _ => {}
        }
        if f.favorite {
            sql += " AND favorite=1";
        }
        if f.played {
            sql += " AND last_played IS NOT NULL";
        }
        if let Some(q) = f.search.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
            for word in q.split_whitespace() {
                sql += " AND (title LIKE ? OR file_name LIKE ?)";
                let p = format!("%{word}%");
                args.push(p.clone().into());
                args.push(p.into());
            }
        }
        sql += match f.sort.as_deref() {
            Some("recent") => " ORDER BY last_played DESC NULLS LAST, title COLLATE NOCASE",
            Some("played") => " ORDER BY play_seconds DESC, title COLLATE NOCASE",
            Some("year") => " ORDER BY year DESC NULLS LAST, title COLLATE NOCASE",
            Some("added") => " ORDER BY added_at DESC, title COLLATE NOCASE",
            _ => " ORDER BY title COLLATE NOCASE",
        };
        sql += &format!(" LIMIT {} OFFSET {}", f.limit.unwrap_or(500).clamp(1, 5000), f.offset.unwrap_or(0).max(0));
        let db = self.db.lock().unwrap();
        let mut st = db.prepare(&sql)?;
        let rows = st.query_map(rusqlite::params_from_iter(args), row_to_game)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Số game theo máy / thể loại / số người chơi, để vẽ bộ lọc.
    pub fn facets(&self) -> Result<serde_json::Value> {
        let db = self.db.lock().unwrap();
        let count = |sql: &str| -> Result<Vec<(Option<String>, i64)>> {
            let mut st = db.prepare(sql)?;
            let v = st.query_map([], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(v)
        };
        let base = "FROM games WHERE present=1 AND hidden=0";
        let systems = count(&format!("SELECT COALESCE(system_override, system), COUNT(*) {base} GROUP BY 1"))?;
        let genres = count(&format!("SELECT genre_key, COUNT(*) {base} AND genre_key IS NOT NULL GROUP BY 1 ORDER BY 2 DESC"))?;
        let one: i64 = db.query_row(&format!("SELECT COUNT(*) {base} AND players=1"), [], |r| r.get(0))?;
        let two: i64 = db.query_row(&format!("SELECT COUNT(*) {base} AND players>=2"), [], |r| r.get(0))?;
        let fav: i64 = db.query_row(&format!("SELECT COUNT(*) {base} AND favorite=1"), [], |r| r.get(0))?;
        let played: i64 = db.query_row(&format!("SELECT COUNT(*) {base} AND last_played IS NOT NULL"), [], |r| r.get(0))?;
        let total: i64 = db.query_row(&format!("SELECT COUNT(*) {base}"), [], |r| r.get(0))?;
        let map = |v: Vec<(Option<String>, i64)>| v.into_iter().map(|(k, n)| serde_json::json!({ "key": k.unwrap_or_else(|| "unknown".into()), "count": n })).collect::<Vec<_>>();
        Ok(serde_json::json!({
            "total": total, "systems": map(systems), "genres": map(genres),
            "players": { "one": one, "two": two }, "favorites": fav, "played": played
        }))
    }

    pub fn get(&self, id: i64) -> Result<Game> {
        let db = self.db.lock().unwrap();
        Ok(db.query_row(&format!("SELECT {COLS} FROM games WHERE id=?1"), [id], row_to_game)?)
    }

    pub fn set_favorite(&self, id: i64, fav: bool) -> Result<()> {
        self.db.lock().unwrap().execute("UPDATE games SET favorite=?2 WHERE id=?1", params![id, fav as i64])?;
        Ok(())
    }

    pub fn set_system(&self, id: i64, system: Option<&str>) -> Result<()> {
        self.db.lock().unwrap().execute("UPDATE games SET system_override=?2 WHERE id=?1", params![id, system])?;
        Ok(())
    }

    pub fn set_poster(&self, id: i64, path: &str) -> Result<()> {
        self.db.lock().unwrap().execute("UPDATE games SET poster=?2 WHERE id=?1", params![id, path])?;
        Ok(())
    }

    pub fn set_resume(&self, id: i64, has: bool) -> Result<()> {
        self.db.lock().unwrap().execute("UPDATE games SET has_resume=?2 WHERE id=?1", params![id, has as i64])?;
        Ok(())
    }

    /// Ghi một phiên chơi (khi thoát game).
    pub fn record_play(&self, id: i64, started_at: i64, seconds: i64) -> Result<()> {
        let db = self.db.lock().unwrap();
        db.execute("INSERT INTO sessions (game_id, started_at, seconds) VALUES (?1,?2,?3)", params![id, started_at, seconds])?;
        db.execute("UPDATE games SET last_played=?2, play_count=play_count+1, play_seconds=play_seconds+?3 WHERE id=?1",
            params![id, started_at, seconds])?;
        Ok(())
    }

    pub fn clear_history(&self, id: Option<i64>) -> Result<()> {
        let db = self.db.lock().unwrap();
        match id {
            Some(id) => {
                db.execute("UPDATE games SET last_played=NULL WHERE id=?1", [id])?;
            }
            None => {
                db.execute("UPDATE games SET last_played=NULL", [])?;
            }
        }
        Ok(())
    }
}

/// Nội dung trong ngoặc của tên: "Contra (USA) [!]" -> "USA, !".
fn tags_of(name: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0;
    for ch in name.chars() {
        match ch {
            '(' | '[' => { if depth > 0 { cur.push(ch); } depth += 1; }
            ')' | ']' => {
                depth -= 1;
                if depth == 0 { let t = cur.trim().to_string(); if !t.is_empty() && t != "!" { out.push(t); } cur.clear(); } else if depth > 0 { cur.push(ch); }
                if depth < 0 { depth = 0; }
            }
            _ if depth > 0 => cur.push(ch),
            _ => {}
        }
    }
    if out.is_empty() { None } else { Some(out.join(", ")) }
}

/// Thư mục lưu dữ liệu của từng game (save state, SRAM, poster).
pub fn game_dir(data_dir: &Path, g: &Game) -> PathBuf {
    data_dir.join("games").join(format!("{}", g.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn scan_and_filter() {
        let d = tempfile::tempdir().unwrap();
        let roms = d.path().join("roms");
        std::fs::create_dir_all(roms.join("nes")).unwrap();
        std::fs::create_dir_all(roms.join("arcade")).unwrap();
        let mut nes = b"NES\x1a".to_vec();
        nes.extend(vec![0u8; 100]);
        std::fs::write(roms.join("nes/Test Game (USA).nes"), &nes).unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(roms.join("nes/Zipped (USA).zip")).unwrap());
        z.start_file::<_, ()>("Zipped (USA).nes", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&nes).unwrap();
        z.finish().unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(roms.join("arcade/dino.zip")).unwrap());
        z.start_file::<_, ()>("cde_23a.8f", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();

        // metadata giả
        let mp = d.path().join("meta.sqlite");
        let m = Connection::open(&mp).unwrap();
        m.execute_batch("CREATE TABLE console (system TEXT, name TEXT, key TEXT, genre TEXT, genre_key TEXT, players INTEGER, year TEXT, developer TEXT);
            CREATE TABLE console_crc (system TEXT, crc TEXT, name TEXT);
            CREATE TABLE arcade (name TEXT PRIMARY KEY, parent TEXT, bios TEXT, title TEXT, full_title TEXT, genre TEXT, genre_key TEXT, players INTEGER, year TEXT, developer TEXT, hardware TEXT);").unwrap();
        let crc = format!("{:08X}", crc32fast::hash(&nes));
        m.execute("INSERT INTO console VALUES ('nes', 'Real Name (USA)', 'realname', 'Platform', 'platform', 2, '1990', 'Dev')", []).unwrap();
        m.execute("INSERT INTO console_crc VALUES ('nes', ?1, 'Real Name (USA)')", [&crc]).unwrap();
        m.execute("INSERT INTO arcade VALUES ('dino', NULL, NULL, 'Cadillacs and Dinosaurs', '', 'Beat', 'beatemup', 3, '1993', 'Capcom', 'CPS1')", []).unwrap();
        drop(m);

        let lib = Library::open(&d.path().join("data"), Some(&mp)).unwrap();
        let srcs = vec![SourceCfg::Dir { id: "usb1".into(), name: "USB".into(), path: roms.to_string_lossy().into() }];
        let rep = lib.scan(&srcs, &mut |_| {});
        assert_eq!(rep.total, 3);
        assert_eq!(rep.identified, 3);
        let all = lib.query(&Filter::default()).unwrap();
        let titles: Vec<_> = all.iter().map(|g| g.title.as_str()).collect();
        assert!(titles.contains(&"Cadillacs and Dinosaurs"), "{titles:?}");
        assert!(titles.contains(&"Real Name"), "{titles:?}");
        let two = lib.query(&Filter { players: Some(2), ..Default::default() }).unwrap();
        assert_eq!(two.len(), 3); // 2 bản NES (2 người) + dino (3 người)
        let beat = lib.query(&Filter { genre: Some("beatemup".into()), ..Default::default() }).unwrap();
        assert_eq!(beat.len(), 1);
        let dino = &beat[0];
        lib.set_favorite(dino.id, true).unwrap();
        lib.record_play(dino.id, 1000, 60).unwrap();
        assert_eq!(lib.query(&Filter { favorite: true, ..Default::default() }).unwrap().len(), 1);
        let recent = lib.query(&Filter { played: true, sort: Some("recent".into()), ..Default::default() }).unwrap();
        assert_eq!(recent[0].play_seconds, 60);
        // quét lại: không thêm trùng
        let rep2 = lib.scan(&srcs, &mut |_| {});
        assert_eq!(rep2.added, 0);
        assert!(lib.get(dino.id).unwrap().favorite);
        let f = lib.facets().unwrap();
        assert_eq!(f["total"], 3);
    }
}
