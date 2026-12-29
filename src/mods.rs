use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModManifest {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub version: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub version: String,
    pub enabled: bool,
    pub chrome_css: String,
    pub is_builtin: bool,
}

#[derive(Debug, Clone)]
pub struct LoadedMod {
    pub manifest: ModManifest,
    pub dir: PathBuf,
    pub chrome_css: String,
    pub content_css: String,
}

#[derive(Debug, Deserialize)]
struct ChromeManifest {
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    content_scripts: Vec<ChromeContentScript>,
}

#[derive(Debug, Deserialize)]
struct ChromeContentScript {
    #[serde(default)]
    matches: Vec<String>,
    #[serde(default)]
    js: Vec<String>,
    #[serde(default)]
    css: Vec<String>,
}

pub struct ModManager {
    pub config_root: PathBuf,
    pub mods: Vec<LoadedMod>,
    pub userscripts: Vec<(String, String)>,
    pub content_extensions: Vec<(Vec<String>, String, String)>,
}

impl ModManager {
    pub fn init() -> Self {
        let config_root = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("zen-rust-browser");

        let mods_dir = config_root.join("mods");
        let scripts_dir = config_root.join("scripts");
        let ext_dir = config_root.join("extensions");

        let _ = fs::create_dir_all(&mods_dir);
        let _ = fs::create_dir_all(&scripts_dir);
        let _ = fs::create_dir_all(&ext_dir);

        seed_user_zen_mods(&mods_dir);

        let mut mgr = Self {
            config_root,
            mods: Vec::new(),
            userscripts: Vec::new(),
            content_extensions: Vec::new(),
        };
        mgr.reload();
        mgr
    }

    pub fn reload(&mut self) {
        self.mods.clear();
        self.userscripts.clear();
        self.content_extensions.clear();

        let mods_dir = self.config_root.join("mods");
        if let Ok(entries) = fs::read_dir(&mods_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                if let Ok(raw) = fs::read_to_string(path.join("mod.json")) {
                    if let Ok(manifest) = serde_json::from_str::<ModManifest>(&raw) {
                        let chrome_css = fs::read_to_string(path.join("chrome.css")).unwrap_or_default();
                        let content_css = fs::read_to_string(path.join("content.css")).unwrap_or_default();
                        self.mods.push(LoadedMod {
                            manifest,
                            dir: path,
                            chrome_css,
                            content_css,
                        });
                    }
                }
            }
        }
        self.mods.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));

        let scripts_dir = self.config_root.join("scripts");
        if let Ok(entries) = fs::read_dir(&scripts_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.to_string_lossy().ends_with(".user.js") {
                    if let Ok(code) = fs::read_to_string(&path) {
                        let pattern = extract_userscript_match(&code).unwrap_or_else(|| "*".into());
                        self.userscripts.push((pattern, code));
                    }
                }
            }
        }

        let ext_dir = self.config_root.join("extensions");
        if let Ok(entries) = fs::read_dir(&ext_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                normalize_firefox_extension_for_chromium(&path, false);
                ensure_extension_popup_accessible(&path);
                if let Ok(raw) = fs::read_to_string(path.join("manifest.json")) {
                    if let Ok(cm) = serde_json::from_str::<ChromeManifest>(&raw) {
                        for cs in cm.content_scripts {
                            let mut css_bundle = String::new();
                            for f in cs.css {
                                if let Ok(c) = fs::read_to_string(path.join(f)) {
                                    css_bundle.push_str(&c);
                                    css_bundle.push('\n');
                                }
                            }
                            let mut js_bundle = String::new();
                            for f in cs.js {
                                if let Ok(j) = fs::read_to_string(path.join(f)) {
                                    js_bundle.push_str(&j);
                                    js_bundle.push('\n');
                                }
                            }
                            self.content_extensions.push((cs.matches, css_bundle, js_bundle));
                        }
                    }
                }
            }
        }
    }

    pub fn install_extension_from_path(&mut self, raw_path: &str) -> Result<(String, String, String, String, String), String> {
        let trimmed = raw_path.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty() {
            return Err("Enter a file or folder path (.xpi, .crx, .zip, .user.js, or unpacked folder)".into());
        }
        let expanded = if let Some(rest) = trimmed.strip_prefix("~/") {
            dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(rest)
        } else {
            PathBuf::from(trimmed)
        };
        if !expanded.exists() {
            return Err(format!("Path not found: {}", expanded.display()));
        }

        let ext_lower = expanded
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let file_name_str = expanded
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("extension")
            .to_string();

        // 1. Userscript (.user.js / .js)
        if file_name_str.ends_with(".user.js") || ext_lower == "js" {
            let code = fs::read_to_string(&expanded).map_err(|e| format!("Failed to read script: {e}"))?;
            let us_dir = self.config_root.join("userscripts");
            let _ = fs::create_dir_all(&us_dir);
            let target = us_dir.join(&file_name_str);
            fs::write(&target, &code).map_err(|e| format!("Failed to save userscript: {e}"))?;
            let mut name = file_name_str.trim_end_matches(".user.js").trim_end_matches(".js").to_string();
            let mut version = "1.0".to_string();
            for line in code.lines().take(40) {
                let l = line.trim();
                if let Some(rest) = l.strip_prefix("// @name") {
                    let v = rest.trim();
                    if !v.is_empty() { name = v.to_string(); }
                } else if let Some(rest) = l.strip_prefix("// @version") {
                    let v = rest.trim();
                    if !v.is_empty() { version = v.to_string(); }
                }
            }
            self.reload();
            return Ok((name, version, "Userscript".into(), target.to_string_lossy().to_string(), String::new()));
        }

        // 2. Firefox .xpi, Chrome .crx, .zip, or unpacked WebExtension folder
        let ext_root = self.config_root.join("extensions");
        let _ = fs::create_dir_all(&ext_root);
        let slug: String = expanded
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("ext")
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
            .collect();
        let dest_dir = ext_root.join(format!("{}-{}", slug, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)));
        let _ = fs::create_dir_all(&dest_dir);

        let mut crx_pub_key_b64: Option<String> = None;
        let source = if expanded.is_dir() {
            fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
                fs::create_dir_all(dst)?;
                for entry in fs::read_dir(src)? {
                    let entry = entry?;
                    let ty = entry.file_type()?;
                    if ty.is_dir() {
                        copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
                    } else {
                        fs::copy(entry.path(), dst.join(entry.file_name()))?;
                    }
                }
                Ok(())
            }
            copy_dir_all(&expanded, &dest_dir).map_err(|e| format!("Failed to copy folder: {e}"))?;
            "WebExtension".to_string()
        } else if ext_lower == "xpi" || ext_lower == "zip" || ext_lower == "crx" {
            let mut zip_to_extract = expanded.clone();
            let mut temp_zip: Option<PathBuf> = None;
            if ext_lower == "crx" {
                let bytes = fs::read(&expanded).map_err(|e| format!("Failed to read .crx: {e}"))?;
                if let Some(pk) = extract_crx_public_key(&bytes) {
                    crx_pub_key_b64 = Some(b64_encode(&pk));
                }
                let zip_offset = bytes
                    .windows(4)
                    .position(|w| w == b"PK\x03\x04")
                    .ok_or_else(|| "Invalid .crx package (ZIP payload not found)".to_string())?;
                let tmp = ext_root.join(format!("{slug}-tmp.zip"));
                fs::write(&tmp, &bytes[zip_offset..]).map_err(|e| format!("Failed to unpack .crx: {e}"))?;
                zip_to_extract = tmp.clone();
                temp_zip = Some(tmp);
            }
            #[cfg(not(target_os = "windows"))]
            let extracted_ok = std::process::Command::new("unzip")
                .arg("-oq")
                .arg(&zip_to_extract)
                .arg("-d")
                .arg(&dest_dir)
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            #[cfg(target_os = "windows")]
            let extracted_ok = {
                use std::os::windows::process::CommandExt;
                let tar_ok = std::process::Command::new("tar")
                    .arg("-xf")
                    .arg(&zip_to_extract)
                    .arg("-C")
                    .arg(&dest_dir)
                    .creation_flags(0x08000000)
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if tar_ok {
                    true
                } else {
                    let zip_esc = zip_to_extract.to_string_lossy().replace("'", "''");
                    let dest_esc = dest_dir.to_string_lossy().replace("'", "''");
                    let ps_script = format!(
                        "Expand-Archive -LiteralPath '{zip_esc}' -DestinationPath '{dest_esc}' -Force"
                    );
                    std::process::Command::new("powershell")
                        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
                        .creation_flags(0x08000000)
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                }
            };
            if let Some(t) = temp_zip { let _ = fs::remove_file(t); }
            if !extracted_ok {
                let _ = fs::remove_dir_all(&dest_dir);
                return Err("Failed to extract archive (ensure unzip/tar/PowerShell is available and file is a valid .xpi/.crx/.zip)".into());
            }
            if ext_lower == "xpi" { "Firefox AMO".into() }
            else if ext_lower == "crx" { "Chrome Web Store".into() }
            else { "WebExtension".into() }
        } else {
            let _ = fs::remove_dir_all(&dest_dir);
            return Err("Unsupported format. Use Firefox .xpi, Chrome .crx, .zip, .user.js, or an unpacked folder.".into());
        };

        let manifest_path = dest_dir.join("manifest.json");
        let raw_manifest = fs::read_to_string(&manifest_path).map_err(|_| {
            let _ = fs::remove_dir_all(&dest_dir);
            "No manifest.json found inside package".to_string()
        })?;
        if let Some(ref key_b64) = crx_pub_key_b64 {
            if let Ok(mut mj) = serde_json::from_str::<serde_json::Value>(&raw_manifest) {
                if let Some(obj) = mj.as_object_mut() {
                    if !obj.contains_key("key") {
                        obj.insert("key".to_string(), serde_json::Value::String(key_b64.clone()));
                        if let Ok(updated) = serde_json::to_string_pretty(&mj) {
                            let _ = fs::write(&manifest_path, updated);
                        }
                    }
                }
            }
        }
        normalize_firefox_extension_for_chromium(&dest_dir, ext_lower == "xpi");
        ensure_extension_popup_accessible(&dest_dir);
        let raw_manifest = fs::read_to_string(&manifest_path).unwrap_or(raw_manifest);
        let cm: ChromeManifest = serde_json::from_str(&raw_manifest).map_err(|e| {
            let _ = fs::remove_dir_all(&dest_dir);
            format!("Invalid manifest.json: {e}")
        })?;
        let name = if cm.name.trim().is_empty() || cm.name.starts_with("__MSG_") {
            slug.replace('-', " ")
        } else {
            cm.name.trim().to_string()
        };
        let version = if cm.version.trim().is_empty() { "1.0".into() } else { cm.version.trim().to_string() };
        self.reload();
        Ok((name, version, source, dest_dir.to_string_lossy().to_string(), String::new()))
    }

    pub fn remove_installed_extension(&mut self, install_path: &str) {
        if install_path.is_empty() { return; }
        let p = PathBuf::from(install_path);
        if p.is_dir() {
            let _ = fs::remove_dir_all(&p);
        } else if p.is_file() {
            let _ = fs::remove_file(&p);
        }
        self.reload();
    }

    pub fn toggle_mod(&mut self, id: &str) {
        if let Some(m) = self.mods.iter_mut().find(|m| m.manifest.id == id) {
            m.manifest.enabled = !m.manifest.enabled;
            if let Ok(serialized) = serde_json::to_string_pretty(&m.manifest) {
                let _ = fs::write(m.dir.join("mod.json"), serialized);
            }
        }
    }

    pub fn mod_infos(&self) -> Vec<ModInfo> {
        let builtins = builtin_mod_presets();
        self.mods
            .iter()
            .map(|m| ModInfo {
                id: m.manifest.id.clone(),
                name: m.manifest.name.clone(),
                description: m.manifest.description.clone(),
                author: m.manifest.author.clone(),
                version: m.manifest.version.clone(),
                enabled: m.manifest.enabled,
                chrome_css: m.chrome_css.clone(),
                is_builtin: builtins.iter().any(|(bid, _, _, _, _, _)| *bid == m.manifest.id),
            })
            .collect()
    }

    pub fn add_custom_mod(&mut self, name: String, description: String, chrome_css: String) {
        let slug: String = name
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let id = format!("custom-{}-{}", if slug.is_empty() { "mod".into() } else { slug }, self.mods.len() + 1);
        let dir = self.config_root.join("mods").join(&id);
        let _ = fs::create_dir_all(&dir);
        let manifest = ModManifest {
            id: id.clone(),
            name,
            description,
            author: "You".into(),
            version: "1.0.0".into(),
            enabled: true,
        };
        if let Ok(json) = serde_json::to_string_pretty(&manifest) {
            let _ = fs::write(dir.join("mod.json"), json);
        }
        let _ = fs::write(dir.join("chrome.css"), chrome_css);
        self.reload();
    }

    pub fn update_mod_css(&mut self, id: &str, chrome_css: String) {
        if let Some(m) = self.mods.iter_mut().find(|m| m.manifest.id == id) {
            m.chrome_css = chrome_css.clone();
            let _ = fs::write(m.dir.join("chrome.css"), chrome_css);
        }
    }

    pub fn reset_mod(&mut self, id: &str) {
        let builtins = builtin_mod_presets();
        if let Some((_, _, _, _, _, default_css)) = builtins.iter().find(|(bid, _, _, _, _, _)| *bid == id) {
            if let Some(m) = self.mods.iter_mut().find(|m| m.manifest.id == id) {
                m.chrome_css = (*default_css).to_string();
                m.manifest.enabled = true;
                let _ = fs::write(m.dir.join("chrome.css"), default_css);
                if let Ok(json) = serde_json::to_string_pretty(&m.manifest) {
                    let _ = fs::write(m.dir.join("mod.json"), json);
                }
            }
        } else if let Some(m) = self.mods.iter_mut().find(|m| m.manifest.id == id) {
            m.chrome_css.clear();
            let _ = fs::write(m.dir.join("chrome.css"), "");
        }
    }

    pub fn combined_chrome_css(&self) -> String {
        self.mods
            .iter()
            .filter(|m| m.manifest.enabled && !m.chrome_css.is_empty())
            .map(|m| format!("/* Mod: {} */
{}", m.manifest.name, m.chrome_css))
            .collect::<Vec<_>>()
            .join("

")
    }

    pub fn build_page_init_script(&self) -> String {
        let mut out = String::from(
            r#"(function() {
  if (!window.chrome) window.chrome = {};
  if (!window.browser) window.browser = window.chrome;
  if (!window.chrome.storage) {
    window.chrome.storage = {
      local: {
        get: (keys, cb) => {
          const res = {};
          const list = Array.isArray(keys) ? keys : (typeof keys === 'string' ? [keys] : Object.keys(keys || {}));
          for (const k of list) {
            try { res[k] = JSON.parse(localStorage.getItem('__zen_ext_' + k)); } catch (_) {}
          }
          if (cb) cb(res);
          return Promise.resolve(res);
        },
        set: (items, cb) => {
          for (const [k, v] of Object.entries(items || {})) {
            localStorage.setItem('__zen_ext_' + k, JSON.stringify(v));
          }
          if (cb) cb();
          return Promise.resolve();
        }
      }
    };
  }
  function injectCss(cssText) {
    const s = document.createElement('style');
    s.textContent = cssText;
    (document.head || document.documentElement).appendChild(s);
  }
  function urlMatches(pattern) {
    if (pattern === '*' || pattern === '<all_urls>') return true;
    const escaped = pattern.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*');
    return new RegExp('^' + escaped + '$').test(location.href);
  }
"#,
        );

        for m in self.mods.iter().filter(|m| m.manifest.enabled && !m.content_css.is_empty()) {
            let escaped = serde_json::to_string(&m.content_css).unwrap_or_else(|_| String::from("\"\""));
            out.push_str(&format!("  window.addEventListener('DOMContentLoaded', () => injectCss({escaped}));
"));
        }

        for (pattern, js) in &self.userscripts {
            let pat_json = serde_json::to_string(pattern).unwrap_or_else(|_| String::from("\"*\""));
            out.push_str(&format!("  if (urlMatches({pat_json})) {{
    try {{ {js} }} catch (e) {{ console.error('[Userscript]', e); }}
  }}
"));
        }

        #[cfg(not(target_os = "windows"))]
        for (matches, css, js) in &self.content_extensions {
            let pat_list = serde_json::to_string(matches).unwrap_or_else(|_| "[]".into());
            let css_json = serde_json::to_string(css).unwrap_or_else(|_| String::from("\"\""));
            out.push_str(&format!(
                "  if ({pat_list}.some(urlMatches)) {{
    window.addEventListener('DOMContentLoaded', () => injectCss({css_json}));
    try {{ {js} }} catch (e) {{ console.error('[Extension]', e); }}
  }}
"
            ));
        }

        out.push_str("})();
");
        out
    }
}

fn extract_userscript_match(code: &str) -> Option<String> {
    for line in code.lines().take(30) {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("// @match") {
            return Some(rest.trim().to_string());
        }
    }
    None
}

/// Seeds all 14 mods from the user's zen-mods-export.json on first launch.
fn builtin_mod_presets() -> Vec<(&'static str, &'static str, &'static str, &'static str, &'static str, &'static str)> {
    vec![
        (
            "f7c71d9a-bce2-420f-ae44-a64bd92975ab",
            "Better Unloaded Tabs",
            "Makes unloaded tabs easier to notice by making them greyscale and transparent.",
            "Felkazz",
            "1.0.1",
            ".tab-item.unloaded { opacity: 0.45 !important; filter: grayscale(100%) !important; font-style: italic; }",
        ),
        (
            "72f8f48d-86b9-4487-acea-eb4977b18f21",
            "Better CtrlTab Panel",
            "Re-style and add customization options for the CtrlTab panel.",
            "psu",
            "1.0.1",
            "#ctrltab-panel { border: 1px solid color-mix(in srgb, var(--zen-accent) 45%, transparent); box-shadow: 0 20px 50px rgba(0,0,0,0.6); }",
        ),
        (
            "664c54f9-d97d-410b-a479-23dd8a08a628",
            "Better Tab Indicators",
            "Alternative sleek styling for active, pinned, private, and split tab indicators.",
            "TheRealMG",
            "1.0.0",
            ".tab-item.active::before { content: ''; position: absolute; left: 3px; top: 6px; bottom: 6px; width: 3px; border-radius: 99px; background: var(--zen-accent); box-shadow: 0 0 8px var(--zen-accent); }",
        ),
        (
            "2317fd93-c3ed-4f37-b55a-304c1816819e",
            "Audio Indicator Enhanced",
            "Enhanced audio indicator with animated equalizer bars and click-to-mute.",
            "Kaedriz",
            "1.3.1",
            ".audio-eq { display: inline-flex !important; align-items: flex-end; gap: 2px; height: 12px; } .audio-eq span { width: 2px; background: var(--zen-accent); border-radius: 2px; animation: eqBounce 0.7s infinite ease-in-out alternate; } .audio-eq span:nth-child(2){ animation-delay: 0.2s; } .audio-eq span:nth-child(3){ animation-delay: 0.4s; }",
        ),
        (
            "ae7868dc-1fa1-469e-8b89-a5edf7ab1f24",
            "Load Bar",
            "Sleek animated top loading bar and mute status indicator.",
            "Tanay-Kar",
            "1.0.0",
            "#load-bar.active { opacity: 1 !important; background: linear-gradient(90deg, transparent, var(--zen-accent), #fff); animation: loadSlide 1.1s infinite linear; }",
        ),
        (
            "c8d9e6e6-e702-4e15-8972-3596e57cf398",
            "Statra Back Forward",
            "Hides Back and Forward buttons automatically when unavailable.",
            "KiKaraage",
            "1.0.0",
            ".nav-hist-btn.disabled { display: none !important; }",
        ),
        (
            "ad97bb70-0066-4e42-9b5f-173a5e42c6fc",
            "SuperPins",
            "Enhances Essentials / pinned tabs with larger elevated tiles and subtle glow.",
            "CosmoCreeper",
            "1.7.0",
            ".essentials { gap: 8px !important; } .ess-btn { height: 42px !important; border-radius: 12px !important; background: rgba(255,255,255,0.08) !important; box-shadow: inset 0 1px 0 rgba(255,255,255,0.12); } .ess-btn:hover { border-color: var(--zen-accent) !important; box-shadow: 0 4px 14px color-mix(in srgb, var(--zen-accent) 35%, transparent); }",
        ),
        (
            "8039de3b-72e1-41ea-83b3-5077cf0f98d1",
            "Trackpad Animation",
            "Adds smooth backward and forward gesture chevron animations.",
            "Fury7425",
            "1.2.1",
            "#gesture-pill.show { opacity: 1 !important; transform: translateX(0) scale(1) !important; }",
        ),
        (
            "f4866f39-cfd6-4498-ab92-54213b8279dc",
            "Animations Plus",
            "Smooth spring transitions across tabs, buttons, and drawers.",
            "Anoms12",
            "1.0.0",
            ".tab-item, .icon-btn, .ess-btn, .ws-pill { transition: transform 0.22s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.22s ease, background-color 0.22s ease !important; } .drawer.open { animation: drawerPop 0.2s cubic-bezier(0.22, 1, 0.36, 1); }",
        ),
        (
            "03a8e7ef-cf00-4f41-bf24-a90deeafc9db",
            "Statra Colored Picker",
            "Adds the rainbow HSL color pad to the Workspace theme picker.",
            "Nimit1705",
            "2.0.1",
            "#rainbow-pad { display: block !important; background: linear-gradient(90deg, #ff3b30, #ff9500, #ffcc00, #34c759, #00c7be, #007aff, #af52de, #ff2d55); height: 22px; border-radius: 99px; cursor: crosshair; }",
        ),
        (
            "a5f6a231-e3c8-4ce8-8a8e-3e93efd6adec",
            "Cleaned URL bar",
            "Cleans up the URL bar into a minimal centered pill until focused.",
            "Dinno-DEV",
            "1.0.4",
            "#url-input:not(:focus) { text-align: center; background: rgba(255,255,255,0.04) !important; border-color: transparent !important; }",
        ),
        (
            "e74cb40a-f3b8-445a-9826-1b1b6e41b846",
            "Custom uiFont",
            "Applies your chosen custom interface font across the browser UI.",
            "lindongbin",
            "1.0.1",
            "body, button, input { font-family: var(--zen-font) !important; }",
        ),
        (
            "87196c08-8ca1-4848-b13b-7ea41ee830e7",
            "Tab Preview Enhanced",
            "Enhanced hover tab preview card respecting workspace accent and padding.",
            "Kaedriz",
            "1.1.0",
            "#tab-preview.visible { opacity: 1 !important; transform: translateY(0) !important; border: 1px solid color-mix(in srgb, var(--zen-accent) 50%, transparent); }",
        ),
        (
            "642854b5-88b4-4c40-b256-e035532109df",
            "Transparent Statra",
            "Translucent frosted sidebar & window aesthetics with smooth animations.",
            "sameerasw",
            "1.17.16",
            "html, body { background: color-mix(in srgb, var(--zen-accent) 12%, rgba(15,15,24,0.78)) !important; }",
        ),
    ]
}

fn seed_user_zen_mods(mods_dir: &Path) {
    let presets = builtin_mod_presets();

    for (id, name, desc, author, version, css) in presets.iter() {
        let dir = mods_dir.join(id);
        if !dir.exists() {
            let _ = fs::create_dir_all(&dir);
            let manifest = ModManifest {
                id: (*id).to_string(),
                name: (*name).to_string(),
                description: (*desc).to_string(),
                author: (*author).to_string(),
                version: (*version).to_string(),
                enabled: true,
            };
            if let Ok(json) = serde_json::to_string_pretty(&manifest) {
                let _ = fs::write(dir.join("mod.json"), json);
            }
            let _ = fs::write(dir.join("chrome.css"), css);
        }
    }
}


fn b64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Resolves an installed WebExtension's icon (as data URI) and popup/options HTML relative path.
pub fn resolve_extension_assets(install_dir: &str) -> (String, String) {
    if install_dir.is_empty() {
        return (String::new(), String::new());
    }
    let dir = Path::new(install_dir);
    let raw = match fs::read_to_string(dir.join("manifest.json")) {
        Ok(r) => r,
        Err(_) => return (String::new(), String::new()),
    };
    let val: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return (String::new(), String::new()),
    };

    let mut icon_rel = String::new();
    for pref in ["48", "64", "128", "32", "96", "16"] {
        if let Some(s) = val.get("icons").and_then(|m| m.get(pref)).and_then(|v| v.as_str()) {
            icon_rel = s.to_string();
            break;
        }
    }
    if icon_rel.is_empty() {
        for act_key in ["action", "browser_action"] {
            if let Some(di) = val.get(act_key).and_then(|a| a.get("default_icon")) {
                if let Some(s) = di.as_str() {
                    icon_rel = s.to_string();
                    break;
                }
                if let Some(obj) = di.as_object() {
                    for pref in ["48", "64", "128", "32", "16"] {
                        if let Some(s) = obj.get(pref).and_then(|v| v.as_str()) {
                            icon_rel = s.to_string();
                            break;
                        }
                    }
                }
            }
            if !icon_rel.is_empty() { break; }
        }
    }

    let mut icon_data = String::new();
    if !icon_rel.is_empty() {
        let icon_path = dir.join(icon_rel.trim_start_matches('/'));
        if let Ok(bytes) = fs::read(&icon_path) {
            if bytes.len() <= 256 * 1024 {
                let ext = icon_path.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
                let mime = match ext.as_str() {
                    "svg" => "image/svg+xml",
                    "webp" => "image/webp",
                    "jpg" | "jpeg" => "image/jpeg",
                    _ => "image/png",
                };
                icon_data = format!("data:{mime};base64,{}", b64_encode(&bytes));
            }
        }
    }

    let popup_file = val.get("action").and_then(|a| a.get("default_popup")).and_then(|v| v.as_str())
        .or_else(|| val.get("browser_action").and_then(|a| a.get("default_popup")).and_then(|v| v.as_str()))
        .or_else(|| val.get("options_page").and_then(|v| v.as_str()))
        .or_else(|| val.get("options_ui").and_then(|o| o.get("page")).and_then(|v| v.as_str()))
        .unwrap_or("")
        .trim_start_matches('/')
        .to_string();

    (icon_data, popup_file)
}


fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn mpdecimal_ext_id(hash: &[u8; 32]) -> String {
    let mut out = String::with_capacity(32);
    for &b in &hash[..16] {
        out.push((b'a' + (b >> 4)) as char);
        out.push((b'a' + (b & 0x0f)) as char);
    }
    out
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut vals = Vec::with_capacity(s.len());
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        vals.push(v);
    }
    let mut out = Vec::with_capacity(vals.len() * 3 / 4);
    let mut i = 0;
    while i + 1 < vals.len() {
        let a = vals[i];
        let b = vals[i + 1];
        out.push((a << 2) | (b >> 4));
        if i + 2 < vals.len() {
            let c = vals[i + 2];
            out.push((b << 4) | (c >> 2));
            if i + 3 < vals.len() {
                let d = vals[i + 3];
                out.push((c << 6) | d);
            }
        }
        i += 4;
    }
    Some(out)
}

fn read_pb_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut res = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let b = buf[*pos];
        *pos += 1;
        res |= ((b & 0x7f) as u64) << shift;
        if (b & 0x80) == 0 {
            return Some(res);
        }
        shift += 7;
    }
    None
}

fn extract_pb_field_bytes<'a>(buf: &'a [u8], want_field: u64) -> Option<&'a [u8]> {
    let mut pos = 0;
    while pos < buf.len() {
        let tag = read_pb_varint(buf, &mut pos)?;
        let field = tag >> 3;
        let wire = tag & 7;
        match wire {
            0 => { read_pb_varint(buf, &mut pos)?; }
            1 => { pos = pos.checked_add(8)?; }
            2 => {
                let len = read_pb_varint(buf, &mut pos)? as usize;
                if pos + len > buf.len() { return None; }
                let slice = &buf[pos..pos + len];
                pos += len;
                if field == want_field {
                    return Some(slice);
                }
            }
            5 => { pos = pos.checked_add(4)?; }
            _ => return None,
        }
    }
    None
}

fn extract_crx_public_key(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 16 || &bytes[..4] != b"Cr24" {
        return None;
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version == 2 {
        let pk_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        if 16 + pk_len <= bytes.len() {
            return Some(bytes[16..16 + pk_len].to_vec());
        }
    } else if version == 3 {
        let hdr_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        if 12 + hdr_len <= bytes.len() {
            let hdr = &bytes[12..12 + hdr_len];
            // CrxFileHeader: field 2 = sha256_with_rsa (AsymmetricKeyProof), field 3 = sha256_with_ecdsa
            for fnum in [2u64, 3u64] {
                if let Some(proof) = extract_pb_field_bytes(hdr, fnum) {
                    // AsymmetricKeyProof: field 1 = public_key
                    if let Some(pk) = extract_pb_field_bytes(proof, 1) {
                        if !pk.is_empty() {
                            return Some(pk.to_vec());
                        }
                    }
                }
            }
        }
    }
    None
}

fn norm_ext_path(p: &str) -> String {
    let s = p.trim().replace('/', "\\");
    let s = s.strip_prefix("\\\\?\\").unwrap_or(&s);
    s.trim_end_matches('\\').to_ascii_lowercase()
}

pub fn resolve_native_extension_id(install_dir: &str, profiles_dir: &Path, preferred_profile: &str) -> Option<String> {
    if install_dir.trim().is_empty() {
        return None;
    }
    let target_norm = norm_ext_path(install_dir);

    // 1. Authoritative: inspect WebView2's EBWebView/Default/Preferences (checking active profile first)
    let mut pref_paths: Vec<PathBuf> = Vec::new();
    if !preferred_profile.is_empty() {
        pref_paths.push(profiles_dir.join(preferred_profile).join("EBWebView").join("Default").join("Preferences"));
    }
    if let Ok(entries) = fs::read_dir(profiles_dir) {
        for ent in entries.flatten() {
            let p = ent.path().join("EBWebView").join("Default").join("Preferences");
            if !pref_paths.contains(&p) {
                pref_paths.push(p);
            }
        }
    }
    for pref in pref_paths {
        {
            if let Ok(raw) = fs::read_to_string(&pref) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(settings) = v.pointer("/extensions/settings").and_then(|x| x.as_object()) {
                        for (ext_id, meta) in settings {
                            if ext_id.len() == 32 && ext_id.bytes().all(|b| (b'a'..=b'p').contains(&b)) {
                                if let Some(p) = meta.get("path").and_then(|x| x.as_str()) {
                                    if norm_ext_path(p) == target_norm {
                                        return Some(ext_id.clone());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Deterministic from manifest.json "key" field (official Chrome Web Store ID)
    let mf_path = Path::new(install_dir).join("manifest.json");
    if let Ok(raw) = fs::read_to_string(&mf_path) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(key_b64) = v.get("key").and_then(|x| x.as_str()) {
                if let Some(der) = b64_decode(key_b64) {
                    return Some(mpdecimal_ext_id(&sha256_bytes(&der)));
                }
            }
        }
    }

    // 3. Deterministic fallback: Chromium GenerateIdForPath (UTF-16LE on Windows, UTF-8 on Unix)
    let canon = fs::canonicalize(install_dir)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| install_dir.to_string());
    let cleaned = canon.strip_prefix("\\\\?\\").unwrap_or(&canon).trim_end_matches(&['\\', '/'][..]);
    #[cfg(target_os = "windows")]
    {
        let mut s = cleaned.replace('/', "\\");
        let bytes_s = s.as_bytes();
        if bytes_s.len() >= 2 && bytes_s[1] == b':' {
            let up = (bytes_s[0] as char).to_ascii_uppercase();
            s = format!("{up}{}", &s[1..]);
        }
        let mut utf16_bytes = Vec::with_capacity(s.len() * 2);
        for u in s.encode_utf16() {
            utf16_bytes.extend_from_slice(&u.to_le_bytes());
        }
        return Some(mpdecimal_ext_id(&sha256_bytes(&utf16_bytes)));
    }
    #[cfg(not(target_os = "windows"))]
    {
        Some(mpdecimal_ext_id(&sha256_bytes(cleaned.as_bytes())))
    }
}


const STATRA_BROWSER_POLYFILL_JS: &str = r#"(function(){
  try {
    var g = typeof globalThis !== 'undefined' ? globalThis : (typeof window !== 'undefined' ? window : self);
    if (g && typeof g.chrome !== 'undefined') {
      if (g.chrome.contextMenus && !g.chrome.menus) g.chrome.menus = g.chrome.contextMenus;
      if (g.chrome.action && !g.chrome.browserAction) g.chrome.browserAction = g.chrome.action;
      if (typeof g.browser === 'undefined') g.browser = g.chrome;
    }
  } catch (_) {}
})();
"#;

fn extract_html_script_srcs(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut pos = 0;
    while let Some(idx) = lower[pos..].find("<script") {
        let start = pos + idx;
        let Some(end_rel) = lower[start..].find('>') else { break; };
        let tag = &html[start..start + end_rel + 1];
        let tag_low = tag.to_ascii_lowercase();
        if let Some(src_idx) = tag_low.find("src=") {
            let rest = &tag[src_idx + 4..].trim_start();
            let val = if let Some(r) = rest.strip_prefix('"') {
                r.split('"').next().unwrap_or("")
            } else if let Some(r) = rest.strip_prefix('\'') {
                r.split('\'').next().unwrap_or("")
            } else {
                rest.split_whitespace().next().unwrap_or("").trim_end_matches('>')
            };
            let clean = val.trim().trim_start_matches('/').to_string();
            if !clean.is_empty() && !clean.starts_with("http://") && !clean.starts_with("https://") {
                out.push(clean);
            }
        }
        pos = start + end_rel + 1;
    }
    out
}

fn inject_polyfill_into_html(ext_dir: &Path, rel_html: &str) {
    let clean = rel_html.trim().trim_start_matches('/');
    if clean.is_empty() { return; }
    let p = ext_dir.join(clean);
    let Ok(html) = fs::read_to_string(&p) else { return; };
    if html.contains("__statra_browser_polyfill.js") { return; }
    let tag = "<script src=\"/__statra_browser_polyfill.js\"></script>";
    let updated = if let Some(idx) = html.to_ascii_lowercase().find("<head>") {
        format!("{}{tag}{}", &html[..idx + 6], &html[idx + 6..])
    } else if let Some(idx) = html.to_ascii_lowercase().find("<head ") {
        if let Some(end_rel) = html[idx..].find('>') {
            let cut = idx + end_rel + 1;
            format!("{}{tag}{}", &html[..cut], &html[cut..])
        } else {
            format!("{tag}\n{html}")
        }
    } else {
        format!("{tag}\n{html}")
    };
    let _ = fs::write(&p, updated);
}

pub fn normalize_firefox_extension_for_chromium(ext_dir: &Path, force_firefox: bool) {
    let manifest_path = ext_dir.join("manifest.json");
    let Ok(raw) = fs::read_to_string(&manifest_path) else { return; };
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&raw) else { return; };
    let Some(obj) = val.as_object_mut() else { return; };

    let mv = obj.get("manifest_version").and_then(|v| v.as_u64()).unwrap_or(2);
    let has_ff_keys = obj.contains_key("browser_specific_settings")
        || obj.contains_key("applications")
        || obj.contains_key("sidebar_action");
    let has_mv3_bg_scripts = mv >= 3
        && obj.get("background").and_then(|b| b.as_object()).map(|b| {
            !b.contains_key("service_worker") && (b.contains_key("scripts") || b.contains_key("page"))
        }).unwrap_or(false);

    if !force_firefox && !has_ff_keys && !has_mv3_bg_scripts {
        return;
    }

    let mut changed = false;

    // 1. Write browser -> chrome polyfill script
    let poly_path = ext_dir.join("__statra_browser_polyfill.js");
    if !poly_path.exists() {
        let _ = fs::write(&poly_path, STATRA_BROWSER_POLYFILL_JS);
    }

    // 2. Convert Firefox MV3 background.scripts or background.page -> Chromium MV3 background.service_worker
    if mv >= 3 {
        let mut bg_scripts: Vec<String> = Vec::new();
        let mut is_module = false;
        let mut needs_bg_rewrite = false;
        if let Some(bg) = obj.get("background").and_then(|v| v.as_object()) {
            if !bg.contains_key("service_worker") {
                is_module = bg.get("type").and_then(|v| v.as_str()) == Some("module");
                if let Some(arr) = bg.get("scripts").and_then(|v| v.as_array()) {
                    for s in arr {
                        if let Some(ss) = s.as_str() {
                            bg_scripts.push(ss.trim_start_matches('/').to_string());
                        }
                    }
                    needs_bg_rewrite = !bg_scripts.is_empty();
                } else if let Some(page) = bg.get("page").and_then(|v| v.as_str()) {
                    if let Ok(bg_html) = fs::read_to_string(ext_dir.join(page.trim_start_matches('/'))) {
                        bg_scripts = extract_html_script_srcs(&bg_html);
                        needs_bg_rewrite = !bg_scripts.is_empty();
                    }
                }
            }
        }
        if needs_bg_rewrite {
            let mut loader = String::from(STATRA_BROWSER_POLYFILL_JS);
            loader.push('\n');
            if is_module {
                for s in &bg_scripts {
                    let esc = s.replace('\\', "/").replace('"', "\\\"");
                    loader.push_str(&format!("import \"./{esc}\";\n"));
                }
            } else {
                for s in &bg_scripts {
                    let esc = s.replace('\\', "/").replace('"', "\\\"");
                    loader.push_str(&format!("importScripts(\"/{esc}\");\n"));
                }
            }
            let _ = fs::write(ext_dir.join("__statra_sw_loader.js"), loader);
            let mut new_bg = serde_json::Map::new();
            new_bg.insert("service_worker".to_string(), serde_json::Value::String("__statra_sw_loader.js".to_string()));
            if is_module {
                new_bg.insert("type".to_string(), serde_json::Value::String("module".to_string()));
            }
            obj.insert("background".to_string(), serde_json::Value::Object(new_bg));
            changed = true;
        }
    } else if let Some(bg) = obj.get_mut("background").and_then(|v| v.as_object_mut()) {
        if let Some(arr) = bg.get_mut("scripts").and_then(|v| v.as_array_mut()) {
            let has_poly = arr.iter().any(|x| x.as_str() == Some("__statra_browser_polyfill.js"));
            if !has_poly {
                arr.insert(0, serde_json::Value::String("__statra_browser_polyfill.js".to_string()));
                changed = true;
            }
        }
    }

    // 3. Map Firefox MV3 browser_action / sidebar_action -> action
    if mv >= 3 {
        if !obj.contains_key("action") {
            if let Some(ba) = obj.remove("browser_action") {
                obj.insert("action".to_string(), ba);
                changed = true;
            } else if let Some(sa) = obj.get("sidebar_action").and_then(|v| v.as_object()) {
                if let Some(panel) = sa.get("default_panel").and_then(|v| v.as_str()) {
                    let mut act = serde_json::Map::new();
                    act.insert("default_popup".to_string(), serde_json::Value::String(panel.to_string()));
                    obj.insert("action".to_string(), serde_json::Value::Object(act));
                    changed = true;
                }
            }
        }
        if obj.remove("sidebar_action").is_some() {
            changed = true;
        }
    }

    // 4. Strip Firefox-only permissions and move MV3 host match patterns into host_permissions
    const FF_ONLY_PERMS: &[&str] = &[
        "contextualIdentities", "theme", "pkcs11", "dns", "find",
        "geckoProfiler", "mozillaAddons", "normandyAddonStudy",
        "telemetry", "trialML", "urlbar", "captivePortal", "browserSettings",
    ];
    let mut moved_hosts: Vec<String> = Vec::new();
    for perm_key in ["permissions", "optional_permissions"] {
        if let Some(arr) = obj.get_mut(perm_key).and_then(|v| v.as_array_mut()) {
            let orig_len = arr.len();
            let mut cleaned: Vec<serde_json::Value> = Vec::with_capacity(arr.len());
            let mut add_context_menus = false;
            for item in arr.drain(..) {
                if let Some(s) = item.as_str() {
                    if s == "menus" {
                        add_context_menus = true;
                        changed = true;
                        continue;
                    }
                    if FF_ONLY_PERMS.contains(&s) {
                        changed = true;
                        continue;
                    }
                    if mv >= 3 && perm_key == "permissions" && (s == "<all_urls>" || s.contains("://")) {
                        moved_hosts.push(s.to_string());
                        changed = true;
                        continue;
                    }
                }
                cleaned.push(item);
            }
            if add_context_menus && !cleaned.iter().any(|x| x.as_str() == Some("contextMenus")) {
                cleaned.push(serde_json::Value::String("contextMenus".to_string()));
            }
            if cleaned.len() != orig_len {
                changed = true;
            }
            *arr = cleaned;
        }
    }
    if !moved_hosts.is_empty() {
        let hp = obj
            .entry("host_permissions".to_string())
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        if let Some(arr) = hp.as_array_mut() {
            for h in moved_hosts {
                if !arr.iter().any(|x| x.as_str() == Some(h.as_str())) {
                    arr.push(serde_json::Value::String(h));
                }
            }
        }
        changed = true;
    }

    // 5. Convert MV2-style string array web_accessible_resources to MV3 object array if needed
    if mv >= 3 {
        let needs_war_fix = obj
            .get("web_accessible_resources")
            .and_then(|v| v.as_array())
            .map(|a| !a.is_empty() && a.iter().all(|x| x.is_string()))
            .unwrap_or(false);
        if needs_war_fix {
            if let Some(arr) = obj.get("web_accessible_resources").and_then(|v| v.as_array()).cloned() {
                let entry = serde_json::json!({
                    "resources": arr,
                    "matches": ["<all_urls>"]
                });
                obj.insert("web_accessible_resources".to_string(), serde_json::Value::Array(vec![entry]));
                changed = true;
            }
        }
    }

    // 6. Prepend browser->chrome polyfill to every content_scripts[i].js
    if let Some(cs_arr) = obj.get_mut("content_scripts").and_then(|v| v.as_array_mut()) {
        for cs in cs_arr.iter_mut() {
            if let Some(js_arr) = cs.get_mut("js").and_then(|v| v.as_array_mut()) {
                if !js_arr.is_empty() && !js_arr.iter().any(|x| x.as_str() == Some("__statra_browser_polyfill.js")) {
                    js_arr.insert(0, serde_json::Value::String("__statra_browser_polyfill.js".to_string()));
                    changed = true;
                }
            }
        }
    }

    // 7. Inject browser->chrome polyfill into popup and options HTML pages
    let mut html_pages: Vec<String> = Vec::new();
    for path_ptr in [
        "/action/default_popup",
        "/browser_action/default_popup",
        "/options_page",
        "/options_ui/page",
    ] {
        if let Some(p) = val.pointer(path_ptr).and_then(|x| x.as_str()) {
            html_pages.push(p.to_string());
        }
    }
    for p in html_pages {
        inject_polyfill_into_html(ext_dir, &p);
    }

    if changed {
        if let Ok(pretty) = serde_json::to_string_pretty(&val) {
            let _ = fs::write(&manifest_path, pretty);
        }
    }
}


pub fn ensure_extension_popup_accessible(ext_dir: &Path) {
    let manifest_path = ext_dir.join("manifest.json");
    let Ok(raw) = fs::read_to_string(&manifest_path) else { return; };
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&raw) else { return; };
    let mv = val.get("manifest_version").and_then(|v| v.as_u64()).unwrap_or(2);
    let mut pages: Vec<String> = Vec::new();
    for ptr in ["/action/default_popup", "/browser_action/default_popup", "/options_page", "/options_ui/page"] {
        if let Some(p) = val.pointer(ptr).and_then(|x| x.as_str()) {
            let clean = p.trim().trim_start_matches('/').to_string();
            if !clean.is_empty() && !pages.contains(&clean) {
                pages.push(clean);
            }
        }
    }
    if pages.is_empty() {
        return;
    }
    let Some(obj) = val.as_object_mut() else { return; };
    let mut changed = false;
    if mv >= 3 {
        let war = obj
            .entry("web_accessible_resources".to_string())
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        if let Some(arr) = war.as_array_mut() {
            let already_has_all = arr.iter().any(|item| {
                item.get("resources")
                    .and_then(|r| r.as_array())
                    .map(|rs| pages.iter().all(|p| rs.iter().any(|x| x.as_str() == Some(p.as_str()) || x.as_str() == Some("*.html"))))
                    .unwrap_or(false)
            });
            if !already_has_all {
                let mut res_list: Vec<serde_json::Value> = pages.iter().map(|p| serde_json::Value::String(p.clone())).collect();
                res_list.push(serde_json::Value::String("*.html".to_string()));
                arr.push(serde_json::json!({
                    "resources": res_list,
                    "matches": ["<all_urls>"]
                }));
                changed = true;
            }
        }
    } else {
        let war = obj
            .entry("web_accessible_resources".to_string())
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        if let Some(arr) = war.as_array_mut() {
            for p in &pages {
                if !arr.iter().any(|x| x.as_str() == Some(p.as_str())) {
                    arr.push(serde_json::Value::String(p.clone()));
                    changed = true;
                }
            }
        }
    }
    if changed {
        if let Ok(pretty) = serde_json::to_string_pretty(&val) {
            let _ = fs::write(&manifest_path, pretty);
        }
    }
}
