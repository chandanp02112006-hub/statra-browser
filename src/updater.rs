use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const GITHUB_LATEST_API: &str =
    "https://api.github.com/repos/chandanp02112006-hub/statra-browser/releases/latest";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub state: String,          // "idle" | "checking" | "up_to_date" | "downloading" | "ready" | "error"
    pub latest_version: String,
    pub message: String,
}

impl Default for UpdateStatus {
    fn default() -> Self {
        Self {
            state: "idle".into(),
            latest_version: env!("CARGO_PKG_VERSION").into(),
            message: format!("Auto-updates enabled (v{})", env!("CARGO_PKG_VERSION")),
        }
    }
}

fn cmd_quiet(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    c
}

fn parse_semver(tag: &str) -> (u64, u64, u64) {
    let clean = tag.trim().trim_start_matches('v').trim_start_matches('V');
    let core = clean.split('-').next().unwrap_or(clean);
    let mut parts = core.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

fn expected_asset_suffix() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "-windows-arm64.exe"
    }
    #[cfg(all(target_os = "windows", not(target_arch = "aarch64")))]
    {
        "-windows-x64.exe"
    }
    #[cfg(target_os = "macos")]
    {
        "-macos-arm64.dmg"
    }
    #[cfg(target_os = "linux")]
    {
        "-x86_64.AppImage"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        ""
    }
}

fn fetch_json(url: &str) -> Option<String> {
    if let Ok(out) = cmd_quiet("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "8",
            "--max-time",
            "20",
            "-H",
            "User-Agent: statra-browser",
            "-H",
            "Accept: application/vnd.github+json",
            url,
        ])
        .output()
    {
        if out.status.success() && !out.stdout.is_empty() {
            return String::from_utf8(out.stdout).ok();
        }
    }

    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; (Invoke-WebRequest -UseBasicParsing -Headers @{{'User-Agent'='statra-browser'}} -Uri '{}').Content",
            url
        );
        if let Ok(out) = cmd_quiet("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .output()
        {
            if out.status.success() && !out.stdout.is_empty() {
                return String::from_utf8(out.stdout).ok();
            }
        }
    }

    None
}

fn download_file(url: &str, dest: &Path) -> bool {
    let dest_str = dest.to_string_lossy().to_string();
    if let Ok(status) = cmd_quiet("curl")
        .args([
            "-fsSL",
            "-L",
            "--connect-timeout",
            "15",
            "--max-time",
            "180",
            "-H",
            "User-Agent: statra-browser",
            "-o",
            &dest_str,
            url,
        ])
        .status()
    {
        if status.success() && dest.exists() {
            return true;
        }
    }

    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Headers @{{'User-Agent'='statra-browser'}} -Uri '{}' -OutFile '{}'",
            url,
            dest_str.replace('\'', "''")
        );
        if let Ok(status) = cmd_quiet("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .status()
        {
            if status.success() && dest.exists() {
                return true;
            }
        }
    }

    false
}

fn verify_downloaded_binary(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() < 256 * 1024 {
        return false;
    }
    let Ok(bytes) = fs::read(path) else {
        return false;
    };
    if bytes.len() < 4 {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        return bytes[0] == b'M' && bytes[1] == b'Z';
    }
    #[cfg(target_os = "linux")]
    {
        return bytes[0] == 0x7f && bytes[1] == b'E' && bytes[2] == b'L' && bytes[3] == b'F';
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        true
    }
}

pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = PathBuf::from(format!("{}.old", exe.to_string_lossy()));
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }
}

fn apply_downloaded_update(downloaded: &Path, asset_name: &str, version: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        let _ = asset_name;
        if let Ok(exe) = std::env::current_exe() {
            let old = PathBuf::from(format!("{}.old", exe.to_string_lossy()));
            let _ = fs::remove_file(&old);
            if fs::rename(&exe, &old).is_ok() {
                let placed = fs::rename(downloaded, &exe).is_ok()
                    || (fs::copy(downloaded, &exe).is_ok() && {
                        let _ = fs::remove_file(downloaded);
                        true
                    });
                if placed {
                    return format!(
                        "Updated to v{} automatically — restart statra-browser to use it",
                        version
                    );
                } else {
                    let _ = fs::rename(&old, &exe);
                }
            }
        }
        return format!(
            "Downloaded v{} to {}",
            version,
            downloaded.to_string_lossy()
        );
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = asset_name;
        let _ = fs::set_permissions(downloaded, fs::Permissions::from_mode(0o755));
        if let Ok(appimage_path) = std::env::var("APPIMAGE") {
            let target = PathBuf::from(&appimage_path);
            let backup = PathBuf::from(format!("{}.old", appimage_path));
            let _ = fs::remove_file(&backup);
            if fs::rename(&target, &backup).is_ok() {
                let placed = fs::rename(downloaded, &target).is_ok()
                    || (fs::copy(downloaded, &target).is_ok() && {
                        let _ = fs::set_permissions(&target, fs::Permissions::from_mode(0o755));
                        let _ = fs::remove_file(downloaded);
                        true
                    });
                if placed {
                    let _ = fs::remove_file(&backup);
                    return format!(
                        "Updated AppImage to v{} automatically — restart statra-browser to use it",
                        version
                    );
                } else {
                    let _ = fs::rename(&backup, &target);
                }
            }
        }
        return format!(
            "Downloaded v{} AppImage to {}",
            version,
            downloaded.to_string_lossy()
        );
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(dl_dir) = dirs::download_dir() {
            let dest = dl_dir.join(asset_name);
            if fs::copy(downloaded, &dest).is_ok() {
                let _ = fs::remove_file(downloaded);
                return format!(
                    "Downloaded v{} to Downloads ({})",
                    version,
                    asset_name
                );
            }
        }
        return format!(
            "Downloaded v{} to {}",
            version,
            downloaded.to_string_lossy()
        );
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = asset_name;
        format!("Downloaded v{} to {}", version, downloaded.to_string_lossy())
    }
}

pub fn run_silent_auto_update<F>(updates_dir: PathBuf, mut on_status: F)
where
    F: FnMut(UpdateStatus),
{
    cleanup_old_binary();
    let current_ver = env!("CARGO_PKG_VERSION");
    let suffix = expected_asset_suffix();
    if suffix.is_empty() {
        return;
    }

    on_status(UpdateStatus {
        state: "checking".into(),
        latest_version: current_ver.into(),
        message: "Checking GitHub Releases…".into(),
    });

    let Some(body) = fetch_json(GITHUB_LATEST_API) else {
        on_status(UpdateStatus {
            state: "idle".into(),
            latest_version: current_ver.into(),
            message: format!("Auto-updates enabled (v{})", current_ver),
        });
        return;
    };

    let Ok(val) = serde_json::from_str::<Value>(&body) else {
        return;
    };
    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if tag.is_empty() {
        return;
    }

    let latest_clean = tag.trim_start_matches('v').trim_start_matches('V');
    if parse_semver(latest_clean) <= parse_semver(current_ver) {
        on_status(UpdateStatus {
            state: "up_to_date".into(),
            latest_version: current_ver.into(),
            message: format!("Up to date (v{}) · Auto-updates active", current_ver),
        });
        return;
    }

    let Some(assets) = val.get("assets").and_then(|v| v.as_array()) else {
        return;
    };

    let mut chosen: Option<(String, String)> = None;
    for a in assets {
        let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let dl_url = a
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if name.ends_with(suffix) && !dl_url.is_empty() {
            chosen = Some((name.to_string(), dl_url.to_string()));
            break;
        }
    }

    let Some((asset_name, dl_url)) = chosen else {
        on_status(UpdateStatus {
            state: "idle".into(),
            latest_version: latest_clean.into(),
            message: format!("v{} released (waiting for platform build)", latest_clean),
        });
        return;
    };

    on_status(UpdateStatus {
        state: "downloading".into(),
        latest_version: latest_clean.into(),
        message: format!("Downloading v{} in background…", latest_clean),
    });

    let _ = fs::create_dir_all(&updates_dir);
    let part_path = updates_dir.join(format!("{}.part", asset_name));
    let final_path = updates_dir.join(&asset_name);
    let _ = fs::remove_file(&part_path);

    if !download_file(&dl_url, &part_path) || !verify_downloaded_binary(&part_path) {
        let _ = fs::remove_file(&part_path);
        on_status(UpdateStatus {
            state: "error".into(),
            latest_version: latest_clean.into(),
            message: format!("Auto-update v{} retry queued for next launch", latest_clean),
        });
        return;
    }

    let _ = fs::remove_file(&final_path);
    if fs::rename(&part_path, &final_path).is_err() {
        let _ = fs::copy(&part_path, &final_path);
        let _ = fs::remove_file(&part_path);
    }

    let msg = apply_downloaded_update(&final_path, &asset_name, latest_clean);
    on_status(UpdateStatus {
        state: "ready".into(),
        latest_version: latest_clean.into(),
        message: msg,
    });
}
