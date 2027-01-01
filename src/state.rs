use crate::storage::{
    AiSettings, Bookmark, DownloadItem, ExtensionItem, FlagEntry, HistoryEntry, NetworkSettings,
    SavedEssential, SavedTab, SavedWorkspace, ShortcutEntry, SitePermissions, SiteShieldConfig,
    Storage, SyncSettings, TabFolder, ToolbarConfig, GestureConfig, VivaldiConfig, TtsSettings, ZenPrefs,
};
use crate::tts_ai_sync::VoiceCatalogEntry;
use serde::{Deserialize, Serialize};

pub const MAX_WORKSPACES: usize = 6;

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Essential {
    pub id: String,
    pub title: String,
    pub url: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub accent: String,
    pub gradient: String,
    pub isolated_account: bool,
    #[serde(default = "crate::storage::default_search_ui_mode")]
    pub search_ui_mode: String,
    pub unloaded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabMeta {
    pub id: u64,
    pub workspace_id: String,
    pub title: String,
    pub url: String,
    pub pinned: bool,
    pub private: bool,
    pub unloaded: bool,
    pub playing_audio: bool,
    pub muted: bool,
    pub loading: bool,
    pub zoom: f64,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub folder_id: Option<String>,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub preview_img: String,
    #[serde(default)]
    pub essential_id: Option<String>,
    #[serde(skip)]
    pub last_active_ts: u64,
    #[serde(default)]
    pub js_mb: f64,
    #[serde(default)]
    pub dom_nodes: u32,
    #[serde(default)]
    pub est_ram_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UiSnapshot {
    pub version: String,
    pub incognito: bool,
    pub workspaces: Vec<Workspace>,
    pub active_workspace: String,
    pub essentials: Vec<Essential>,
    pub folders: Vec<TabFolder>,
    pub tabs: Vec<TabMeta>,
    pub all_tabs: Vec<TabMeta>,
    pub mru_tabs: Vec<TabMeta>,
    pub active_tab: Option<u64>,
    pub split_tab: Option<u64>,
    pub compact_mode: bool,
    pub compact_peek: bool,
    pub mods: Vec<crate::mods::ModInfo>,
    pub scripts_count: usize,
    pub extensions_count: usize,
    pub extensions: Vec<ExtensionItem>,
    pub active_host: String,
    pub active_secure: bool,
    pub active_shield: SiteShieldConfig,
    pub active_permissions: SitePermissions,
    pub active_blocked_count: u64,
    pub active_bookmarked: bool,
    pub bookmarks: Vec<Bookmark>,
    pub passwords: Vec<crate::storage::SavedPassword>,
    pub detected_browsers: Vec<crate::importer::DetectedBrowser>,
    pub adblock_paused_globally: bool,
    pub block_yt_shorts: bool,
    pub total_ram_mb: f64,
    pub process_count: usize,
    pub history: Vec<HistoryEntry>,
    pub downloads: Vec<DownloadItem>,
    pub downloading_active: bool,
    pub ui_font: String,
    pub search_engine: String,
    pub sidebar_anim_ms: f64,
    pub restore_session: bool,
    pub alt_tab_switcher_enabled: bool,
    pub cycle_other_spaces: bool,
    pub cycle_unloaded_tabs: bool,
    pub theme_preset: String,
    pub tab_layout: String,
    pub image_theme: String,
    pub custom_image_theme: String,
    pub toolbar: ToolbarConfig,
    pub vivaldi: VivaldiConfig,
    pub network: NetworkSettings,
    pub ai: AiSettings,
    pub tts: TtsSettings,
    pub voice_catalog: Vec<VoiceCatalogEntry>,
    pub voice_status: String,
    pub sync: SyncSettings,
    pub sync_status: String,
    pub update_status: crate::updater::UpdateStatus,
    pub prefs: ZenPrefs,
    pub shortcuts: Vec<ShortcutEntry>,
    pub flags: Vec<FlagEntry>,
    pub tts_playing: bool,
    pub config_dir: String,
    pub ctrl_tab_open: bool,
    pub max_workspaces: usize,
    pub gestures: GestureConfig,
    pub quick_notes: String,
    pub custom_gradient_css: String,
    pub custom_gradient_colors: Vec<String>,
    pub custom_gradient_angle: u16,
}

pub struct BrowserState {
    pub incognito: bool,
    pub workspaces: Vec<Workspace>,
    pub active_workspace: String,
    pub essentials: Vec<Essential>,
    pub folders: Vec<TabFolder>,
    pub tabs: Vec<TabMeta>,
    pub closed_tabs: Vec<SavedTab>,
    pub mru_order: Vec<u64>,
    pub active_tab: Option<u64>,
    pub split_tab: Option<u64>,
    pub compact_mode: bool,
    pub compact_peek: bool,
    pub ctrl_tab_open: bool,
    pub downloading_active: bool,
    pub tts_playing: bool,
    pub voice_status: String,
    pub sync_status: String,
    pub update_status: crate::updater::UpdateStatus,
    pub next_tab_id: u64,
}

pub fn make_gradient(color: &str) -> String {
    format!(
        "linear-gradient(160deg, color-mix(in srgb, {color} 18%, #101216) 0%, #121419 65%, #0d0f13 100%)"
    )
}

impl BrowserState {
    pub fn from_storage(storage: &Storage) -> Self {
        let workspaces = if storage.incognito {
            vec![Workspace {
                id: "incognito".into(),
                name: "Incognito".into(),
                icon: "🕵".into(),
                accent: "#a855f7".into(),
                gradient: make_gradient("#a855f7"),
                isolated_account: true,
                search_ui_mode: "floating".into(),
                unloaded: false,
            }]
        } else if !storage.data.saved_workspaces.is_empty() {
            storage
                .data
                .saved_workspaces
                .iter()
                .take(MAX_WORKSPACES)
                .map(|w| Workspace {
                    id: w.id.clone(),
                    name: w.name.clone(),
                    icon: if w.icon.is_empty() { "🚀".into() } else { w.icon.clone() },
                    accent: w.accent.clone(),
                    gradient: if w.gradient.is_empty() { make_gradient(&w.accent) } else { w.gradient.clone() },
                    isolated_account: w.isolated_account,
                    search_ui_mode: if w.search_ui_mode.is_empty() { "ask".into() } else { w.search_ui_mode.clone() },
                    unloaded: false,
                })
                .collect()
        } else {
            vec![
                Workspace {
                    id: "personal".into(),
                    name: "Personal".into(),
                    icon: "🚀".into(),
                    accent: "#8b5cf6".into(),
                    gradient: make_gradient("#8b5cf6"),
                    isolated_account: false,
                    search_ui_mode: "ask".into(),
                    unloaded: false,
                },
                Workspace {
                    id: "learn".into(),
                    name: "Learn".into(),
                    icon: "🎒".into(),
                    accent: "#10b981".into(),
                    gradient: make_gradient("#10b981"),
                    isolated_account: false,
                    search_ui_mode: "ask".into(),
                    unloaded: false,
                },
                Workspace {
                    id: "dev".into(),
                    name: "Dev".into(),
                    icon: "🖥️".into(),
                    accent: "#06b6d4".into(),
                    gradient: make_gradient("#06b6d4"),
                    isolated_account: true,
                    search_ui_mode: "ask".into(),
                    unloaded: false,
                },
            ]
        };

        let active_workspace = if workspaces.iter().any(|w| w.id == storage.data.last_active_workspace) {
            storage.data.last_active_workspace.clone()
        } else {
            workspaces[0].id.clone()
        };

        let essentials = if !storage.incognito && !storage.data.saved_essentials.is_empty() {
            storage
                .data
                .saved_essentials
                .iter()
                .map(|e| Essential {
                    id: e.id.clone(),
                    title: e.title.clone(),
                    url: e.url.clone(),
                    icon: e.icon.clone(),
                })
                .collect()
        } else {
            Vec::new()
        };

        Self {
            incognito: storage.incognito,
            workspaces,
            active_workspace,
            essentials,
            folders: if storage.incognito { Vec::new() } else { storage.data.saved_folders.clone() },
            tabs: Vec::new(),
            closed_tabs: Vec::new(),
            mru_order: Vec::new(),
            active_tab: None,
            split_tab: None,
            compact_mode: if storage.incognito { false } else { storage.data.prefs.compact_mode_saved },
            compact_peek: false,
            ctrl_tab_open: false,
            downloading_active: false,
            tts_playing: false,
            voice_status: String::new(),
            sync_status: String::new(),
            update_status: crate::updater::UpdateStatus::default(),
            next_tab_id: 1,
        }
    }

    pub fn touch_mru(&mut self, id: u64) {
        self.mru_order.retain(|x| *x != id);
        self.mru_order.insert(0, id);
        let ts = now_secs();
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            t.last_active_ts = ts;
        }
    }

    pub fn alloc_tab_in(
        &mut self,
        workspace_id: String,
        url: String,
        title: String,
        private: bool,
        unloaded: bool,
        pinned: bool,
        folder_id: Option<String>,
    ) -> TabMeta {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let is_internal = url.starts_with("statra://") || url.starts_with("zen://");
        let tab = TabMeta {
            id,
            workspace_id: workspace_id.clone(),
            title,
            url,
            pinned,
            private: private || self.incognito,
            unloaded,
            playing_audio: false,
            muted: false,
            loading: !is_internal && !unloaded,
            zoom: 1.0,
            can_go_back: false,
            can_go_forward: false,
            folder_id,
            preview: String::new(),
            preview_img: String::new(),
            essential_id: None,
            last_active_ts: now_secs(),
            js_mb: 0.0,
            dom_nodes: 0,
            est_ram_mb: 0.0,
        };
        self.tabs.push(tab.clone());
        if !unloaded {
            if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == workspace_id) {
                ws.unloaded = false;
            }
            self.active_tab = Some(id);
            self.touch_mru(id);
        }
        tab
    }

    pub fn alloc_tab(&mut self, url: String, title: String, private: bool) -> TabMeta {
        let ws = self.active_workspace.clone();
        self.alloc_tab_in(ws, url, title, private, false, false, None)
    }

    pub fn workspace_tabs(&self) -> Vec<TabMeta> {
        self.tabs
            .iter()
            .filter(|t| t.workspace_id == self.active_workspace)
            .cloned()
            .collect()
    }

    pub fn workspace_folders(&self) -> Vec<TabFolder> {
        self.folders
            .iter()
            .filter(|f| f.workspace_id == self.active_workspace)
            .cloned()
            .collect()
    }

    pub fn mru_filtered_tabs(&self, include_other_spaces: bool, include_unloaded: bool) -> Vec<TabMeta> {
        let matches = |t: &TabMeta| -> bool {
            (include_other_spaces || t.workspace_id == self.active_workspace)
                && (include_unloaded || !t.unloaded || Some(t.id) == self.active_tab)
        };
        let mut out = Vec::new();
        for id in &self.mru_order {
            if let Some(t) = self.tabs.iter().find(|t| t.id == *id && matches(t)) {
                out.push(t.clone());
            }
        }
        for t in &self.tabs {
            if matches(t) && !out.iter().any(|x| x.id == t.id) {
                out.push(t.clone());
            }
        }
        out
    }

    pub fn active_tab_ref(&self) -> Option<&TabMeta> {
        self.active_tab.and_then(|id| self.tabs.iter().find(|t| t.id == id))
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut TabMeta> {
        self.active_tab.and_then(|id| self.tabs.iter_mut().find(|t| t.id == id))
    }

    pub fn snapshot_to_storage(&self, storage: &mut Storage) {
        if storage.incognito {
            return;
        }
        storage.data.last_active_workspace = self.active_workspace.clone();
        storage.data.prefs.compact_mode_saved = self.compact_mode;
        if let Some(act) = self.active_tab_ref() {
            storage.data.last_active_tab_url = act.url.clone();
        }
        storage.data.saved_workspaces = self
            .workspaces
            .iter()
            .map(|w| SavedWorkspace {
                id: w.id.clone(),
                name: w.name.clone(),
                icon: w.icon.clone(),
                accent: w.accent.clone(),
                gradient: w.gradient.clone(),
                isolated_account: w.isolated_account,
                search_ui_mode: if w.search_ui_mode.is_empty() { "ask".into() } else { w.search_ui_mode.clone() },
            })
            .collect();
        storage.data.saved_essentials = self
            .essentials
            .iter()
            .map(|e| SavedEssential {
                id: e.id.clone(),
                title: e.title.clone(),
                url: e.url.clone(),
                icon: e.icon.clone(),
            })
            .collect();
        storage.data.saved_folders = self.folders.clone();
        storage.data.saved_tabs = self
            .tabs
            .iter()
            .filter(|t| !t.private && !t.url.starts_with("statra://settings") && !t.url.starts_with("zen://settings") && !t.url.starts_with("statra://welcome"))
            .map(|t| SavedTab {
                workspace_id: t.workspace_id.clone(),
                title: t.title.clone(),
                url: t.url.clone(),
                private: false,
                pinned: t.pinned,
                folder_id: t.folder_id.clone(),
                essential_id: t.essential_id.clone(),
            })
            .collect();
        storage.save();
    }
}

pub fn normalize_url(input: &str, engine: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("statra://newtab") || trimmed.eq_ignore_ascii_case("zen://newtab") || trimmed.eq_ignore_ascii_case("about:newtab") {
        return "statra://newtab".to_string();
    }
    if trimmed.eq_ignore_ascii_case("statra://settings") || trimmed.eq_ignore_ascii_case("zen://settings")
        || trimmed.eq_ignore_ascii_case("about:preferences")
        || trimmed.eq_ignore_ascii_case("about:settings")
    {
        return "statra://settings".to_string();
    }
    if trimmed.eq_ignore_ascii_case("statra://flags") || trimmed.eq_ignore_ascii_case("zen://flags")
        || trimmed.eq_ignore_ascii_case("about:flags")
        || trimmed.eq_ignore_ascii_case("chrome://flags")
    {
        return "statra://flags".to_string();
    }
    if trimmed.eq_ignore_ascii_case("statra://extensions") || trimmed.eq_ignore_ascii_case("zen://extensions")
        || trimmed.eq_ignore_ascii_case("chrome://extensions")
        || trimmed.eq_ignore_ascii_case("edge://extensions")
        || trimmed.eq_ignore_ascii_case("about:addons")
    {
        return "statra://extensions".to_string();
    }
    if trimmed.eq_ignore_ascii_case("statra://pdf") || trimmed.starts_with("statra://pdf#") {
        return trimmed.to_string();
    }
    if let Some(file_url) = local_path_to_file_url(trimmed) {
        if file_url.to_ascii_lowercase().ends_with(".pdf") {
            return format!("statra://pdf#{file_url}");
        }
        return file_url;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("mailto:")
        || lower.starts_with("tel:")
        || lower.starts_with("sms:")
        || lower.starts_with("magnet:")
        || lower.starts_with("geo:")
        || lower.starts_with("data:")
        || lower.starts_with("blob:")
        || lower.starts_with("view-source:")
        || lower.starts_with("ftp://")
        || lower == "about:blank"
    {
        return trimmed.to_string();
    }
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
    {
        let path_part = trimmed.split('#').next().unwrap_or(trimmed).split('?').next().unwrap_or(trimmed);
        if path_part.to_ascii_lowercase().ends_with(".pdf") {
            return format!("statra://pdf#{trimmed}");
        }
        return trimmed.to_string();
    }
    if trimmed.starts_with("chrome-extension://")
        || trimmed.starts_with("edge-extension://")
        || trimmed.starts_with("moz-extension://")
        || trimmed.starts_with("about:")
    {
        return trimmed.to_string();
    }
    if !trimmed.contains(' ') {
        let low = trimmed.to_ascii_lowercase();
        if low == "localhost" || low.starts_with("localhost:") || low.starts_with("localhost/")
            || low.starts_with("127.0.0.1") || low.starts_with("[::1]")
        {
            return format!("http://{trimmed}");
        }
        if trimmed.contains('.') && !trimmed.starts_with('.') && !trimmed.ends_with('.') {
            return format!("https://{trimmed}");
        }
    }
    let query = encode_query_component(trimmed);
    match engine {
        // Without AI (Clean Web Results — Zero AI Overviews, SafeSearch & safety defaults preserved)
        "google_noai" => format!("https://www.google.com/search?q={query}&udm=14&pws=0"),
        "ddg_noai" => format!("https://noai.duckduckgo.com/?q={query}"),
        "brave_noai" => format!("https://search.brave.com/search?q={query}&summary=0"),
        "bing_noai" => format!("https://www.bing.com/search?q={query}+-ai"),
        "startpage" => format!("https://www.startpage.com/do/search?q={query}"),
        // With AI (AI Overviews / AI Answers — SafeSearch & safety defaults preserved)
        "google" => format!("https://www.google.com/search?q={query}&pws=0"),
        "ddg" | "duckduckgo" => format!("https://duckduckgo.com/?q={query}"),
        "bing" => format!("https://www.bing.com/search?q={query}"),
        "perplexity" => format!("https://www.perplexity.ai/search?q={query}"),
        // Default: Brave Search (With AI)
        _ => format!("https://search.brave.com/search?q={query}&summary=1"),
    }
}

pub fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for &b in input.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                use std::fmt::Write;
                let _ = write!(out, "%{:02X}", b);
            }
        }
    }
    out
}

pub fn local_path_to_file_url(raw: &str) -> Option<String> {
    let cleaned = raw.trim().trim_matches('"').trim_matches('\'');
    if cleaned.is_empty() {
        return None;
    }
    let bytes = cleaned.as_bytes();
    let is_win_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    let is_win_unc = cleaned.starts_with("\\\\");
    let is_unix_abs = cleaned.starts_with('/') && (cleaned.to_ascii_lowercase().ends_with(".pdf") || std::path::Path::new(cleaned).exists());
    if !(is_win_drive || is_win_unc || is_unix_abs) {
        return None;
    }
    let resolved = if std::path::Path::new(cleaned).exists() {
        std::fs::canonicalize(cleaned)
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| cleaned.to_string())
    } else {
        cleaned.to_string()
    };
    let stripped = if let Some(s) = resolved.strip_prefix("\\\\?\\UNC\\") {
        format!("//{s}")
    } else if let Some(s) = resolved.strip_prefix("\\\\?\\") {
        s.to_string()
    } else {
        resolved
    };
    let slashed = stripped.replace('\\', "/");
    let mut encoded = String::with_capacity(slashed.len() + 16);
    for ch in slashed.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            ' ' => encoded.push_str("%20"),
            '#' => encoded.push_str("%23"),
            '?' => encoded.push_str("%3F"),
            '[' => encoded.push_str("%5B"),
            ']' => encoded.push_str("%5D"),
            _ => encoded.push(ch),
        }
    }
    if encoded.starts_with("//") {
        Some(format!("file:{encoded}"))
    } else if encoded.starts_with('/') {
        Some(format!("file://{encoded}"))
    } else {
        Some(format!("file:///{encoded}"))
    }
}
