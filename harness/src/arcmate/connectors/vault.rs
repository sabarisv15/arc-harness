//! Credential vault (item 16's secure entry form stores here; item 9 injects by handle). The model only ever sees
//! handles such as `cred:telegram/default`; values never enter the context, logs or tool output (`redact`).
//! At rest: `<data_dir>/arcmate/vault.json`, owner-only (0600), values sealed with a SHA-256 keystream keyed by a
//! separate 0600 key file, so a copied vault file alone does not reveal secrets.

use base64::Engine;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Vault {
    path: PathBuf,
    key: [u8; 32],
    data: Mutex<BTreeMap<String, BTreeMap<String, String>>>,
}

fn private_write(p: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, p).map_err(|e| e.to_string())
}

fn keystream(key: &[u8; 32], nonce: &[u8], n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n + 32);
    let mut ctr: u64 = 0;
    while out.len() < n {
        let mut b = key.to_vec();
        b.extend_from_slice(nonce);
        b.extend_from_slice(&ctr.to_le_bytes());
        out.extend_from_slice(&crate::mcp_oauth::sha256(&b));
        ctr += 1;
    }
    out.truncate(n);
    out
}

fn seal(key: &[u8; 32], plain: &str) -> String {
    let nonce = uuid::Uuid::new_v4().into_bytes();
    let ks = keystream(key, &nonce, plain.len());
    let mut v = nonce.to_vec();
    v.extend(plain.bytes().zip(ks).map(|(a, b)| a ^ b));
    base64::engine::general_purpose::STANDARD.encode(v)
}

fn open(key: &[u8; 32], sealed: &str) -> Option<String> {
    let v = base64::engine::general_purpose::STANDARD.decode(sealed).ok()?;
    if v.len() < 16 {
        return None;
    }
    let (nonce, body) = v.split_at(16);
    let ks = keystream(key, nonce, body.len());
    String::from_utf8(body.iter().zip(ks).map(|(a, b)| a ^ b).collect()).ok()
}

pub fn valid_handle(h: &str) -> bool {
    h.starts_with("cred:") && h.len() > 5 && h.len() < 120
        && h[5..].chars().all(|c| c.is_ascii_alphanumeric() || "_-./@".contains(c))
}

impl Vault {
    pub fn open(dir: &Path) -> Vault {
        let kp = dir.join("vault.key");
        let key = match std::fs::read(&kp) {
            Ok(k) if k.len() == 32 => {
                let mut a = [0u8; 32];
                a.copy_from_slice(&k);
                a
            }
            _ => {
                let mut seed = uuid::Uuid::new_v4().into_bytes().to_vec();
                seed.extend(uuid::Uuid::new_v4().into_bytes());
                let k = crate::mcp_oauth::sha256(&seed);
                let _ = private_write(&kp, &k);
                k
            }
        };
        let path = dir.join("vault.json");
        let raw: BTreeMap<String, BTreeMap<String, String>> =
            std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let data = raw.into_iter().map(|(h, f)| (h, f.into_iter().filter_map(|(k, v)| open(&key, &v).map(|p| (k, p))).collect()))
            .collect();
        Vault { path, key, data: Mutex::new(data) }
    }

    fn persist(&self, d: &BTreeMap<String, BTreeMap<String, String>>) -> Result<(), String> {
        let sealed: BTreeMap<&String, BTreeMap<&String, String>> =
            d.iter().map(|(h, f)| (h, f.iter().map(|(k, v)| (k, seal(&self.key, v))).collect())).collect();
        private_write(&self.path, serde_json::to_string(&sealed).unwrap_or_default().as_bytes())
    }

    pub fn put(&self, handle: &str, fields: BTreeMap<String, String>) -> Result<(), String> {
        if !valid_handle(handle) {
            return Err(format!("bad credential handle {handle}"));
        }
        let mut d = self.data.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        d.entry(handle.to_string()).or_default().extend(fields);
        self.persist(&d)
    }

    /// Crate-internal: the secret value for injection (env, headers). Never return this to the model.
    pub fn field(&self, handle: &str, field: &str) -> Option<String> {
        self.data.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(handle)?.get(field).cloned()
    }

    pub fn fields_of(&self, handle: &str) -> Vec<String> {
        self.data.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(handle).map(|f| f.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn has(&self, handle: &str) -> bool {
        self.data.lock().unwrap_or_else(std::sync::PoisonError::into_inner).contains_key(handle)
    }

    pub fn delete(&self, handle: &str) -> Result<bool, String> {
        let mut d = self.data.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let had = d.remove(handle).is_some();
        self.persist(&d)?;
        Ok(had)
    }

    pub fn handles(&self) -> Vec<String> {
        self.data.lock().unwrap_or_else(std::sync::PoisonError::into_inner).keys().cloned().collect()
    }

    /// Replace every stored secret value (6+ chars) found in `text` with `[secret:<handle>]`.
    pub fn redact(&self, text: &str) -> String {
        let d = self.data.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut out = text.to_string();
        for (h, f) in d.iter() {
            for v in f.values() {
                if v.len() >= 6 && out.contains(v.as_str()) {
                    out = out.replace(v.as_str(), &format!("[secret:{h}]"));
                }
            }
        }
        crate::gates::redact_tokens(&out).0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seal_roundtrip_persist_redact() {
        let dir = std::env::temp_dir().join(format!("arcmate-vault-{}", uuid::Uuid::new_v4()));
        let v = Vault::open(&dir);
        assert!(v.put("bad", BTreeMap::new()).is_err());
        v.put("cred:tg/main", BTreeMap::from([("bot_token".to_string(), "123456:ABCDEFsecret".to_string())])).unwrap();
        let raw = std::fs::read_to_string(dir.join("vault.json")).unwrap();
        assert!(!raw.contains("ABCDEFsecret"), "sealed at rest");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join("vault.json")).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let v2 = Vault::open(&dir);
        assert_eq!(v2.field("cred:tg/main", "bot_token").as_deref(), Some("123456:ABCDEFsecret"));
        assert_eq!(v2.redact("url /bot123456:ABCDEFsecret/send"), "url /bot[secret:cred:tg/main]/send");
        assert!(v2.delete("cred:tg/main").unwrap());
        assert!(!Vault::open(&dir).has("cred:tg/main"));
    }
}
