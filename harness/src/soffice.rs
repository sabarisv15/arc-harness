//! Pure-Rust safe LibreOffice (`soffice`) runner replacing `soffice.py`.
//!
//! Security properties (`PKG-01`):
//! - Completely eliminates the `/tmp/lo_socket_shim.so` `LD_PRELOAD` vulnerability.
//! - Creates a unique UUID user profile directory with `0o700` permissions on Unix, cleaned up
//!   automatically via an RAII drop guard.
//! - Scrubs `LD_PRELOAD`, `LD_LIBRARY_PATH`, `DYLD_INSERT_LIBRARIES`, and `DYLD_LIBRARY_PATH`
//!   before spawning `soffice`.
//! - Enforces a strict output format allowlist and hard execution timeout (killing the child on timeout).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const ALLOWED_FORMATS: [&str; 10] = [
    "pdf", "docx", "pptx", "xlsx", "html", "txt", "png", "odt", "ods", "odp",
];

#[derive(Debug, Clone)]
pub struct ConvertResult {
    pub output_path: PathBuf,
    pub stdout: String,
    pub stderr: String,
}

/// RAII guard that deletes the private LibreOffice profile directory when dropped.
pub struct PrivateProfileGuard {
    path: PathBuf,
}

impl PrivateProfileGuard {
    pub fn create() -> Result<Self, String> {
        let path = create_private_profile_dir()?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PrivateProfileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Validate that `format` is in the strict allowlist (case-insensitive, returns lowercase).
pub fn validate_format(format: &str) -> Result<String, String> {
    let fmt = format.trim().to_ascii_lowercase();
    if ALLOWED_FORMATS.contains(&fmt.as_str()) {
        Ok(fmt)
    } else {
        Err(format!(
            "unsupported soffice target format {:?}; allowed: {}",
            format,
            ALLOWED_FORMATS.join(", ")
        ))
    }
}

/// Locate the `soffice` / `libreoffice` binary via `ARCNAVE_SOFFICE_BIN`, `PATH`, or standard OS locations.
pub fn find_soffice() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("ARCNAVE_SOFFICE_BIN") {
        let p = PathBuf::from(explicit.trim());
        if p.is_file() {
            return Some(p);
        }
    }

    let names: &[&str] = if cfg!(windows) {
        &["soffice.exe", "soffice.com", "soffice"]
    } else {
        &["soffice", "libreoffice"]
    };

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }

    let fallbacks: &[&str] = if cfg!(target_os = "macos") {
        &[
            "/Applications/LibreOffice.app/Contents/MacOS/soffice",
            "/usr/local/bin/soffice",
            "/opt/homebrew/bin/soffice",
        ]
    } else if cfg!(windows) {
        &[
            r"C:\Program Files\LibreOffice\program\soffice.exe",
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        ]
    } else {
        &[
            "/usr/bin/soffice",
            "/usr/bin/libreoffice",
            "/usr/local/bin/soffice",
            "/snap/bin/libreoffice",
        ]
    };

    for fb in fallbacks {
        let p = PathBuf::from(fb);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Create a unique, user-private (`0o700` on Unix) temporary profile directory under `std::env::temp_dir()`.
pub fn create_private_profile_dir() -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("arcnave-lo-{}", Uuid::new_v4().simple()));
    std::fs::create_dir(&dir)
        .map_err(|e| format!("failed to create private soffice profile dir: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o700);
        std::fs::set_permissions(&dir, perms)
            .map_err(|e| format!("failed to chmod 0700 private soffice profile dir: {e}"))?;
    }
    Ok(dir)
}

fn path_to_file_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
}

/// Convert `input` into `format` inside `out_dir` using headless LibreOffice with scrubbed env and timeout.
pub async fn convert(
    input: &Path,
    out_dir: &Path,
    format: &str,
    timeout_secs: u64,
) -> Result<ConvertResult, String> {
    let fmt = validate_format(format)?;
    if !input.is_file() {
        return Err(format!("input file does not exist: {}", input.display()));
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create output directory {}: {e}", out_dir.display()))?;

    let soffice_bin = find_soffice()
        .ok_or_else(|| "LibreOffice (soffice) binary not found in ARCNAVE_SOFFICE_BIN, PATH, or standard locations".to_string())?;

    let input_owned = input.to_path_buf();
    let out_dir_owned = out_dir.to_path_buf();
    let timeout = Duration::from_secs(timeout_secs.max(1));

    tokio::task::spawn_blocking(move || {
        let profile = PrivateProfileGuard::create()?;
        let user_install = format!("-env:UserInstallation={}", path_to_file_uri(profile.path()));

        let mut cmd = Command::new(&soffice_bin);
        cmd.arg("--headless")
            .arg("--nologo")
            .arg("--nodefault")
            .arg("--norestore")
            .arg(&user_install)
            .arg("--convert-to")
            .arg(&fmt)
            .arg("--outdir")
            .arg(&out_dir_owned)
            .arg(&input_owned)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env_remove("LD_PRELOAD")
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("DYLD_INSERT_LIBRARIES")
            .env_remove("DYLD_LIBRARY_PATH")
            .env("SAL_USE_VCLPLUGIN", "svp");

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn soffice ({}): {e}", soffice_bin.display()))?;

        let deadline = Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(format!(
                            "soffice conversion timed out after {}s",
                            timeout.as_secs()
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("error waiting for soffice: {e}"));
                }
            }
        }

        let output = child
            .wait_with_output()
            .map_err(|e| format!("failed to collect soffice output: {e}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

        if !output.status.success() {
            return Err(format!(
                "soffice exited with {}: {}",
                output.status,
                stderr.trim()
            ));
        }

        let stem = input_owned
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| "input file has no valid stem".to_string())?;
        let expected = out_dir_owned.join(format!("{stem}.{fmt}"));
        if !expected.is_file() {
            return Err(format!(
                "soffice reported success but output file was not found at {}",
                expected.display()
            ));
        }

        Ok(ConvertResult {
            output_path: expected,
            stdout,
            stderr,
        })
    })
    .await
    .map_err(|e| format!("soffice worker task failed: {e}"))?
}

// ------------------------------------------------------------------ Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkg01_private_profile_dir_is_0700_and_cleaned_up_on_drop() {
        let dir_path: PathBuf;
        {
            let guard = PrivateProfileGuard::create().expect("create private profile dir");
            dir_path = guard.path().to_path_buf();
            assert!(dir_path.is_dir());
            assert!(
                dir_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .starts_with("arcnave-lo-")
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&dir_path).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o700, "private profile dir must have 0o700 mode");
            }
        }
        assert!(
            !dir_path.exists(),
            "RAII guard must remove private profile directory on drop"
        );
    }

    #[test]
    fn format_allowlist_accepts_safe_and_rejects_unsafe() {
        for ok in ["pdf", "PDF", "docx", "pptx", "xlsx", "html", "txt", "png", "odt", "ods", "odp"]
        {
            assert!(validate_format(ok).is_ok(), "expected {ok} to be allowed");
        }
        for bad in ["exe", "sh", "pdf:calc_pdf_Export;rm -rf /", "", "../pdf"] {
            assert!(validate_format(bad).is_err(), "expected {bad} to be rejected");
        }
    }

    #[tokio::test]
    async fn convert_rejects_missing_input_file() {
        let missing = std::env::temp_dir().join(format!("nonexistent-{}.docx", Uuid::new_v4()));
        let out_dir = std::env::temp_dir().join(format!("out-{}", Uuid::new_v4()));
        let err = convert(&missing, &out_dir, "pdf", 5).await.unwrap_err();
        assert!(err.contains("does not exist"));
    }

    #[tokio::test]
    async fn convert_rejects_disallowed_format() {
        let tmp = std::env::temp_dir().join(format!("dummy-{}.txt", Uuid::new_v4()));
        let _ = std::fs::write(&tmp, "hello");
        let out_dir = std::env::temp_dir();
        let res = convert(&tmp, &out_dir, "sh", 5).await;
        let _ = std::fs::remove_file(&tmp);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("unsupported soffice target format"));
    }

    #[test]
    fn file_uri_formatting_is_valid() {
        let p = Path::new("/tmp/arcnave-lo-1234");
        assert_eq!(path_to_file_uri(p), "file:///tmp/arcnave-lo-1234");
    }
}
