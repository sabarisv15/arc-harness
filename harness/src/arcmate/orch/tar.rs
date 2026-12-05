//! Minimal .tgz writer/reader (ustar + GNU long names on read) over flate2, so attachments and evidence bundles need
//! no external `tar`. Extraction refuses absolute paths, `..`, links and device entries.

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

fn octal(buf: &mut [u8], v: u64) {
    let s = format!("{:0w$o}\0", v, w = buf.len() - 1);
    buf.copy_from_slice(s.as_bytes());
}

pub(crate) fn header(name: &str, size: u64, dir: bool) -> Result<[u8; 512], String> {
    let mut h = [0u8; 512];
    let (prefix, base) = if name.len() <= 100 {
        ("", name)
    } else {
        let cut = name[..name.len().min(156)].rfind('/').ok_or(format!("path too long for tar: {name}"))?;
        if name.len() - cut - 1 > 100 {
            return Err(format!("path too long for tar: {name}"));
        }
        (&name[..cut], &name[cut + 1..])
    };
    h[..base.len()].copy_from_slice(base.as_bytes());
    octal(&mut h[100..108], if dir { 0o755 } else { 0o644 });
    octal(&mut h[108..116], 0);
    octal(&mut h[116..124], 0);
    octal(&mut h[124..136], size);
    octal(&mut h[136..148], super::now() as u64);
    h[156] = if dir { b'5' } else { b'0' };
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    h[148..156].copy_from_slice(b"        ");
    let sum: u32 = h.iter().map(|&b| b as u32).sum();
    let s = format!("{:06o}\0 ", sum);
    h[148..156].copy_from_slice(s.as_bytes());
    Ok(h)
}

fn walk(root: &Path, rel: &Path, out: &mut Vec<(String, PathBuf, bool)>) {
    let Ok(rd) = std::fs::read_dir(root.join(rel)) else { return };
    let mut ents: Vec<_> = rd.flatten().collect();
    ents.sort_by_key(|e| e.file_name());
    for e in ents {
        let r = rel.join(e.file_name());
        let Ok(ft) = e.file_type() else { continue };
        let name = r.to_string_lossy().replace('\\', "/");
        if ft.is_dir() {
            out.push((format!("{name}/"), e.path(), true));
            walk(root, &r, out);
        } else if ft.is_file() {
            out.push((name, e.path(), false));
        }
    }
}

/// Pack `src` (a dir: its contents under `<dirname>/`; a file: itself) into a gzip'd tar at `dest`. Returns entries.
pub fn write_tgz(src: &Path, dest: &Path) -> Result<usize, String> {
    let mut list = vec![];
    let top = src.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "data".into());
    if src.is_dir() {
        list.push((format!("{top}/"), src.to_path_buf(), true));
        let mut sub = vec![];
        walk(src, Path::new(""), &mut sub);
        list.extend(sub.into_iter().map(|(n, p, d)| (format!("{top}/{n}"), p, d)));
    } else {
        list.push((top, src.to_path_buf(), false));
    }
    let f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut gz = GzEncoder::new(f, flate2::Compression::default());
    for (name, path, dir) in &list {
        let data = if *dir { vec![] } else { std::fs::read(path).map_err(|e| e.to_string())? };
        gz.write_all(&header(name, data.len() as u64, *dir)?).map_err(|e| e.to_string())?;
        gz.write_all(&data).map_err(|e| e.to_string())?;
        let pad = (512 - data.len() % 512) % 512;
        gz.write_all(&vec![0u8; pad]).map_err(|e| e.to_string())?;
    }
    gz.write_all(&[0u8; 1024]).map_err(|e| e.to_string())?;
    gz.finish().map_err(|e| e.to_string())?;
    Ok(list.len())
}

fn parse_octal(b: &[u8]) -> u64 {
    let s: String = b.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
    u64::from_str_radix(s.trim(), 8).unwrap_or(0)
}

fn cstr(b: &[u8]) -> String {
    String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).to_string()
}

/// A safe relative path (no root, no `..`).
pub fn safe_rel(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(x) => out.push(x),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// Extract a .tgz into `dest`. Returns the extracted file paths and the names that were refused.
pub fn extract_tgz(tgz: &Path, dest: &Path) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    let f = std::fs::File::open(tgz).map_err(|e| format!("{}: {e}", tgz.display()))?;
    let mut r = GzDecoder::new(f);
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let (mut files, mut refused) = (vec![], vec![]);
    let mut long: Option<String> = None;
    loop {
        let mut h = [0u8; 512];
        if r.read_exact(&mut h).is_err() || h.iter().all(|&b| b == 0) {
            break;
        }
        let size = parse_octal(&h[124..136]);
        let mut data = vec![0u8; size as usize];
        r.read_exact(&mut data).map_err(|e| format!("truncated tar: {e}"))?;
        let pad = (512 - size % 512) % 512;
        std::io::copy(&mut (&mut r).take(pad), &mut std::io::sink()).map_err(|e| e.to_string())?;
        let ty = h[156];
        if ty == b'L' {
            long = Some(cstr(&data));
            continue;
        }
        let name = long.take().unwrap_or_else(|| {
            let (n, p) = (cstr(&h[0..100]), cstr(&h[345..500]));
            if &h[257..262] == b"ustar" && !p.is_empty() { format!("{p}/{n}") } else { n }
        });
        if ty == b'x' || ty == b'g' {
            continue;
        }
        let Some(rel) = safe_rel(&name) else {
            refused.push(name);
            continue;
        };
        let out = dest.join(&rel);
        match ty {
            b'5' => {
                let _ = std::fs::create_dir_all(&out);
            }
            b'0' | 0 | b'7' => {
                if let Some(p) = out.parent() {
                    std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                }
                std::fs::write(&out, &data).map_err(|e| e.to_string())?;
                files.push(out);
            }
            _ => refused.push(name),
        }
    }
    Ok((files, refused))
}
