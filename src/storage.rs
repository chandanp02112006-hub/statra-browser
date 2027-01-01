use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedPassword {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub url: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    pub added_at: String,
    #[serde(default)]
    pub folder: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub title: String,
    pub url: String,
    pub visited_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadItem {
    pub filename: String,
    pub url: String,
    pub path: String,
    pub status: String,
    #[serde(default)]
    pub downloaded_bytes: u64,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub speed_bps: u64,
    #[serde(default)]
    pub eta_secs: u64,
    #[serde(default)]
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteShieldConfig {
    pub enabled: bool,
    pub block_ads_trackers: bool,
    pub upgrade_https: bool,
    pub block_fingerprinting: bool,
    pub block_cookie_banners: bool,
    pub block_scripts: bool,
}

impl Default for SiteShieldConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            block_ads_trackers: true,
            upgrade_https: true,
            block_fingerprinting: true,
            block_cookie_banners: true,
            block_scripts: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SitePermissions {
    #[serde(default)]
    pub microphone: bool,
    #[serde(default)]
    pub notifications: bool,
    #[serde(default)]
    pub camera: bool,
    #[serde(default)]
    pub location: bool,
    #[serde(default)]
    pub boost_enabled: bool,
    #[serde(default)]
    pub boost_css: String,
}

impl Default for SitePermissions {
    fn default() -> Self {
        Self {
            microphone: false,
            notifications: false,
            camera: false,
            location: false,
            boost_enabled: false,
            boost_css: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSettings {
    #[serde(default = "default_proxy_mode")]
    pub proxy_mode: String,
    #[serde(default)]
    pub proxy_host: String,
    #[serde(default = "default_doh")]
    pub dns_over_https: bool,
    #[serde(default = "default_doh_provider")]
    pub doh_provider: String,
    #[serde(default = "default_ua")]
    pub user_agent_preset: String,
    #[serde(default = "default_true")]
    pub force_https: bool,
}

fn default_proxy_mode() -> String { "system".into() }
fn default_doh() -> bool { true }
fn default_doh_provider() -> String { "cloudflare".into() }
fn default_ua() -> String { "default".into() }

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            proxy_mode: default_proxy_mode(),
            proxy_host: String::new(),
            dns_over_https: default_doh(),
            doh_provider: default_doh_provider(),
            user_agent_preset: default_ua(),
            force_https: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSettings {
    #[serde(default = "default_ai_provider")]
    pub provider: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default = "default_ollama_model")]
    pub ollama_model: String,
}

fn default_ai_provider() -> String { "gemini".into() }
fn default_ai_model() -> String { "gemini-2.5-flash".into() }
fn default_ollama_model() -> String { "llama3.2".into() }

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: default_ai_provider(),
            api_key: String::new(),
            model: default_ai_model(),
            ollama_model: default_ollama_model(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsSettings {
    #[serde(default = "default_edge_voice")]
    pub edge_voice: String,
    #[serde(default = "default_tts_rate")]
    pub rate: String,
    #[serde(default)]
    pub installed_voices: Vec<String>,
    #[serde(default)]
    pub engine_installed: bool,
}

fn default_edge_voice() -> String { "en-US-AvaMultilingualNeural".into() }
fn default_tts_rate() -> String { "+0%".into() }

impl Default for TtsSettings {
    fn default() -> Self {
        Self {
            edge_voice: default_edge_voice(),
            rate: default_tts_rate(),
            installed_voices: Vec::new(),
            engine_installed: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSettings {
    #[serde(default = "default_sync_provider")]
    pub provider: String,
    #[serde(default)]
    pub account_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub remote_file_id: String,
    #[serde(default)]
    pub last_synced: String,
    #[serde(default = "default_true")]
    pub include_tabs: bool,
    #[serde(default = "default_true")]
    pub auto_sync: bool,
}

fn default_sync_provider() -> String { "github".into() }

impl Default for SyncSettings {
    fn default() -> Self {
        Self {
            provider: default_sync_provider(),
            account_name: String::new(),
            email: String::new(),
            token: String::new(),
            remote_file_id: String::new(),
            last_synced: String::new(),
            include_tabs: true,
            auto_sync: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutEntry {
    pub id: String,
    pub label: String,
    pub category: String,
    pub keys: String,
    pub default_keys: String,
}

pub fn default_shortcuts() -> Vec<ShortcutEntry> {
    let items = [
        ("new_tab", "New Tab (Floating Spotlight)", "Tabs", "Ctrl+T"),
        ("close_tab", "Close Current Tab", "Tabs", "Ctrl+W"),
        ("reopen_tab", "Reopen Closed Tab", "Tabs", "Ctrl+Shift+T"),
        ("duplicate_tab", "Duplicate Tab", "Tabs", "Ctrl+Shift+D"),
        ("pin_tab", "Pin / Unpin Tab", "Tabs", "Alt+P"),
        ("unload_tab", "Unload / Sleep Tab", "Tabs", "Alt+U"),
        ("spotlight", "Spotlight Search / Address Bar", "Navigation", "Ctrl+L"),
        ("reload", "Reload Page", "Navigation", "Ctrl+R"),
        ("back", "Navigate Back", "Navigation", "Alt+ArrowLeft"),
        ("forward", "Navigate Forward", "Navigation", "Alt+ArrowRight"),
        ("find_in_page", "Find in Page", "Page", "Ctrl+F"),
        ("bookmark", "Bookmark Current Page", "Page", "Ctrl+D"),
        ("toggle_bookmarks_bar", "Show / Hide Bookmarks", "View", "Ctrl+Shift+B"),
        ("zoom_in", "Zoom In", "View", "Ctrl+="),
        ("zoom_out", "Zoom Out", "View", "Ctrl+-"),
        ("zoom_reset", "Reset Zoom", "View", "Ctrl+0"),
        ("toggle_compact", "Toggle Compact Mode", "Statra UI", "Ctrl+Alt+C"),
        ("toggle_split", "Toggle Split View", "Statra UI", "Ctrl+Alt+S"),
        ("new_incognito", "New Incognito Window", "Window", "Ctrl+Shift+N"),
        ("open_settings", "Open Statra Settings", "Window", "Ctrl+,"),
        ("read_aloud", "Read Aloud Active Page", "AI & Audio", "Ctrl+Shift+U"),
        ("ai_summarize", "AI Summarize Page", "AI & Audio", "Ctrl+Shift+A"),
        ("quick_notes", "Quick Notes Scratchpad", "Statra UI", "Alt+N"),
        ("task_manager", "Tab Task Manager (RAM)", "Tools", "Shift+Escape"),
        ("quit_browser", "Quit Browser", "Window", "Ctrl+Q"),
    ];
    items
        .into_iter()
        .map(|(id, label, cat, keys)| ShortcutEntry {
            id: id.into(),
            label: label.into(),
            category: cat.into(),
            keys: keys.into(),
            default_keys: keys.into(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlagEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub default_enabled: bool,
}

pub fn default_flags() -> Vec<FlagEntry> {
    let items = [
        ("smooth_compact_animation", "120Hz Synchronized Compact Mode", "Drive sidebar and webpage together at up to 120fps during compact transitions.", true),
        ("compact_peek_hover", "Hover-to-Peek Sidebar", "Automatically slide out the sidebar when hovering the left edge in Compact Mode.", true),
        ("spotlight_over_page", "Floating Spotlight Search", "Open Ctrl+L search overlay directly over the active page instead of a new tab.", true),
        ("tab_hover_preview", "Alt+Tab Visual Preview Strip", "Show centered visual tab preview strip when cycling tabs with Alt+Tab or Ctrl+Tab.", true),
        ("edge_tts_streaming", "Chunked Statra Neural TTS", "Split page reading into sentences for instant Backward, Pause, Forward, and Stop controls.", true),
        ("strict_adblock_cosmetic", "Aggressive Cosmetic Ad Filtering", "Hide empty ad containers and sponsored feed cards across websites.", true),
        ("webrtc_ip_protection", "WebRTC Local IP Leak Protection", "Prevent websites from discovering local LAN IPs via WebRTC ICE candidates.", true),
        ("dark_reader_force", "Force Dark Mode on All Sites", "Apply smart dark-mode CSS filter to bright websites automatically.", false),
        ("hardware_accel_hints", "GPU Compositing Layer Hints", "Promote animated chrome layers for smoother Wayland/Intel Arc rendering.", true),
        ("warn_on_quit", "Warn Before Quitting with Ctrl+Q", "Show confirmation prompt before closing the browser with Ctrl+Q.", true),
    ];
    items
        .into_iter()
        .map(|(id, name, desc, en)| FlagEntry {
            id: id.into(),
            name: name.into(),
            description: desc.into(),
            enabled: en,
            default_enabled: en,
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    pub enabled: bool,
    #[serde(default)]
    pub badge: String,
    #[serde(default)]
    pub css: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub install_dir: String,
    #[serde(default)]
    pub icon_data: String,
    #[serde(default)]
    pub popup_file: String,
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub native_id: String,
}

pub fn default_extensions() -> Vec<ExtensionItem> {
    Vec::new()
}

pub fn default_search_ui_mode() -> String { "ask".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWorkspace {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub accent: String,
    pub gradient: String,
    #[serde(default)]
    pub isolated_account: bool,
    #[serde(default = "default_search_ui_mode")]
    pub search_ui_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedEssential {
    pub id: String,
    pub title: String,
    pub url: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabFolder {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTab {
    pub workspace_id: String,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub essential_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZenPrefs {
    #[serde(default = "default_true")]
    pub continue_where_left_off: bool,
    #[serde(default = "default_true")]
    pub check_default_browser: bool,
    #[serde(default = "default_true")]
    pub warn_on_quit: bool,
    #[serde(default = "default_dl_dir")]
    pub download_location: String,
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default = "default_true")]
    pub spellcheck: bool,
    #[serde(default = "default_true")]
    pub smooth_scroll: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default = "default_true")]
    pub open_links_in_tabs: bool,
    #[serde(default)]
    pub open_links_in_background: bool,
    #[serde(default = "default_true")]
    pub autofill_enabled: bool,
    #[serde(default)]
    pub compact_mode_saved: bool,
    #[serde(default = "default_true")]
    pub share_extension_account_across_spaces: bool,
    #[serde(default)]
    pub allow_extensions_in_incognito: bool,
    #[serde(default)]
    pub target_fps: u32,
}

fn default_dl_dir() -> String {
    dirs::download_dir()
        .unwrap_or_else(|| PathBuf::from("~/Downloads"))
        .to_string_lossy()
        .to_string()
}
fn default_lang() -> String { "en-US".into() }

impl Default for ZenPrefs {
    fn default() -> Self {
        Self {
            continue_where_left_off: true,
            check_default_browser: true,
            warn_on_quit: true,
            download_location: default_dl_dir(),
            language: default_lang(),
            spellcheck: true,
            smooth_scroll: true,
            reduced_motion: false,
            open_links_in_tabs: true,
            open_links_in_background: false,
            autofill_enabled: true,
            compact_mode_saved: false,
            share_extension_account_across_spaces: true,
            allow_extensions_in_incognito: false,
            target_fps: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolbarConfig {
    #[serde(default = "default_true")]
    pub show_back_forward: bool,
    #[serde(default = "default_true")]
    pub show_split: bool,
    #[serde(default = "default_true")]
    pub show_read_aloud: bool,
    #[serde(default = "default_true")]
    pub show_ai: bool,
    #[serde(default = "default_true")]
    pub show_shields: bool,
    #[serde(default = "default_true")]
    pub show_incognito: bool,
    #[serde(default = "default_true")]
    pub show_downloads: bool,
    #[serde(default = "default_true")]
    pub show_spaces: bool,
    #[serde(default = "default_true")]
    pub show_essentials: bool,
}

impl Default for ToolbarConfig {
    fn default() -> Self {
        Self {
            show_back_forward: true,
            show_split: true,
            show_read_aloud: true,
            show_ai: true,
            show_shields: true,
            show_incognito: true,
            show_downloads: true,
            show_spaces: true,
            show_essentials: true,
        }
    }
}

fn default_tab_layout() -> String { "horizontal".into() }
fn default_image_theme() -> String { "none".into() }


fn default_tab_position() -> String { "top".into() }
fn default_address_bar_pos() -> String { "top".into() }
fn default_ui_density() -> String { "normal".into() }
fn default_new_tab_pos() -> String { "end".into() }
fn default_close_tab_act() -> String { "mru".into() }
fn default_sidebar_w() -> f64 { 232.0 }
fn default_corner_radius() -> u32 { 10 }
fn default_ui_scale() -> u32 { 100 }
fn default_hibernate_mins() -> u64 { 60 }
fn default_max_live_tabs() -> usize { 0 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VivaldiConfig {
    #[serde(default = "default_tab_position")]
    pub tab_position: String,
    #[serde(default = "default_sidebar_w")]
    pub sidebar_width: f64,
    #[serde(default = "default_address_bar_pos")]
    pub address_bar_pos: String,
    #[serde(default = "default_corner_radius")]
    pub corner_radius: u32,
    #[serde(default = "default_ui_density")]
    pub ui_density: String,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: u32,
    #[serde(default = "default_new_tab_pos")]
    pub new_tab_position: String,
    #[serde(default = "default_close_tab_act")]
    pub close_tab_activation: String,
    #[serde(default)]
    pub double_click_close_tab: bool,
    #[serde(default = "default_true")]
    pub show_tab_close_button: bool,
    #[serde(default = "default_hibernate_mins")]
    pub tab_hibernate_mins: u64,
    #[serde(default = "default_max_live_tabs")]
    pub max_live_tabs: usize,
    #[serde(default = "default_true")]
    pub mouse_gestures: bool,
    #[serde(default)]
    pub rocker_gestures: bool,
    #[serde(default = "default_true")]
    pub quick_commands_f2: bool,
    #[serde(default)]
    pub show_status_bar: bool,
    #[serde(default)]
    pub panel_auto_close: bool,
    #[serde(default = "default_tab_position")]
    pub default_tab_position: String,
    #[serde(default)]
    pub default_compact_mode: bool,
    #[serde(default)]
    pub minimal_mode: bool,
    #[serde(default = "default_true")]
    pub zen_float_bar: bool,
    #[serde(default)]
    pub zen_translucent_bar: bool,
    #[serde(default = "default_true")]
    pub show_bookmarks: bool,
    #[serde(default = "default_bookmarks_mode")]
    pub bookmarks_mode: String,
}
fn default_bookmarks_mode() -> String { "bar".into() }

impl Default for VivaldiConfig {
    fn default() -> Self {
        Self {
            tab_position: default_tab_position(),
            sidebar_width: default_sidebar_w(),
            address_bar_pos: default_address_bar_pos(),
            corner_radius: default_corner_radius(),
            ui_density: default_ui_density(),
            ui_scale: default_ui_scale(),
            new_tab_position: default_new_tab_pos(),
            close_tab_activation: default_close_tab_act(),
            double_click_close_tab: false,
            show_tab_close_button: true,
            tab_hibernate_mins: default_hibernate_mins(),
            max_live_tabs: default_max_live_tabs(),
            mouse_gestures: true,
            rocker_gestures: false,
            quick_commands_f2: true,
            show_status_bar: false,
            panel_auto_close: false,
            default_tab_position: default_tab_position(),
            default_compact_mode: false,
            minimal_mode: false,
            zen_float_bar: true,
            zen_translucent_bar: false,
            show_bookmarks: true,
            bookmarks_mode: default_bookmarks_mode(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GestureConfig {
    #[serde(default = "default_true")]
    pub mouse_enabled: bool,
    #[serde(default = "default_true")]
    pub touchpad_enabled: bool,
    #[serde(default = "default_true")]
    pub pinch_zoom: bool,
    #[serde(default = "default_tp_sens")]
    pub touchpad_sensitivity: u32,
    #[serde(default = "default_mg_left")]
    pub mouse_left: String,
    #[serde(default = "default_mg_right")]
    pub mouse_right: String,
    #[serde(default = "default_mg_up")]
    pub mouse_up: String,
    #[serde(default = "default_mg_down")]
    pub mouse_down: String,
    #[serde(default = "default_mg_dr")]
    pub mouse_down_right: String,
    #[serde(default = "default_mg_lu")]
    pub mouse_left_up: String,
    #[serde(default = "default_mg_ud")]
    pub mouse_up_down: String,
    #[serde(default = "default_mg_du")]
    pub mouse_down_up: String,
    #[serde(default = "default_mg_ru")]
    pub mouse_right_up: String,
    #[serde(default = "default_mg_left")]
    pub touchpad_left: String,
    #[serde(default = "default_mg_right")]
    pub touchpad_right: String,
}

fn default_tp_sens() -> u32 { 45 }
fn default_mg_left() -> String { "back".into() }
fn default_mg_right() -> String { "forward".into() }
fn default_mg_up() -> String { "scroll_top".into() }
fn default_mg_down() -> String { "new_tab".into() }
fn default_mg_dr() -> String { "close_tab".into() }
fn default_mg_lu() -> String { "reopen_closed_tab".into() }
fn default_mg_ud() -> String { "reload".into() }
fn default_mg_du() -> String { "scroll_bottom".into() }
fn default_mg_ru() -> String { "toggle_compact".into() }

impl Default for GestureConfig {
    fn default() -> Self {
        Self {
            mouse_enabled: true,
            touchpad_enabled: true,
            pinch_zoom: true,
            touchpad_sensitivity: 45,
            mouse_left: "back".into(),
            mouse_right: "forward".into(),
            mouse_up: "scroll_top".into(),
            mouse_down: "new_tab".into(),
            mouse_down_right: "close_tab".into(),
            mouse_left_up: "reopen_closed_tab".into(),
            mouse_up_down: "reload".into(),
            mouse_down_up: "scroll_bottom".into(),
            mouse_right_up: "toggle_compact".into(),
            touchpad_left: "back".into(),
            touchpad_right: "forward".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedData {
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    #[serde(default)]
    pub site_shields: HashMap<String, SiteShieldConfig>,
    #[serde(default)]
    pub site_permissions: HashMap<String, SitePermissions>,
    #[serde(default = "default_search_engine")]
    pub search_engine: String,
    #[serde(default = "default_ui_font")]
    pub ui_font: String,
    #[serde(default = "default_anim_ms")]
    pub sidebar_anim_ms: f64,
    #[serde(default = "default_true")]
    pub restore_session: bool,
    #[serde(default = "default_true")]
    pub alt_tab_switcher_enabled: bool,
    #[serde(default)]
    pub cycle_other_spaces: bool,
    #[serde(default = "default_true")]
    pub cycle_unloaded_tabs: bool,
    #[serde(default = "default_theme")]
    pub theme_preset: String,
    #[serde(default = "default_tab_layout")]
    pub tab_layout: String,
    #[serde(default = "default_image_theme")]
    pub image_theme: String,
    #[serde(default)]
    pub custom_image_theme: String,
    #[serde(default)]
    pub toolbar: ToolbarConfig,
    #[serde(default)]
    pub vivaldi: VivaldiConfig,
    #[serde(default)]
    pub network: NetworkSettings,
    #[serde(default)]
    pub ai: AiSettings,
    #[serde(default)]
    pub tts: TtsSettings,
    #[serde(default)]
    pub sync: SyncSettings,
    #[serde(default)]
    pub prefs: ZenPrefs,
    #[serde(default = "default_shortcuts")]
    pub shortcuts: Vec<ShortcutEntry>,
    #[serde(default = "default_flags")]
    pub flags: Vec<FlagEntry>,
    #[serde(default = "default_extensions")]
    pub extensions: Vec<ExtensionItem>,
    #[serde(default)]
    pub saved_workspaces: Vec<SavedWorkspace>,
    #[serde(default)]
    pub saved_essentials: Vec<SavedEssential>,
    #[serde(default)]
    pub saved_folders: Vec<TabFolder>,
    #[serde(default)]
    pub saved_tabs: Vec<SavedTab>,
    #[serde(default)]
    pub last_active_workspace: String,
    #[serde(default)]
    pub last_active_tab_url: String,
    #[serde(default)]
    pub default_migrated_v0751: bool,
    #[serde(default)]
    pub ext_cleaned_v07514: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub passwords: Vec<SavedPassword>,
    #[serde(default)]
    pub adblock_paused_globally: bool,
    #[serde(default = "default_true")]
    pub block_yt_shorts: bool,
    #[serde(default)]
    pub gestures: GestureConfig,
    #[serde(default)]
    pub quick_notes: String,
    #[serde(default)]
    pub custom_gradient_css: String,
    #[serde(default)]
    pub custom_gradient_colors: Vec<String>,
    #[serde(default = "default_grad_angle")]
    pub custom_gradient_angle: u16,
}
fn default_grad_angle() -> u16 { 135 }

fn default_search_engine() -> String { "brave".into() }
fn default_ui_font() -> String { "system".into() }
fn default_anim_ms() -> f64 { 380.0 }
fn default_true() -> bool { true }
fn default_theme() -> String { "midnight".into() }

impl Default for PersistedData {
    fn default() -> Self {
        Self {
            bookmarks: Vec::new(),
            history: Vec::new(),
            site_shields: HashMap::new(),
            site_permissions: HashMap::new(),
            search_engine: default_search_engine(),
            ui_font: default_ui_font(),
            sidebar_anim_ms: default_anim_ms(),
            restore_session: true,
            alt_tab_switcher_enabled: true,
            cycle_other_spaces: false,
            cycle_unloaded_tabs: true,
            theme_preset: default_theme(),
            tab_layout: default_tab_layout(),
            image_theme: default_image_theme(),
            custom_image_theme: String::new(),
            toolbar: ToolbarConfig::default(),
            vivaldi: VivaldiConfig::default(),
            network: NetworkSettings::default(),
            ai: AiSettings::default(),
            tts: TtsSettings::default(),
            sync: SyncSettings::default(),
            prefs: ZenPrefs::default(),
            shortcuts: default_shortcuts(),
            flags: default_flags(),
            extensions: default_extensions(),
            saved_workspaces: Vec::new(),
            saved_essentials: Vec::new(),
            saved_folders: Vec::new(),
            saved_tabs: Vec::new(),
            last_active_workspace: "personal".into(),
            last_active_tab_url: String::new(),
            default_migrated_v0751: true,
            ext_cleaned_v07514: true,
            onboarding_completed: false,
            passwords: Vec::new(),
            adblock_paused_globally: false,
            block_yt_shorts: true,
            gestures: GestureConfig::default(),
            quick_notes: String::new(),
            custom_gradient_css: String::new(),
            custom_gradient_colors: vec!["#ff4d8d".into(), "#7c5cff".into(), "#38bdf8".into()],
            custom_gradient_angle: 135,
        }
    }
}

pub struct Storage {
    pub root: PathBuf,
    pub incognito: bool,
    pub data: PersistedData,
    pub downloads: Vec<DownloadItem>,
}

impl Storage {
    pub fn load(incognito: bool) -> Self {
        if incognito {
            let root = std::env::temp_dir().join(format!("zen-rust-incognito-{}", std::process::id()));
            let _ = fs::create_dir_all(&root);
            return Self {
                root,
                incognito: true,
                data: PersistedData::default(),
                downloads: Vec::new(),
            };
        }

        let root = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("zen-rust-browser");
        let _ = fs::create_dir_all(&root);
        let data_path = root.join("data.json");
        let existed_on_disk = data_path.exists();
        let mut data = fs::read_to_string(&data_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedData>(&s).ok())
            .unwrap_or_default();
        // Only treat a brand-new profile (no data.json on disk) as a fresh install.
        // Updates and reopens must never re-pop the Welcome onboarding page.
        if existed_on_disk {
            data.onboarding_completed = true;
        }

        if data.shortcuts.is_empty() {
            data.shortcuts = default_shortcuts();
        } else {
            for def in default_shortcuts() {
                if !data.shortcuts.iter().any(|s| s.id == def.id) {
                    data.shortcuts.push(def);
                }
            }
            if let Some(ra) = data.shortcuts.iter_mut().find(|s| s.id == "read_aloud") {
                ra.default_keys = "Ctrl+Shift+U".into();
                if ra.keys.eq_ignore_ascii_case("Ctrl+Shift+R") || ra.keys.trim().is_empty() {
                    ra.keys = "Ctrl+Shift+U".into();
                }
            }
        }
        if data.flags.is_empty() {
            data.flags = default_flags();
        }
        if !data.ext_cleaned_v07514 {
            const LEGACY_IDS: [&str; 8] = [
                "ext-shields", "ext-dark", "ext-sponsor", "ext-bitwarden",
                "ext-ublock", "ext-reader", "ext-tamper", "ext-grammarly",
            ];
            data.extensions.retain(|e| !LEGACY_IDS.contains(&e.id.as_str()));
            data.ext_cleaned_v07514 = true;
        }
        if !data.extensions.iter().any(|e| e.id == "ext-statra-origin") {
            data.extensions.insert(0, ExtensionItem {
                id: "ext-statra-origin".into(),
                name: "Statra Origin Blocker".into(),
                icon: "S".into(),
                color: "#7c5cff".into(),
                enabled: !data.adblock_paused_globally,
                badge: "Origin".into(),
                css: String::new(),
                version: "2.0".into(),
                source: "Built-in Origin Shield".into(),
                install_dir: String::new(),
                icon_data: String::new(),
                popup_file: String::new(),
                source_id: "ext-statra-origin".into(),
                native_id: String::new(),
            });
        }
        // Check if managed Edge TTS runtime already exists
        let venv_bin = root.join("tts-runtime").join("bin").join("edge-tts");
        if venv_bin.exists() {
            data.tts.engine_installed = true;
        }

        let dl_path = root.join("downloads.json");
        let mut downloads: Vec<DownloadItem> = fs::read_to_string(&dl_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<DownloadItem>>(&s).ok())
            .unwrap_or_default();
        for d in downloads.iter_mut() {
            if d.status.contains("Downloading") || d.status.contains("Retrying") {
                d.status = "Interrupted".into();
            }
        }
        if downloads.len() > 100 {
            downloads.truncate(100);
        }

        Self {
            root,
            incognito: false,
            data,
            downloads,
        }
    }

    pub fn cleanup_incognito(&self) {
        if self.incognito {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    pub fn save_downloads(&self) {
        if self.incognito {
            return;
        }
        let dl_path = self.root.join("downloads.json");
        let slice_len = self.downloads.len().min(100);
        if let Ok(json) = serde_json::to_string_pretty(&self.downloads[..slice_len]) {
            let _ = fs::write(dl_path, json);
        }
    }

    pub fn save(&self) {
        if self.incognito {
            return;
        }
        let data_path = self.root.join("data.json");
        if let Ok(json) = serde_json::to_string_pretty(&self.data) {
            let _ = fs::write(data_path, json);
        }
        self.save_downloads();
    }

    pub fn flag_enabled(&self, id: &str) -> bool {
        self.data
            .flags
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.enabled)
            .unwrap_or(false)
    }

    pub fn combined_extensions_css(&self, host: &str) -> String {
        let mut css = String::new();
        for ext in &self.data.extensions {
            if ext.enabled && !ext.css.trim().is_empty() {
                css.push_str(&ext.css);
                css.push('\n');
            }
        }
        if self.flag_enabled("dark_reader_force") {
            css.push_str("html { filter: invert(0.92) hue-rotate(180deg) !important; background: #111 !important; } img, video, picture, canvas, svg { filter: invert(1) hue-rotate(180deg) !important; }\n");
        }
        if let Some(perms) = self.data.site_permissions.get(host) {
            if perms.boost_enabled {
                if perms.boost_css.trim().is_empty() {
                    css.push_str("body { filter: contrast(1.04) saturate(1.08); }\n");
                } else {
                    css.push_str(&perms.boost_css);
                    css.push('\n');
                }
            }
        }
        css
    }

    pub fn permissions_for(&self, host: &str) -> SitePermissions {
        self.data
            .site_permissions
            .get(host)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_permissions_for(&mut self, host: String, perms: SitePermissions) {
        self.data.site_permissions.insert(host, perms);
        self.save();
    }

    pub fn add_history(&mut self, title: String, url: String) {
        if self.incognito || (url.starts_with("statra://") || url.starts_with("zen://")) {
            return;
        }
        let now = chrono::Utc::now().format("%Y-%m-%d %H:%M").to_string();
        self.data.history.retain(|h| h.url != url);
        self.data.history.insert(0, HistoryEntry { title, url, visited_at: now });
        self.data.history.truncate(250);
        self.save();
    }

    pub fn clear_history(&mut self) {
        self.data.history.clear();
        self.save();
    }

    pub fn toggle_bookmark(&mut self, title: String, url: String) -> bool {
        if let Some(pos) = self.data.bookmarks.iter().position(|b| b.url == url) {
            self.data.bookmarks.remove(pos);
            self.save();
            false
        } else {
            let now = chrono::Utc::now().format("%Y-%m-%d").to_string();
            self.data.bookmarks.insert(0, Bookmark { title, url, added_at: now, folder: String::new() });
            self.save();
            true
        }
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.data.bookmarks.iter().any(|b| b.url == url)
    }

    pub fn set_bookmark_folder(&mut self, url: &str, folder: String) {
        if let Some(b) = self.data.bookmarks.iter_mut().find(|b| b.url == url) {
            b.folder = folder.trim().to_string();
            self.save();
        }
    }

    pub fn remove_bookmark(&mut self, url: &str) {
        let before = self.data.bookmarks.len();
        self.data.bookmarks.retain(|b| b.url != url);
        if self.data.bookmarks.len() != before {
            self.save();
        }
    }

    pub fn shield_for(&self, host: &str) -> SiteShieldConfig {
        let mut cfg = self.data.site_shields.get(host).cloned().unwrap_or_default();
        if self.data.adblock_paused_globally {
            cfg.enabled = false;
        }
        cfg
    }

    pub fn set_shield_for(&mut self, host: String, cfg: SiteShieldConfig) {
        self.data.site_shields.insert(host, cfg);
        self.save();
    }

    pub fn set_search_engine(&mut self, engine: String) {
        self.data.search_engine = engine;
        self.save();
    }

    pub fn set_sidebar_anim_ms(&mut self, ms: f64) {
        self.data.sidebar_anim_ms = ms.clamp(120.0, 650.0);
        self.save();
    }
}
