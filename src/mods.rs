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
