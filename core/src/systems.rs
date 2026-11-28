//! Bảng máy chơi game, lõi libretro tương ứng và cách nhận ra ROM thuộc máy nào.
//! Thứ tự nhận diện: đuôi file -> tên file arcade đã biết -> nội dung zip -> header -> tên thư mục.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct System {
    pub id: &'static str,
    pub name: &'static str,
    pub short: &'static str,
    /// Tên lõi libretro (file `<core>_libretro*.so`).
    pub core: &'static str,
    /// Tên hệ trong libretro-database (dùng để tra thể loại / số người chơi).
    pub db_name: &'static str,
    pub color: &'static str,
    pub exts: &'static [&'static str],
    pub dirs: &'static [&'static str],
    /// Lõi tự đọc file .zip (arcade): không giải nén, đưa nguyên đường dẫn.
    pub keep_zip: bool,
}

pub static SYSTEMS: &[System] = &[
    System { id: "nes", name: "NES / Famicom", short: "NES", core: "fceumm", db_name: "Nintendo - Nintendo Entertainment System",
        color: "#C62828", exts: &["nes", "fds", "unf", "unif"], dirs: &["nes", "fc", "famicom", "fds", "nintendo"], keep_zip: false },
    System { id: "snes", name: "Super Nintendo", short: "SNES", core: "snes9x", db_name: "Nintendo - Super Nintendo Entertainment System",
        color: "#6A1B9A", exts: &["sfc", "smc", "fig", "swc", "bs"], dirs: &["snes", "sfc", "superfamicom", "supernintendo", "superfc"], keep_zip: false },
    System { id: "gb", name: "Game Boy", short: "GB", core: "gambatte", db_name: "Nintendo - Game Boy",
        color: "#558B2F", exts: &["gb", "dmg"], dirs: &["gb", "gameboy"], keep_zip: false },
    System { id: "gbc", name: "Game Boy Color", short: "GBC", core: "gambatte", db_name: "Nintendo - Game Boy Color",
        color: "#00897B", exts: &["gbc", "cgb"], dirs: &["gbc", "gameboycolor"], keep_zip: false },
    System { id: "gba", name: "Game Boy Advance", short: "GBA", core: "mgba", db_name: "Nintendo - Game Boy Advance",
        color: "#3949AB", exts: &["gba", "agb"], dirs: &["gba", "gameboyadvance"], keep_zip: false },
    System { id: "md", name: "Mega Drive / Genesis", short: "MD", core: "genesis_plus_gx", db_name: "Sega - Mega Drive - Genesis",
        color: "#263238", exts: &["md", "gen", "smd", "mdx", "68k", "sgd"], dirs: &["md", "genesis", "megadrive", "segagenesis", "segamd"], keep_zip: false },
    System { id: "sms", name: "Master System", short: "SMS", core: "genesis_plus_gx", db_name: "Sega - Master System - Mark III",
        color: "#1565C0", exts: &["sms"], dirs: &["sms", "mastersystem", "segams"], keep_zip: false },
    System { id: "gg", name: "Game Gear", short: "GG", core: "genesis_plus_gx", db_name: "Sega - Game Gear",
        color: "#37474F", exts: &["gg"], dirs: &["gg", "gamegear", "segagg"], keep_zip: false },
    System { id: "arcade", name: "Arcade (FBNeo)", short: "ARC", core: "fbneo", db_name: "FBNeo - Arcade Games",
        color: "#E65100", exts: &[], dirs: &["arcade", "fbneo", "fba", "fbalpha", "mame", "cps1", "cps2", "cps3", "neogeo", "capcom"], keep_zip: true },
];

pub fn get(id: &str) -> Option<&'static System> {
    SYSTEMS.iter().find(|s| s.id == id)
}

pub fn ext_of(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i + 1 < name.len() => name[i + 1..].to_ascii_lowercase(),
        _ => String::new(),
    }
}

pub fn base_of(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

/// Bản MIX (ROM arcade đã chỉnh sửa): tên file `MIX-<tênbộrom>[-mô-tả].zip`, ví dụ `MIX-dino-Infinite-Weapons.zip`.
/// Trả về (tên bộ ROM gốc, mô tả). Lõi cần ROM đúng tên bộ gốc nên app tự chép sang thư mục "patched" khi chơi.
pub fn mix_parse(name: &str) -> Option<(String, String)> {
    let stem = base_of(name);
    let low = stem.to_ascii_lowercase();
    let rest = low.strip_prefix("mix")?;
    let sep = rest.chars().next()?;
    if !matches!(sep, '-' | '_' | ' ') { return None; }
    let rest_orig = &stem[3 + 1..];
    let mut it = rest_orig.splitn(2, |c| matches!(c, '-' | '_' | ' '));
    let rom = it.next()?.to_ascii_lowercase();
    if rom.is_empty() || !rom.chars().all(|c| c.is_ascii_alphanumeric()) { return None; }
    let desc = it.next().unwrap_or("").replace(['-', '_'], " ").trim().to_string();
    Some((rom, desc))
}

/// Đuôi mơ hồ: cần xem thư mục / nội dung.
pub fn is_ambiguous(ext: &str) -> bool {
    matches!(ext, "bin" | "rom" | "zip" | "7z")
}

pub fn by_ext(name: &str) -> Option<&'static System> {
    let e = ext_of(name);
    if e.is_empty() {
        return None;
    }
    SYSTEMS.iter().find(|s| s.exts.contains(&e.as_str()))
}

/// Tài liệu hay gặp trong thư mục ROM (README.md trùng đuôi .md của Mega Drive...).
fn is_doc(name: &str) -> bool {
    let leaf = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = base_of(leaf).to_ascii_lowercase();
    ["readme", "license", "licence", "changelog", "changes", "copying", "notes", "todo", "contributing", "manual"]
        .iter().any(|d| stem == *d || stem.starts_with(&format!("{d}.")) || stem.starts_with(&format!("{d}_")))
}

pub fn is_candidate(name: &str) -> bool {
    if is_doc(name) { return false; }
    let e = ext_of(name);
    by_ext(name).is_some() || is_ambiguous(&e)
}

#[cfg(test)]
mod doc_tests {
    #[test]
    fn mix_name() {
        assert_eq!(super::mix_parse("MIX-dino-Infinite-Weapons.zip"), Some(("dino".into(), "Infinite Weapons".into())));
        assert_eq!(super::mix_parse("mix_dino.zip"), Some(("dino".into(), String::new())));
        assert_eq!(super::mix_parse("Mixed Up.zip"), None);
        assert_eq!(super::mix_parse("dino.zip"), None);
    }

    use super::*;
    #[test]
    fn docs_are_not_roms() {
        assert!(!is_candidate("megadrive/README.md"));
        assert!(!is_candidate("CHANGELOG.md"));
        assert!(is_candidate("megadrive/Battletoads (World).md"));
        assert!(is_candidate("Sonic.md"));
    }
}

fn norm_dir(d: &str) -> String {
    d.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

/// Theo tên thư mục cha (gần nhất trước).
pub fn by_dirs(dirs: &[String]) -> Option<&'static System> {
    for d in dirs.iter().rev() {
        let n = norm_dir(d);
        if let Some(s) = SYSTEMS.iter().find(|s| s.dirs.contains(&n.as_str())) {
            return Some(s);
        }
    }
    None
}

const NINTENDO_LOGO: [u8; 8] = [0xCE, 0xED, 0x66, 0x66, 0xCC, 0x0D, 0x00, 0x0B];

/// Theo nội dung (vài chục KB đầu file).
pub fn by_header(b: &[u8]) -> Option<&'static System> {
    if b.len() < 16 {
        return None;
    }
    if &b[0..4] == b"NES\x1a" || &b[0..4] == b"FDS\x1a" {
        return get("nes");
    }
    if b.len() > 0x150 && b[0x104..0x10C] == NINTENDO_LOGO {
        return if b[0x143] == 0x80 || b[0x143] == 0xC0 { get("gbc") } else { get("gb") };
    }
    if b.len() > 0xC0 && b[0xB2] == 0x96 && b[3] == 0xEA {
        return get("gba");
    }
    if b.len() > 0x105 && (&b[0x100..0x104] == b"SEGA" || &b[0x101..0x105] == b"SEGA") {
        return get("md");
    }
    for off in [0x7FF0usize, 0x3FF0, 0x1FF0] {
        if b.len() > off + 16 && &b[off..off + 8] == b"TMR SEGA" {
            let region = b[off + 0x0F] >> 4;
            return if (5..=7).contains(&region) { get("gg") } else { get("sms") };
        }
    }
    for h in [0x7FC0usize, 0xFFC0, 0x7FC0 + 512, 0xFFC0 + 512] {
        if b.len() >= h + 0x20 {
            let c = u16::from_le_bytes([b[h + 0x1C], b[h + 0x1D]]);
            let s = u16::from_le_bytes([b[h + 0x1E], b[h + 0x1F]]);
            if c != 0 && s != 0 && c.wrapping_add(s) == 0xFFFF {
                return get("snes");
            }
        }
    }
    None
}

/// Tên hiển thị gọn từ tên file: bỏ đuôi, bỏ thẻ (USA) [!], gạch dưới.
pub fn clean_title(name: &str) -> String {
    let base = base_of(name).replace('_', " ");
    let mut out = String::new();
    let mut depth = 0i32;
    for ch in base.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    let t = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_end_matches([' ', '-']).to_string();
    // "Legend of Zelda, The" -> "The Legend of Zelda"
    if let Some(i) = t.find(", The") {
        let (a, b) = t.split_at(i);
        let rest = &b[5..];
        return format!("The {}{}", a, rest);
    }
    if t.is_empty() { base } else { t }
}

/// Khoá so khớp gần đúng (giống tools/build_metadata.py: norm_key): bỏ đuôi, thẻ (USA) [!], ký tự không phải chữ/số;
/// "Zelda, The" -> "thezelda".
pub fn norm_key(name: &str) -> String {
    let mut t = name.to_string();
    if let Some(i) = t.rfind('.') {
        let ext = &t[i + 1..];
        if (1..=4).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
            t.truncate(i);
        }
    }
    let mut out = String::new();
    let mut depth = 0i32;
    for ch in t.chars() {
        match ch {
            '(' | '[' => { depth += 1; out.push(' '); }
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    let t = out.trim().to_string();
    let t = match t.find(", The") {
        Some(i) => format!("The {}{}", &t[..i], &t[i + 5..]),
        None => t,
    };
    t.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_by_ext_and_dir() {
        assert_eq!(by_ext("Contra (USA).nes").unwrap().id, "nes");
        assert_eq!(by_ext("a.SFC").unwrap().id, "snes");
        assert!(by_ext("dino.zip").is_none());
        assert_eq!(by_dirs(&["roms".into(), "Mega Drive".into()]).unwrap().id, "md");
        assert_eq!(by_dirs(&["arcade".into()]).unwrap().id, "arcade");
    }

    #[test]
    fn titles() {
        assert_eq!(clean_title("7th Saga, The (USA).zip"), "The 7th Saga");
        assert_eq!(clean_title("Battletoads (U) [!].gb"), "Battletoads");
        assert_eq!(clean_title("1943 - The Battle of Midway (USA).zip"), "1943 - The Battle of Midway");
    }

    #[test]
    fn keys() {
        assert_eq!(norm_key("Legend of Zelda, The (USA).zip"), "thelegendofzelda");
        assert_eq!(norm_key("Battletoads (U) [!].gb"), "battletoads");
        assert_eq!(norm_key("Super Mario Bros. 3 (USA)"), "supermariobros3");
    }

    #[test]
    fn header_nes() {
        let mut b = vec![0u8; 64];
        b[0..4].copy_from_slice(b"NES\x1a");
        assert_eq!(by_header(&b).unwrap().id, "nes");
    }
}
