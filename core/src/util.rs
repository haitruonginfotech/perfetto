//! Tiện ích: đọc mục lục file zip (central directory) từ đoạn cuối file, CRC32, thời gian.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub crc: u32,
    pub size: u64,
}

pub const ZIP_TAIL: u64 = 65536 + 22;

fn u16le(b: &[u8], i: usize) -> u16 { u16::from_le_bytes([b[i], b[i + 1]]) }
fn u32le(b: &[u8], i: usize) -> u32 { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }

/// Đọc danh sách file trong zip từ đoạn cuối file (tối đa ~64 KB). None nếu không phải zip hợp lệ
/// hoặc mục lục lớn hơn đoạn đã đọc.
pub fn zip_entries(tail: &[u8]) -> Option<Vec<ZipEntry>> {
    if tail.len() < 22 {
        return None;
    }
    let mut eocd = None;
    let mut i = tail.len() - 22;
    loop {
        if u32le(tail, i) == 0x0605_4b50 {
            eocd = Some(i);
            break;
        }
        if i == 0 || tail.len() - i > 65557 {
            break;
        }
        i -= 1;
    }
    let e = eocd?;
    let count = u16le(tail, e + 10) as usize;
    let cd_size = u32le(tail, e + 12) as usize;
    if cd_size > e {
        return None;
    }
    let mut p = e - cd_size;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if p + 46 > e || u32le(tail, p) != 0x0201_4b50 {
            break;
        }
        let crc = u32le(tail, p + 16);
        let size = u32le(tail, p + 24) as u64;
        let nlen = u16le(tail, p + 28) as usize;
        let xlen = u16le(tail, p + 30) as usize;
        let clen = u16le(tail, p + 32) as usize;
        if p + 46 + nlen > tail.len() {
            break;
        }
        let raw = &tail[p + 46..p + 46 + nlen];
        let name = String::from_utf8(raw.to_vec()).unwrap_or_else(|_| raw.iter().map(|&c| c as char).collect());
        if !name.ends_with('/') {
            out.push(ZipEntry { name, crc, size });
        }
        p += 46 + nlen + xlen + clen;
    }
    Some(out)
}

/// Đọc đoạn cuối file local.
pub fn read_tail(path: &Path, n: u64) -> std::io::Result<Vec<u8>> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let n = n.min(len);
    f.seek(SeekFrom::Start(len - n))?;
    let mut buf = vec![0u8; n as usize];
    f.read_exact(&mut buf)?;
    Ok(buf)
}

pub fn read_head(path: &Path, n: u64) -> std::io::Result<Vec<u8>> {
    let f = File::open(path)?;
    let mut buf = Vec::new();
    f.take(n).read_to_end(&mut buf)?;
    Ok(buf)
}

pub fn crc32_file(path: &Path) -> std::io::Result<u32> {
    let mut f = File::open(path)?;
    let mut h = crc32fast::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize())
}

/// Agent HTTP dùng chung: chứng chỉ gốc Mozilla (webpki-roots) + chứng chỉ thêm từ biến SSL_CERT_FILE nếu có
/// (máy có proxy công ty / môi trường test). Không phụ thuộc kho chứng chỉ của hệ điều hành.
pub fn http() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        if let Ok(p) = std::env::var("SSL_CERT_FILE") {
            if let Ok(f) = File::open(p) {
                for c in rustls_pemfile::certs(&mut std::io::BufReader::new(f)).flatten() {
                    let _ = roots.add(c);
                }
            }
        }
        let tls = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("tls")
            .with_root_certificates(roots)
            .with_no_client_auth();
        ureq::AgentBuilder::new()
            .tls_config(std::sync::Arc::new(tls))
            .timeout_connect(std::time::Duration::from_secs(15))
            .try_proxy_from_env(true)
            .build()
    })
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn zip_listing() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.zip");
        let mut z = zip::ZipWriter::new(File::create(&p).unwrap());
        z.start_file::<_, ()>("game.nes", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"NES\x1ahello").unwrap();
        z.finish().unwrap();
        let tail = read_tail(&p, ZIP_TAIL).unwrap();
        let e = zip_entries(&tail).unwrap();
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].name, "game.nes");
        assert_eq!(e[0].crc, crc32fast::hash(b"NES\x1ahello"));
    }
}
