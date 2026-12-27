use crate::mods::ModManager;
use crate::state::{BrowserState, Essential};
use crate::storage::{Bookmark, HistoryEntry, Storage};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedBrowser {
    pub id: String,
    pub name: String,
    pub engine: String, // "chromium" | "firefox" | "safari"
    pub profile_path: String,
    pub profile_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportOptions {
    #[serde(default = "default_true")]
    pub bookmarks: bool,
    #[serde(default = "default_true")]
    pub history: bool,
    #[serde(default = "default_true")]
    pub pinned: bool,
    #[serde(default = "default_true")]
    pub extensions: bool,
    #[serde(default = "default_true")]
    pub passwords: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportSummary {
    pub ok: bool,
    pub browser: String,
    pub bookmarks: usize,
    pub history: usize,
    pub pinned: usize,
    pub extensions: usize,
    pub passwords: usize,
    pub message: String,
}

pub fn detect_installed_browsers() -> Vec<DetectedBrowser> {
    let mut out = Vec::new();
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return out,
    };

    let mut chromium_roots: Vec<(&str, &str, PathBuf)> = Vec::new();
    let mut firefox_roots: Vec<(&str, &str, PathBuf)> = Vec::new();

    #[cfg(target_os = "linux")]
    {
        let cfg = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
        chromium_roots.push(("chrome", "Google Chrome", cfg.join("google-chrome")));
        chromium_roots.push(("chromium", "Chromium", cfg.join("chromium")));
        chromium_roots.push(("brave", "Brave", cfg.join("BraveSoftware/Brave-Browser")));
        chromium_roots.push(("edge", "Microsoft Edge", cfg.join("microsoft-edge")));
        chromium_roots.push(("vivaldi", "Vivaldi", cfg.join("vivaldi")));
        chromium_roots.push(("opera", "Opera", cfg.join("opera")));
        firefox_roots.push(("firefox", "Mozilla Firefox", home.join(".mozilla/firefox")));
        firefox_roots.push(("zen", "Zen Browser", home.join(".zen")));
        firefox_roots.push(("librewolf", "LibreWolf", home.join(".librewolf")));
        firefox_roots.push(("floorp", "Floorp", home.join(".floorp")));
    }

    #[cfg(target_os = "windows")]
    {
        let local = dirs::data_local_dir().unwrap_or_else(|| home.join("AppData/Local"));
        let roaming = dirs::data_dir().unwrap_or_else(|| home.join("AppData/Roaming"));
        chromium_roots.push(("chrome", "Google Chrome", local.join("Google/Chrome/User Data")));
        chromium_roots.push(("brave", "Brave", local.join("BraveSoftware/Brave-Browser/User Data")));
        chromium_roots.push(("edge", "Microsoft Edge", local.join("Microsoft/Edge/User Data")));
        chromium_roots.push(("vivaldi", "Vivaldi", local.join("Vivaldi/User Data")));
        chromium_roots.push(("opera", "Opera", roaming.join("Opera Software/Opera Stable")));
        chromium_roots.push(("arc", "Arc", local.join("Packages/TheBrowserCompany.Arc_ttt1ap7aakyb4/LocalCache/Local/Arc/User Data")));
        firefox_roots.push(("firefox", "Mozilla Firefox", roaming.join("Mozilla/Firefox/Profiles")));
        firefox_roots.push(("zen", "Zen Browser", roaming.join("zen/Profiles")));
        firefox_roots.push(("librewolf", "LibreWolf", roaming.join("librewolf/Profiles")));
    }

    #[cfg(target_os = "macos")]
    {
        let app_sup = home.join("Library/Application Support");
        chromium_roots.push(("chrome", "Google Chrome", app_sup.join("Google/Chrome")));
        chromium_roots.push(("brave", "Brave", app_sup.join("BraveSoftware/Brave-Browser")));
        chromium_roots.push(("edge", "Microsoft Edge", app_sup.join("Microsoft Edge")));
        chromium_roots.push(("vivaldi", "Vivaldi", app_sup.join("Vivaldi")));
        chromium_roots.push(("opera", "Opera", app_sup.join("com.operasoftware.Opera")));
        chromium_roots.push(("arc", "Arc", app_sup.join("Arc/User Data")));
        firefox_roots.push(("firefox", "Mozilla Firefox", app_sup.join("Firefox/Profiles")));
        firefox_roots.push(("zen", "Zen Browser", app_sup.join("zen/Profiles")));
        firefox_roots.push(("librewolf", "LibreWolf", app_sup.join("LibreWolf/Profiles")));

        let safari_dir = home.join("Library/Safari");
        if safari_dir.join("Bookmarks.plist").exists() || safari_dir.join("History.db").exists() {
            out.push(DetectedBrowser {
                id: "safari".into(),
                name: "Apple Safari".into(),
                engine: "safari".into(),
                profile_path: safari_dir.to_string_lossy().to_string(),
                profile_label: "Default".into(),
            });
        }
    }

    for (id, name, root) in chromium_roots {
        if !root.exists() {
            continue;
        }
        // Check Default + Profile 1..5 or root itself (Opera)
        let mut candidates: Vec<(String, PathBuf)> = Vec::new();
        if root.join("Bookmarks").exists() || root.join("History").exists() {
            candidates.push(("Default".into(), root.clone()));
        }
        let def = root.join("Default");
        if def.join("Bookmarks").exists() || def.join("History").exists() {
            candidates.push(("Default".into(), def));
        }
        if let Ok(rd) = fs::read_dir(&root) {
            for ent in rd.flatten() {
                let p = ent.path();
                let fname = ent.file_name().to_string_lossy().to_string();
                if fname.starts_with("Profile ") && (p.join("Bookmarks").exists() || p.join("History").exists()) {
                    candidates.push((fname, p));
                }
            }
        }
        for (idx, (label, path)) in candidates.into_iter().take(4).enumerate() {
            out.push(DetectedBrowser {
                id: format!("{id}_{idx}"),
                name: name.into(),
                engine: "chromium".into(),
                profile_path: path.to_string_lossy().to_string(),
                profile_label: label,
            });
        }
    }

    for (id, name, root) in firefox_roots {
        if !root.exists() {
            continue;
        }
        if let Ok(rd) = fs::read_dir(&root) {
            let mut idx = 0usize;
            for ent in rd.flatten() {
                let p = ent.path();
                if p.is_dir() && (p.join("places.sqlite").exists() || p.join("extensions").exists()) {
                    let label = ent.file_name().to_string_lossy().to_string();
                    out.push(DetectedBrowser {
                        id: format!("{id}_{idx}"),
                        name: name.into(),
                        engine: "firefox".into(),
                        profile_path: p.to_string_lossy().to_string(),
                        profile_label: label,
                    });
                    idx += 1;
                    if idx >= 4 {
                        break;
                    }
                }
            }
        }
    }

    out
}

pub fn import_from_source(
    engine: &str,
    browser_name: &str,
    source_path: &str,
    opts: &ImportOptions,
    storage: &mut Storage,
    state: &mut BrowserState,
    mod_mgr: &mut ModManager,
) -> ImportSummary {
    let path = Path::new(source_path.trim());
    if !path.exists() {
        return ImportSummary {
            ok: false,
            browser: browser_name.into(),
            message: format!("Path not found: {}", source_path),
            ..Default::default()
        };
    }

    let mut sum = ImportSummary {
        ok: true,
        browser: browser_name.into(),
        ..Default::default()
    };

    let mut existing_bm: HashSet<String> = storage.data.bookmarks.iter().map(|b| b.url.clone()).collect();
    let mut existing_hist: HashSet<String> = storage.data.history.iter().map(|h| h.url.clone()).collect();
    let mut existing_ess: HashSet<String> = state.essentials.iter().map(|e| e.url.clone()).collect();
    let now = chrono::Utc::now().to_rfc3339();

    // Direct HTML bookmarks file import (works for exports from ANY browser)
    if path.is_file() {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "csv" {
            if opts.passwords {
                sum.passwords += import_passwords_csv_file(path, storage);
            }
            storage.save();
            sum.message = format_summary(&sum);
            return sum;
        }
        if ext == "html" || ext == "htm" {
            if let Ok(html) = fs::read_to_string(path) {
                let items = parse_netscape_bookmarks_html(&html);
                for (title, url, folder) in items {
                    if opts.bookmarks && existing_bm.insert(url.clone()) {
                        storage.data.bookmarks.push(Bookmark {
                            title: title.clone(),
                            url: url.clone(),
                            added_at: now.clone(),
                            folder: folder.clone(),
                        });
                        sum.bookmarks += 1;
                    }
                    if opts.pinned && sum.pinned < 8 && state.essentials.len() < 12 && existing_ess.insert(url.clone()) {
                        add_essential(state, &title, &url);
                        sum.pinned += 1;
                    }
                }
            }
            storage.save();
            sum.message = format_summary(&sum);
            return sum;
        }
    }

    let detected_engine = if !engine.is_empty() && engine != "auto" {
        engine.to_string()
    } else if path.join("Bookmarks.plist").exists() || path.join("History.db").exists() {
        "safari".into()
    } else if path.join("places.sqlite").exists() {
        "firefox".into()
    } else {
        "chromium".into()
    };

    match detected_engine.as_str() {
        "chromium" => {
            if opts.bookmarks || opts.pinned {
                if let Ok(raw) = fs::read_to_string(path.join("Bookmarks")) {
                    if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                        let mut found = Vec::new();
                        if let Some(roots) = v.get("roots").and_then(|r| r.as_object()) {
                            for (root_key, node) in roots {
                                let base_folder = if root_key == "bookmark_bar" { "" } else { root_key.as_str() };
                                collect_chromium_bookmarks(node, base_folder, &mut found);
                            }
                        }
                        for (title, url, folder, is_bar) in found {
                            if opts.bookmarks && existing_bm.insert(url.clone()) {
                                storage.data.bookmarks.push(Bookmark {
                                    title: title.clone(),
                                    url: url.clone(),
                                    added_at: now.clone(),
                                    folder,
                                });
                                sum.bookmarks += 1;
                            }
                            if opts.pinned && is_bar && sum.pinned < 8 && state.essentials.len() < 12 && existing_ess.insert(url.clone()) {
                                add_essential(state, &title, &url);
                                sum.pinned += 1;
                            }
                        }
                    }
                }
            }
            if opts.history {
                let hist_db = path.join("History");
                if hist_db.exists() {
                    let rows = read_sqlite_urls(
                        &hist_db,
                        "SELECT url, title FROM urls WHERE url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT 250;",
                    );
                    for (url, title) in rows {
                        if existing_hist.insert(url.clone()) {
                            storage.data.history.push(HistoryEntry {
                                title: if title.is_empty() { host_label(&url) } else { title },
                                url,
                                visited_at: now.clone(),
                            });
                            sum.history += 1;
                        }
                    }
                }
            }
            if opts.extensions {
                let ext_dir = path.join("Extensions");
                if let Ok(rd) = fs::read_dir(&ext_dir) {
                    for ent in rd.flatten() {
                        let id_dir = ent.path();
                        if !id_dir.is_dir() { continue; }
                        let mut latest_ver: Option<PathBuf> = None;
                        if let Ok(vrd) = fs::read_dir(&id_dir) {
                            for vent in vrd.flatten() {
                                let vp = vent.path();
                                if vp.is_dir() && vp.join("manifest.json").exists() {
                                    latest_ver = Some(vp);
                                }
                            }
                        }
                        if let Some(vp) = latest_ver {
                            if mod_mgr.install_extension_from_path(&vp.to_string_lossy()).is_ok() {
                                sum.extensions += 1;
                            }
                        }
                    }
                }
            }
        }
        "firefox" => {
            let places = path.join("places.sqlite");
            if opts.bookmarks || opts.pinned {
                let rows = read_sqlite_3col(
                    &places,
                    "SELECT b.title, p.url, IFNULL(par.title,'') FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id LEFT JOIN moz_bookmarks par ON b.parent = par.id WHERE b.type = 1 AND p.url LIKE 'http%' LIMIT 400;",
                );
                for (title, url, folder) in rows {
                    let is_bar = folder.eq_ignore_ascii_case("Bookmarks Toolbar") || folder.eq_ignore_ascii_case("toolbar");
                    let clean_folder = if is_bar || folder.eq_ignore_ascii_case("Bookmarks Menu") || folder.eq_ignore_ascii_case("Other Bookmarks") {
                        String::new()
                    } else {
                        folder
                    };
                    let clean_title = if title.is_empty() { host_label(&url) } else { title };
                    if opts.bookmarks && existing_bm.insert(url.clone()) {
                        storage.data.bookmarks.push(Bookmark {
                            title: clean_title.clone(),
                            url: url.clone(),
                            added_at: now.clone(),
                            folder: clean_folder,
                        });
                        sum.bookmarks += 1;
                    }
                    if opts.pinned && is_bar && sum.pinned < 8 && state.essentials.len() < 12 && existing_ess.insert(url.clone()) {
                        add_essential(state, &clean_title, &url);
                        sum.pinned += 1;
                    }
                }
            }
            if opts.history && places.exists() {
                let rows = read_sqlite_urls(
                    &places,
                    "SELECT url, IFNULL(title,'') FROM moz_places WHERE url LIKE 'http%' AND visit_count > 0 ORDER BY last_visit_date DESC LIMIT 250;",
                );
                for (url, title) in rows {
                    if existing_hist.insert(url.clone()) {
                        storage.data.history.push(HistoryEntry {
                            title: if title.is_empty() { host_label(&url) } else { title },
                            url,
                            visited_at: now.clone(),
                        });
                        sum.history += 1;
                    }
                }
            }
            if opts.extensions {
                let ext_dir = path.join("extensions");
                if let Ok(rd) = fs::read_dir(&ext_dir) {
                    for ent in rd.flatten() {
                        let ep = ent.path();
                        let is_xpi = ep.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("xpi")).unwrap_or(false);
                        if is_xpi || (ep.is_dir() && ep.join("manifest.json").exists()) {
                            if mod_mgr.install_extension_from_path(&ep.to_string_lossy()).is_ok() {
                                sum.extensions += 1;
                            }
                        }
                    }
                }
            }
        }
        "safari" => {
            if opts.bookmarks || opts.pinned {
                let plist_path = path.join("Bookmarks.plist");
                if plist_path.exists() {
                    if let Some(json_str) = read_plist_as_json(&plist_path) {
                        if let Ok(v) = serde_json::from_str::<Value>(&json_str) {
                            let mut found = Vec::new();
                            collect_safari_bookmarks(&v, "", &mut found);
                            for (title, url, folder, is_fav) in found {
                                if opts.bookmarks && existing_bm.insert(url.clone()) {
                                    storage.data.bookmarks.push(Bookmark {
                                        title: title.clone(),
                                        url: url.clone(),
                                        added_at: now.clone(),
                                        folder,
                                    });
                                    sum.bookmarks += 1;
                                }
                                if opts.pinned && is_fav && sum.pinned < 8 && state.essentials.len() < 12 && existing_ess.insert(url.clone()) {
                                    add_essential(state, &title, &url);
                                    sum.pinned += 1;
                                }
                            }
                        }
                    }
                }
            }
            if opts.history {
                let hist_db = path.join("History.db");
                if hist_db.exists() {
                    let rows = read_sqlite_urls(
                        &hist_db,
                        "SELECT hi.url, IFNULL(hv.title,'') FROM history_items hi LEFT JOIN history_visits hv ON hv.history_item = hi.id WHERE hi.url LIKE 'http%' ORDER BY hv.visit_time DESC LIMIT 250;",
                    );
                    for (url, title) in rows {
                        if existing_hist.insert(url.clone()) {
                            storage.data.history.push(HistoryEntry {
                                title: if title.is_empty() { host_label(&url) } else { title },
                                url,
                                visited_at: now.clone(),
                            });
                            sum.history += 1;
                        }
                    }
                }
            }
        }
        _ => {}
    }

    if storage.data.history.len() > 800 {
        let trim = storage.data.history.len() - 800;
        storage.data.history.drain(0..trim);
    }
    state.snapshot_to_storage(storage);
    if opts.passwords && path.is_dir() {
        for cand in ["passwords.csv", "Chrome Passwords.csv", "Edge Passwords.csv", "Brave Passwords.csv", "logins.csv"] {
            let cp = path.join(cand);
            if cp.is_file() {
                sum.passwords += import_passwords_csv_file(&cp, storage);
            }
        }
        // Also auto-scan Downloads for exported browser/vault password CSV files
        if let Some(dl_dir) = dirs::download_dir().or_else(|| dirs::home_dir().map(|h| h.join("Downloads"))) {
            if let Ok(rd) = fs::read_dir(&dl_dir) {
                for ent in rd.flatten() {
                    let fp = ent.path();
                    if !fp.is_file() { continue; }
                    let fname = ent.file_name().to_string_lossy().to_ascii_lowercase();
                    if fname.ends_with(".csv") && (fname.contains("password") || fname.contains("logins") || fname.contains("proton") || fname.contains("bitwarden")) {
                        sum.passwords += import_passwords_csv_file(&fp, storage);
                    }
                }
            }
        }
    }
    storage.save();
    sum.message = format_summary(&sum);
    sum
}

fn format_summary(s: &ImportSummary) -> String {
    format!(
        "Imported from {}: {} bookmarks, {} history, {} pinned, {} extensions, {} passwords",
        s.browser, s.bookmarks, s.history, s.pinned, s.extensions, s.passwords
    )
}

fn parse_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quotes = true;
        } else if c == ',' {
            fields.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

pub fn import_passwords_csv_text(raw: &str, source_label: &str, storage: &mut Storage) -> ImportSummary {
    let added = import_passwords_csv_str(raw, storage);
    storage.save();
    let mut sum = ImportSummary {
        ok: true,
        browser: source_label.to_string(),
        passwords: added,
        ..Default::default()
    };
    sum.message = if added > 0 {
        format!("Imported {} passwords from {}", added, source_label)
    } else {
        format!("No new passwords found in {} (check CSV columns: url, username, password)", source_label)
    };
    sum
}

fn import_passwords_csv_file(csv_path: &Path, storage: &mut Storage) -> usize {
    let Ok(raw) = fs::read_to_string(csv_path) else { return 0; };
    import_passwords_csv_str(&raw, storage)
}

fn import_passwords_csv_str(raw: &str, storage: &mut Storage) -> usize {
    let mut lines = raw.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else { return 0; };
    let headers: Vec<String> = parse_csv_row(header_line.trim_start_matches('\u{feff}'))
        .into_iter()
        .map(|h| h.to_ascii_lowercase())
        .collect();

    let idx_of = |names: &[&str]| -> Option<usize> {
        headers.iter().position(|h| names.iter().any(|n| h == n))
    };
    let i_name = idx_of(&["name", "title", "site"]);
    let i_url = idx_of(&["url", "origin", "login_uri", "website", "hostname"]);
    let i_user = idx_of(&["username", "login_username", "user", "email", "login"]);
    let i_pass = idx_of(&["password", "login_password", "pass"]);

    let (Some(iu), Some(ip)) = (i_user, i_pass) else { return 0; };
    let mut existing: HashSet<(String, String)> = storage
        .data
        .passwords
        .iter()
        .map(|p| (p.url.clone(), p.username.clone()))
        .collect();
    let mut added = 0usize;
    let ts = chrono::Utc::now().timestamp_millis();

    for (row_i, line) in lines.enumerate() {
        let cols = parse_csv_row(line);
        let username = cols.get(iu).cloned().unwrap_or_default();
        let password = cols.get(ip).cloned().unwrap_or_default();
        let url = i_url.and_then(|i| cols.get(i)).cloned().unwrap_or_default();
        let name = i_name
            .and_then(|i| cols.get(i))
            .cloned()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| host_label(&url));
        if username.is_empty() && password.is_empty() {
            continue;
        }
        if existing.insert((url.clone(), username.clone())) {
            storage.data.passwords.push(crate::storage::SavedPassword {
                id: format!("pw_{ts}_{row_i}"),
                name,
                url,
                username,
                password,
            });
            added += 1;
        }
    }
    added
}

fn add_essential(state: &mut BrowserState, title: &str, url: &str) {
    let id = format!("ess_{}", state.essentials.len() + 1);
    let icon = title.chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_else(|| "★".into());
    state.essentials.push(Essential {
        id,
        title: title.chars().take(24).collect(),
        url: url.to_string(),
        icon,
    });
}

fn host_label(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or(url)
        .to_string()
}

fn collect_chromium_bookmarks(node: &Value, folder: &str, out: &mut Vec<(String, String, String, bool)>) {
    let kind = node.get("type").and_then(|t| t.as_str()).unwrap_or("");
    if kind == "url" {
        if let Some(url) = node.get("url").and_then(|u| u.as_str()) {
            if url.starts_with("http://") || url.starts_with("https://") {
                let title = node.get("name").and_then(|n| n.as_str()).unwrap_or("").trim();
                let is_bar = folder.is_empty();
                out.push((
                    if title.is_empty() { host_label(url) } else { title.to_string() },
                    url.to_string(),
                    folder.to_string(),
                    is_bar,
                ));
            }
        }
        return;
    }
    let next_folder = if kind == "folder" {
        let name = node.get("name").and_then(|n| n.as_str()).unwrap_or("").trim();
        if name.is_empty() || name.eq_ignore_ascii_case("Bookmarks bar") || name.eq_ignore_ascii_case("Bookmarks Bar") || name.eq_ignore_ascii_case("Favorites bar") {
            folder.to_string()
        } else {
            name.to_string()
        }
    } else {
        folder.to_string()
    };
    if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
        for ch in children {
            collect_chromium_bookmarks(ch, &next_folder, out);
        }
    }
}

fn collect_safari_bookmarks(node: &Value, folder: &str, out: &mut Vec<(String, String, String, bool)>) {
    let btype = node.get("WebBookmarkType").and_then(|t| t.as_str()).unwrap_or("");
    if btype == "WebBookmarkTypeLeaf" {
        if let Some(url) = node.get("URLString").and_then(|u| u.as_str()) {
            if url.starts_with("http://") || url.starts_with("https://") {
                let title = node
                    .get("URIDictionary")
                    .and_then(|d| d.get("title"))
                    .and_then(|t| t.as_str())
                    .unwrap_or("")
                    .trim();
                let is_fav = folder.eq_ignore_ascii_case("BookmarksBar") || folder.eq_ignore_ascii_case("Favorites");
                let clean_folder = if is_fav { String::new() } else { folder.to_string() };
                out.push((
                    if title.is_empty() { host_label(url) } else { title.to_string() },
                    url.to_string(),
                    clean_folder,
                    is_fav,
                ));
            }
        }
        return;
    }
    let title = node.get("Title").and_then(|t| t.as_str()).unwrap_or("").trim();
    let next_folder = if !title.is_empty() && title != "BookmarksMenu" { title } else { folder };
    if let Some(children) = node.get("Children").and_then(|c| c.as_array()) {
        for ch in children {
            collect_safari_bookmarks(ch, next_folder, out);
        }
    }
}

fn read_plist_as_json(plist_path: &Path) -> Option<String> {
    let tmp = std::env::temp_dir().join("statra_safari_bm.plist");
    fs::copy(plist_path, &tmp).ok()?;
    let out = Command::new("plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(&tmp)
        .output()
        .ok();
    let _ = fs::remove_file(&tmp);
    out.filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
}

fn copy_temp_db(db_path: &Path, tag: &str) -> Option<PathBuf> {
    if !db_path.exists() {
        return None;
    }
    let tmp = std::env::temp_dir().join(format!("statra_import_{tag}.sqlite"));
    fs::copy(db_path, &tmp).ok()?;
    Some(tmp)
}

fn read_sqlite_urls(db_path: &Path, query: &str) -> Vec<(String, String)> {
    let tmp = match copy_temp_db(db_path, "hist") {
        Some(t) => t,
        None => return Vec::new(),
    };
    let mut rows = Vec::new();
    if let Ok(out) = Command::new("sqlite3")
        .args(["-separator", "\t"])
        .arg(&tmp)
        .arg(query)
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                let mut parts = line.splitn(2, '\t');
                let url = parts.next().unwrap_or("").trim();
                let title = parts.next().unwrap_or("").trim();
                if url.starts_with("http://") || url.starts_with("https://") {
                    rows.push((url.to_string(), title.to_string()));
                }
            }
        }
    }
    if rows.is_empty() {
        // Pure-Rust fallback if sqlite3 CLI is not installed (e.g., fresh Windows)
        if let Ok(bytes) = fs::read(&tmp) {
            rows = extract_urls_from_bytes(&bytes, 180);
        }
    }
    let _ = fs::remove_file(&tmp);
    rows
}

fn read_sqlite_3col(db_path: &Path, query: &str) -> Vec<(String, String, String)> {
    let tmp = match copy_temp_db(db_path, "bm") {
        Some(t) => t,
        None => return Vec::new(),
    };
    let mut rows = Vec::new();
    if let Ok(out) = Command::new("sqlite3")
        .args(["-separator", "\t"])
        .arg(&tmp)
        .arg(query)
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            for line in txt.lines() {
                let mut parts = line.splitn(3, '\t');
                let title = parts.next().unwrap_or("").trim();
                let url = parts.next().unwrap_or("").trim();
                let folder = parts.next().unwrap_or("").trim();
                if url.starts_with("http://") || url.starts_with("https://") {
                    rows.push((title.to_string(), url.to_string(), folder.to_string()));
                }
            }
        }
    }
    let _ = fs::remove_file(&tmp);
    rows
}

fn extract_urls_from_bytes(bytes: &[u8], limit: usize) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 8 < bytes.len() && out.len() < limit {
        let is_https = bytes[i..].starts_with(b"https://");
        let is_http = !is_https && bytes[i..].starts_with(b"http://");
        if is_https || is_http {
            let start = i;
            let mut end = start;
            while end < bytes.len() && end - start < 240 {
                let b = bytes[end];
                if b < 0x21 || b > 0x7e || b == b'"' || b == b'\'' || b == b'<' || b == b'>' || b == b'\\' {
                    break;
                }
                end += 1;
            }
            if let Ok(u) = std::str::from_utf8(&bytes[start..end]) {
                let low = u.to_ascii_lowercase();
                let skip = low.ends_with(".js") || low.ends_with(".css") || low.ends_with(".png")
                    || low.ends_with(".jpg") || low.ends_with(".svg") || low.ends_with(".ico")
                    || low.ends_with(".woff2") || low.contains("favicon");
                if u.len() > 11 && u.contains('.') && !skip && seen.insert(u.to_string()) {
                    out.push((u.to_string(), host_label(u)));
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

fn parse_netscape_bookmarks_html(html: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut current_folder = String::new();
    for line in html.lines() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        if let Some(h3_start) = low.find("<h3") {
            if let Some(gt) = trimmed[h3_start..].find('>') {
                let after = &trimmed[h3_start + gt + 1..];
                if let Some(end) = after.to_ascii_lowercase().find("</h3>") {
                    let name = after[..end].trim();
                    if !name.eq_ignore_ascii_case("Bookmarks bar") && !name.eq_ignore_ascii_case("Bookmarks Toolbar") {
                        current_folder = name.to_string();
                    }
                }
            }
        }
        if let Some(href_idx) = low.find("href=\"") {
            let after_href = &trimmed[href_idx + 6..];
            if let Some(q_end) = after_href.find('"') {
                let url = &after_href[..q_end];
                if url.starts_with("http://") || url.starts_with("https://") {
                    let title = after_href[q_end..]
                        .find('>')
                        .and_then(|gt| {
                            let body = &after_href[q_end + gt + 1..];
                            body.to_ascii_lowercase().find("</a>").map(|e| body[..e].trim().to_string())
                        })
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| host_label(url));
                    out.push((title, url.to_string(), current_folder.clone()));
                }
            }
        }
    }
    out
}
