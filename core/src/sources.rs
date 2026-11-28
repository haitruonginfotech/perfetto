//! Nguồn ROM: thư mục trên máy (USB, thẻ nhớ, bộ nhớ trong, ROM đóng gói kèm app) và bucket
//! S3-compatible (Cloudflare R2, AWS S3, Google Cloud Storage, MinIO).
//!
//! Khoá file ("path" trong thư viện): thư mục -> "file:<đường dẫn tuyệt đối>", S3 -> "s3:<id nguồn>:<key>".

use anyhow::{anyhow, bail, Result};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::systems;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SourceCfg {
    /// Thư mục: USB, thẻ nhớ, bộ nhớ trong, ROM đóng gói (đã chép ra bộ nhớ app).
    Dir { id: String, name: String, path: String },
    S3(S3Cfg),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct S3Cfg {
    pub id: String,
    pub name: String,
    pub endpoint: String,
    #[serde(default = "default_region")]
    pub region: String,
    pub bucket: String,
    #[serde(default)]
    pub prefix: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    #[serde(default = "default_true")]
    pub path_style: bool,
}
fn default_region() -> String { "auto".into() }
fn default_true() -> bool { true }

impl SourceCfg {
    pub fn id(&self) -> &str {
        match self {
            SourceCfg::Dir { id, .. } => id,
            SourceCfg::S3(c) => &c.id,
        }
    }
    pub fn name(&self) -> &str {
        match self {
            SourceCfg::Dir { name, .. } => name,
            SourceCfg::S3(c) => &c.name,
        }
    }
}

/// Một file tìm thấy khi quét.
#[derive(Debug, Clone)]
pub struct Item {
    pub key: String,
    pub name: String,
    pub size: u64,
    pub mtime: i64,
    /// Các thư mục cha tính từ gốc nguồn.
    pub dirs: Vec<String>,
}

const MAX_DEPTH: usize = 6;
const MAX_FILES: usize = 50_000;

fn skip_dir(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with('.') || n.starts_with('$') || matches!(n.as_str(),
        "system volume information" | "lost.dir" | "android" | "recycler" | "dcim" | "pictures" | "movies" | "music"
        | "alarms" | "notifications" | "ringtones" | "podcasts" | "audiobooks" | "recordings" | "screenshots")
}

pub fn list(src: &SourceCfg, progress: &mut dyn FnMut(usize)) -> Result<Vec<Item>> {
    match src {
        SourceCfg::Dir { path, .. } => {
            let mut out = Vec::new();
            walk(Path::new(path), 0, &mut Vec::new(), &mut out, progress);
            Ok(out)
        }
        SourceCfg::S3(c) => s3_list(c, progress),
    }
}

fn walk(dir: &Path, depth: usize, dirs: &mut Vec<String>, out: &mut Vec<Item>, progress: &mut dyn FnMut(usize)) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(ft) = e.file_type() else { continue };
        let p = e.path();
        if ft.is_dir() || (ft.is_symlink() && p.is_dir()) {
            if skip_dir(&name) {
                continue;
            }
            dirs.push(name);
            walk(&p, depth + 1, dirs, out, progress);
            dirs.pop();
        } else if systems::is_candidate(&name) {
            let md = e.metadata().ok();
            let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = md.and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            out.push(Item { key: format!("file:{}", p.to_string_lossy()), name, size, mtime, dirs: dirs.clone() });
            if out.len() % 200 == 0 {
                progress(out.len());
            }
        }
    }
}

/// Đường dẫn local của file (file: -> chính nó; s3: -> tải về thư mục cache nếu chưa có).
pub fn local_path(srcs: &[SourceCfg], key: &str, size: u64, cache_dir: &Path, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
    if let Some(p) = key.strip_prefix("file:") {
        return Ok(PathBuf::from(p));
    }
    let (cfg, obj) = s3_for(srcs, key)?;
    // Giữ nguyên cấu trúc thư mục của bucket trong cache: bộ ROM arcade gốc / BIOS nằm cạnh nhau như trên bucket.
    let rel: PathBuf = obj.split('/').filter(|p| !p.is_empty() && *p != "." && *p != "..").collect();
    let dest = cache_dir.join(&cfg.id).join(rel);
    let dir = dest.parent().map(Path::to_path_buf).unwrap_or_else(|| cache_dir.to_path_buf());
    let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "rom".into());
    if dest.metadata().map(|m| size == 0 || m.len() == size).unwrap_or(false) {
        return Ok(dest);
    }
    std::fs::create_dir_all(&dir)?;
    let url = presign(cfg, obj, &[], None)?;
    let resp = crate::util::http().get(&url).timeout(std::time::Duration::from_secs(600)).call().map_err(http_err)?;
    let total = resp.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(size);
    let tmp = dir.join(format!("{name}.part"));
    let mut f = std::fs::File::create(&tmp)?;
    let mut r = resp.into_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut got = 0u64;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut f, &buf[..n])?;
        got += n as u64;
        progress(got, total);
    }
    drop(f);
    std::fs::rename(&tmp, &dest)?;
    Ok(dest)
}

/// Đọc một đoạn file: (start, len) hoặc len byte cuối (from_end).
pub fn read_range(srcs: &[SourceCfg], key: &str, start: u64, len: u64, from_end: bool) -> Result<Vec<u8>> {
    if let Some(p) = key.strip_prefix("file:") {
        let p = Path::new(p);
        return Ok(if from_end { crate::util::read_tail(p, len)? } else { crate::util::read_head(p, start + len)?.split_off(start as usize) });
    }
    let (cfg, obj) = s3_for(srcs, key)?;
    let range = if from_end { format!("bytes=-{len}") } else { format!("bytes={}-{}", start, start + len - 1) };
    let url = presign(cfg, obj, &[], None)?;
    let resp = crate::util::http().get(&url).set("Range", &range).timeout(std::time::Duration::from_secs(60)).call().map_err(http_err)?;
    let mut out = Vec::new();
    resp.into_reader().take(len + 1024).read_to_end(&mut out)?;
    Ok(out)
}

fn s3_for<'a>(srcs: &'a [SourceCfg], key: &'a str) -> Result<(&'a S3Cfg, &'a str)> {
    let rest = key.strip_prefix("s3:").ok_or_else(|| anyhow!("khoá không hợp lệ: {key}"))?;
    let (id, obj) = rest.split_once(':').ok_or_else(|| anyhow!("khoá không hợp lệ: {key}"))?;
    for s in srcs {
        if let SourceCfg::S3(c) = s {
            if c.id == id {
                return Ok((c, obj));
            }
        }
    }
    bail!("không có nguồn {id}")
}

fn http_err(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::Status(code, r) => {
            let body = r.into_string().unwrap_or_default();
            let c = body.split("<Code>").nth(1).and_then(|s| s.split("</Code>").next()).unwrap_or("");
            anyhow!("HTTP {code} {c}")
        }
        other => anyhow!("Lỗi mạng: {other}"),
    }
}

// ---------------- S3: ký URL (AWS Signature V4, query-string) ----------------

fn uri_encode(s: &str, keep_slash: bool) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        let c = b as char;
        if c.is_ascii_alphanumeric() || "-_.~".contains(c) || (keep_slash && c == '/') {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn hmac(key: &[u8], msg: &str) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("hmac");
    m.update(msg.as_bytes());
    m.finalize().into_bytes().to_vec()
}

/// URL GET đã ký, hợp lệ 1 giờ. key rỗng = liệt kê bucket.
pub fn presign(c: &S3Cfg, key: &str, query: &[(&str, &str)], now: Option<time::OffsetDateTime>) -> Result<String> {
    let ep = c.endpoint.trim_end_matches('/');
    let (scheme, host0) = ep.split_once("://").ok_or_else(|| anyhow!("S3 endpoint không hợp lệ: {ep}"))?;
    let host = if c.path_style { host0.to_string() } else { format!("{}.{}", c.bucket, host0) };
    let path = if c.path_style {
        if key.is_empty() { format!("/{}", c.bucket) } else { format!("/{}/{}", c.bucket, key) }
    } else {
        format!("/{key}")
    };
    let canon_uri = uri_encode(&path, true);
    let t = now.unwrap_or_else(time::OffsetDateTime::now_utc);
    let fmt = time::macros::format_description!("[year][month][day]T[hour][minute][second]Z");
    let date = t.format(&fmt)?;
    let day = &date[..8];
    let scope = format!("{day}/{}/s3/aws4_request", c.region);
    let mut q: Vec<(String, String)> = query.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    q.push(("X-Amz-Algorithm".into(), "AWS4-HMAC-SHA256".into()));
    q.push(("X-Amz-Credential".into(), format!("{}/{}", c.access_key_id, scope)));
    q.push(("X-Amz-Date".into(), date.clone()));
    q.push(("X-Amz-Expires".into(), "3600".into()));
    q.push(("X-Amz-SignedHeaders".into(), "host".into()));
    q.sort();
    let canon_q = q.iter().map(|(k, v)| format!("{}={}", uri_encode(k, false), uri_encode(v, false))).collect::<Vec<_>>().join("&");
    let canon_req = format!("GET\n{canon_uri}\n{canon_q}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD");
    let sts = format!("AWS4-HMAC-SHA256\n{date}\n{scope}\n{}", hex::encode(Sha256::digest(canon_req.as_bytes())));
    let mut k = hmac(format!("AWS4{}", c.secret_access_key).as_bytes(), day);
    k = hmac(&k, &c.region);
    k = hmac(&k, "s3");
    k = hmac(&k, "aws4_request");
    let sig = hex::encode(hmac(&k, &sts));
    Ok(format!("{scheme}://{host}{canon_uri}?{canon_q}&X-Amz-Signature={sig}"))
}

fn tag<'a>(xml: &'a str, t: &str) -> Vec<&'a str> {
    let open = format!("<{t}>");
    let close = format!("</{t}>");
    let mut out = Vec::new();
    let mut s = xml;
    while let Some(i) = s.find(&open) {
        let rest = &s[i + open.len()..];
        let Some(j) = rest.find(&close) else { break };
        out.push(&rest[..j]);
        s = &rest[j + close.len()..];
    }
    out
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn s3_list(c: &S3Cfg, progress: &mut dyn FnMut(usize)) -> Result<Vec<Item>> {
    let mut prefix = c.prefix.trim_start_matches('/').to_string();
    if !prefix.is_empty() && !prefix.ends_with('/') {
        prefix.push('/');
    }
    let mut out = Vec::new();
    let mut token: Option<String> = None;
    loop {
        let mut q: Vec<(&str, &str)> = vec![("list-type", "2"), ("max-keys", "1000")];
        if !prefix.is_empty() {
            q.push(("prefix", &prefix));
        }
        if let Some(t) = token.as_deref() {
            q.push(("continuation-token", t));
        }
        let url = presign(c, "", &q, None)?;
        let xml = crate::util::http().get(&url).timeout(std::time::Duration::from_secs(30)).call().map_err(http_err)?.into_string()?;
        for item in tag(&xml, "Contents") {
            let key = xml_unescape(tag(item, "Key").first().copied().unwrap_or(""));
            if key.is_empty() || key.ends_with('/') {
                continue;
            }
            let size = tag(item, "Size").first().and_then(|s| s.parse().ok()).unwrap_or(0);
            let mut rel: Vec<String> = key[prefix.len().min(key.len())..].split('/').map(String::from).collect();
            let name = rel.pop().unwrap_or_default();
            if !systems::is_candidate(&name) {
                continue;
            }
            out.push(Item { key: format!("s3:{}:{}", c.id, key), name, size, mtime: 0, dirs: rel });
        }
        progress(out.len());
        let more = tag(&xml, "IsTruncated").first().map(|v| *v == "true").unwrap_or(false);
        token = tag(&xml, "NextContinuationToken").first().map(|t| xml_unescape(t));
        if !more || token.is_none() || out.len() >= MAX_FILES {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So với URL do botocore (AWS SDK chính thức) tạo cho cùng thông số và thời điểm.
    #[test]
    fn presign_matches_botocore() {
        let c = S3Cfg {
            id: "r2".into(), name: "R2".into(), endpoint: "https://abc123.r2.cloudflarestorage.com".into(), region: "auto".into(),
            bucket: "roms".into(), prefix: String::new(), access_key_id: "AKIDEXAMPLE123".into(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".into(), path_style: true,
        };
        let t = time::macros::datetime!(2026-11-27 10:20:30 UTC);
        let url = presign(&c, "roms/snes/Super Mario (USA) [!].sfc", &[], Some(t)).unwrap();
        assert!(url.starts_with("https://abc123.r2.cloudflarestorage.com/roms/roms/snes/Super%20Mario%20%28USA%29%20%5B%21%5D.sfc?"));
        assert!(url.contains("X-Amz-Credential=AKIDEXAMPLE123%2F20261127%2Fauto%2Fs3%2Faws4_request"));
        assert!(url.ends_with(&format!("X-Amz-Signature={}", EXPECTED_SIG)), "{url}");
    }
    // Giá trị lấy từ botocore generate_presigned_url (xem tools/presign_ref.py).
    const EXPECTED_SIG: &str = "876488822b271c4d58524e27fceb75484fa91264a08cab92b4e49f84cdc01296";
}
