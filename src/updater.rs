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

#[cfg(target_os = "windows")]
pub fn windows_install_exe_path() -> Option<PathBuf> {
    let local_app_data = std::env::var_os("LOCALAPPDATA")?;
    Some(
        PathBuf::from(local_app_data)
            .join("Programs")
            .join("statra-browser")
            .join("statra-browser.exe"),
    )
}

#[cfg(target_os = "windows")]
fn register_windows_start_menu_and_apps(installed_exe: &Path, version: &str) {
    let exe_str = installed_exe.to_string_lossy().replace('\'', "''");
    let install_dir = installed_exe
        .parent()
        .map(|p| p.to_string_lossy().replace('\'', "''"))
        .unwrap_or_default();
    let ver_str = version.replace('\'', "''");
    let script = format!(
        r#"$ErrorActionPreference='SilentlyContinue';
$exe='{exe}';
$dir='{dir}';
$ver='{ver}';
$sm=Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Statra Browser.lnk';
$ws=New-Object -ComObject WScript.Shell;
$sc=$ws.CreateShortcut($sm);
$sc.TargetPath=$exe;
$sc.WorkingDirectory=$dir;
$sc.IconLocation="$exe,0";
$sc.Description='Statra Browser';
$sc.Save();
$rk='HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\statra-browser';
New-Item -Path $rk -Force | Out-Null;
Set-ItemProperty -Path $rk -Name 'DisplayName' -Value 'Statra Browser';
Set-ItemProperty -Path $rk -Name 'DisplayVersion' -Value $ver;
Set-ItemProperty -Path $rk -Name 'Publisher' -Value 'Statra Browser';
Set-ItemProperty -Path $rk -Name 'InstallLocation' -Value $dir;
Set-ItemProperty -Path $rk -Name 'DisplayIcon' -Value $exe;
Set-ItemProperty -Path $rk -Name 'NoModify' -Value 1 -Type DWord;
Set-ItemProperty -Path $rk -Name 'NoRepair' -Value 1 -Type DWord;
$uninst="powershell -NoProfile -WindowStyle Hidden -Command `"Remove-Item -Recurse -Force '$dir'; Remove-Item -Force '$sm'; Remove-Item -Recurse -Force '$rk'`"";
Set-ItemProperty -Path $rk -Name 'UninstallString' -Value $uninst;

$openCmd="`"$exe`" `"%1`"";
$appKey='HKCU:\Software\Classes\Applications\statra-browser.exe';
New-Item -Path "$appKey\DefaultIcon" -Force | Out-Null;
New-Item -Path "$appKey\shell\open\command" -Force | Out-Null;
New-Item -Path "$appKey\SupportedTypes" -Force | Out-Null;
Set-ItemProperty -Path $appKey -Name 'FriendlyAppName' -Value 'Statra Browser';
Set-ItemProperty -Path "$appKey\DefaultIcon" -Name '(default)' -Value "$exe,0";
Set-ItemProperty -Path "$appKey\shell\open\command" -Name '(default)' -Value $openCmd;

$allExts=@('.pdf','.htm','.html','.xhtml','.shtml','.svg','.webp','.mhtml','.mht','.xml','.png','.jpg','.jpeg','.gif','.txt','.md');
foreach ($ext in $allExts) {{
    Set-ItemProperty -Path "$appKey\SupportedTypes" -Name $ext -Value '';
}}

foreach ($pidPair in @(
    @('StatraBrowserPDF','Statra Browser PDF Document'),
    @('StatraBrowserHTML','Statra Browser HTML Document')
)) {{
    $pk="HKCU:\Software\Classes\$($pidPair[0])";
    New-Item -Path "$pk\DefaultIcon" -Force | Out-Null;
    New-Item -Path "$pk\shell\open\command" -Force | Out-Null;
    Set-ItemProperty -Path $pk -Name '(default)' -Value $pidPair[1];
    Set-ItemProperty -Path "$pk\DefaultIcon" -Name '(default)' -Value "$exe,0";
    Set-ItemProperty -Path "$pk\shell\open\command" -Name '(default)' -Value $openCmd;
}}

New-Item -Path 'HKCU:\Software\Classes\.pdf\OpenWithProgids' -Force | Out-Null;
Set-ItemProperty -Path 'HKCU:\Software\Classes\.pdf\OpenWithProgids' -Name 'StatraBrowserPDF' -Value '';
foreach ($webExt in @('.htm','.html','.xhtml','.shtml','.svg','.webp','.mhtml','.mht','.xml')) {{
    $owp="HKCU:\Software\Classes\$webExt\OpenWithProgids";
    New-Item -Path $owp -Force | Out-Null;
    Set-ItemProperty -Path $owp -Name 'StatraBrowserHTML' -Value '';
}}

$smi='HKCU:\Software\Clients\StartMenuInternet\StatraBrowser';
New-Item -Path "$smi\DefaultIcon" -Force | Out-Null;
New-Item -Path "$smi\shell\open\command" -Force | Out-Null;
New-Item -Path "$smi\Capabilities\FileAssociations" -Force | Out-Null;
New-Item -Path "$smi\Capabilities\URLAssociations" -Force | Out-Null;
Set-ItemProperty -Path $smi -Name '(default)' -Value 'Statra Browser';
Set-ItemProperty -Path "$smi\DefaultIcon" -Name '(default)' -Value "$exe,0";
Set-ItemProperty -Path "$smi\shell\open\command" -Name '(default)' -Value "`"$exe`"";
Set-ItemProperty -Path "$smi\Capabilities" -Name 'ApplicationName' -Value 'Statra Browser';
Set-ItemProperty -Path "$smi\Capabilities" -Name 'ApplicationDescription' -Value 'Fast, private desktop browser with Spaces and Shields';
Set-ItemProperty -Path "$smi\Capabilities" -Name 'ApplicationIcon' -Value "$exe,0";
Set-ItemProperty -Path "$smi\Capabilities\FileAssociations" -Name '.pdf' -Value 'StatraBrowserPDF';
foreach ($webExt in @('.htm','.html','.xhtml','.shtml','.svg','.webp','.mhtml','.mht','.xml')) {{
    Set-ItemProperty -Path "$smi\Capabilities\FileAssociations" -Name $webExt -Value 'StatraBrowserHTML';
}}
Set-ItemProperty -Path "$smi\Capabilities\URLAssociations" -Name 'http' -Value 'StatraBrowserHTML';
Set-ItemProperty -Path "$smi\Capabilities\URLAssociations" -Name 'https' -Value 'StatraBrowserHTML';
New-Item -Path 'HKCU:\Software\RegisteredApplications' -Force | Out-Null;
Set-ItemProperty -Path 'HKCU:\Software\RegisteredApplications' -Name 'StatraBrowser' -Value 'Software\Clients\StartMenuInternet\StatraBrowser\Capabilities';

Add-Type -Namespace StatraShell -Name Native -MemberDefinition '[System.Runtime.InteropServices.DllImport("shell32.dll")] public static extern void SHChangeNotify(int wEventId, uint uFlags, System.IntPtr dwItem1, System.IntPtr dwItem2);';
[StatraShell.Native]::SHChangeNotify(0x08000000, 0x0000, [System.IntPtr]::Zero, [System.IntPtr]::Zero);
"#,
        exe = exe_str,
        dir = install_dir,
        ver = ver_str
    );
    let _ = cmd_quiet("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .status();
}

/// Ensures statra-browser is installed under %LOCALAPPDATA%\Programs\statra-browser\
/// and registered in Windows Start Menu + Settings -> Apps -> Installed Apps (no admin needed).
pub fn ensure_windows_installed() {
    #[cfg(target_os = "windows")]
    {
        let Ok(current_exe) = std::env::current_exe() else {
            return;
        };
        let Some(target_exe) = windows_install_exe_path() else {
            return;
        };
        if let Some(parent) = target_exe.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let same_path = current_exe
            .to_string_lossy()
            .eq_ignore_ascii_case(&target_exe.to_string_lossy());
        if !same_path {
            let old = PathBuf::from(format!("{}.old", target_exe.to_string_lossy()));
            let _ = fs::remove_file(&old);
            if target_exe.exists() {
                let _ = fs::rename(&target_exe, &old);
            }
            if fs::copy(&current_exe, &target_exe).is_err() && old.exists() {
                let _ = fs::rename(&old, &target_exe);
            } else {
                let _ = fs::remove_file(&old);
            }
        }
        if target_exe.exists() {
            register_windows_start_menu_and_apps(&target_exe, env!("CARGO_PKG_VERSION"));
            register_background_updater_schedule(&target_exe);
        }
    }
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
        "-macos-apple-silicon.dmg"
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
    #[cfg(target_os = "windows")]
    {
        if let Some(inst) = windows_install_exe_path() {
            let old = PathBuf::from(format!("{}.old", inst.to_string_lossy()));
            if old.exists() {
                let _ = fs::remove_file(old);
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn replace_windows_exe(target: &Path, new_bin: &Path) -> bool {
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let old = PathBuf::from(format!("{}.old", target.to_string_lossy()));
    let _ = fs::remove_file(&old);
    if target.exists() {
        if fs::rename(target, &old).is_err() {
            return false;
        }
    }
    if fs::copy(new_bin, target).is_ok() {
        true
    } else {
        if old.exists() {
            let _ = fs::rename(&old, target);
        }
        false
    }
}

fn apply_downloaded_update(downloaded: &Path, asset_name: &str, version: &str) -> String {
    #[cfg(target_os = "windows")]
    {
        let _ = asset_name;
        let mut updated_any = false;
        if let Ok(exe) = std::env::current_exe() {
            if replace_windows_exe(&exe, downloaded) {
                updated_any = true;
            }
        }
        if let Some(inst) = windows_install_exe_path() {
            let already_same = std::env::current_exe()
                .ok()
                .map(|c| c.to_string_lossy().eq_ignore_ascii_case(&inst.to_string_lossy()))
                .unwrap_or(false);
            if !already_same {
                if replace_windows_exe(&inst, downloaded) {
                    updated_any = true;
                }
            }
            if inst.exists() {
                register_windows_start_menu_and_apps(&inst, version);
            }
        }
        if updated_any {
            let _ = fs::remove_file(downloaded);
            return format!(
                "Updated to v{} automatically — restart statra-browser to use it",
                version
            );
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

/// Registers a silent per-user OS background schedule (every 2 hours) so statra-browser
/// checks, downloads, and applies updates automatically even when the browser is closed.
pub fn register_background_updater_schedule(exe_path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let tr = format!("\"{}\" --background-update", exe_path.to_string_lossy());
        let _ = cmd_quiet("schtasks")
            .args([
                "/Create",
                "/TN",
                "StatraBrowserAutoUpdate",
                "/TR",
                &tr,
                "/SC",
                "HOURLY",
                "/MO",
                "2",
                "/F",
            ])
            .status();
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(cfg) = dirs::config_dir() {
            let unit_dir = cfg.join("systemd").join("user");
            if fs::create_dir_all(&unit_dir).is_ok() {
                let svc = format!(
                    "[Unit]\nDescription=Statra Browser Background Auto-Updater\n\n[Service]\nType=oneshot\nExecStart=\"{}\" --background-update\n",
                    exe_path.to_string_lossy()
                );
                let tmr = "[Unit]\nDescription=Run Statra Browser Auto-Updater every 2 hours\n\n[Timer]\nOnBootSec=10min\nOnUnitActiveSec=2h\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n";
                let _ = fs::write(unit_dir.join("statra-browser-updater.service"), svc);
                let _ = fs::write(unit_dir.join("statra-browser-updater.timer"), tmr);
                let _ = cmd_quiet("systemctl").args(["--user", "daemon-reload"]).status();
                let _ = cmd_quiet("systemctl").args(["--user", "enable", "--now", "statra-browser-updater.timer"]).status();
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs::home_dir() {
            let agents = home.join("Library").join("LaunchAgents");
            if fs::create_dir_all(&agents).is_ok() {
                let plist_path = agents.join("app.statra.browser.updater.plist");
                let plist = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>app.statra.browser.updater</string>\n<key>ProgramArguments</key><array><string>{}</string><string>--background-update</string></array>\n<key>StartInterval</key><integer>7200</integer>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n",
                    exe_path.to_string_lossy()
                );
                let _ = fs::write(&plist_path, plist);
                let _ = cmd_quiet("launchctl").args(["load", "-w"]).arg(&plist_path).status();
            }
        }
    }
}

pub fn ensure_background_updater_registered() {
    #[cfg(target_os = "windows")]
    {
        if let Some(target_exe) = windows_install_exe_path() {
            if target_exe.exists() {
                register_background_updater_schedule(&target_exe);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(cur) = std::env::current_exe() {
            register_background_updater_schedule(&cur);
        }
    }
}
