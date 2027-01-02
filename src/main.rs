#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod mods;
mod shields;
mod state;
mod importer;
mod updater;
mod edge_ram;
mod storage;
mod tts_ai_sync;

use mods::ModManager;
use serde::Deserialize;
use shields::{extract_host, ShieldsEngine};
use state::{make_gradient, normalize_url, BrowserState, Essential, UiSnapshot, Workspace, MAX_WORKSPACES};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};
use storage::{
    default_flags, default_shortcuts, AiSettings, DownloadItem, ExtensionItem, NetworkSettings,
    GestureConfig, PersistedData, SavedTab, ShortcutEntry, SiteShieldConfig, Storage, SyncSettings, TabFolder, ToolbarConfig, VivaldiConfig,
    TtsSettings, ZenPrefs,
};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tts_ai_sync::{TtsController, TtsProgress};
use tao::{
    dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize},
    event::{ElementState, Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    keyboard::KeyCode,
    window::WindowBuilder,
};
use wry::{Rect, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "linux")]
use tao::platform::unix::WindowExtUnix;
#[cfg(target_os = "linux")]
use wry::WebViewBuilderExtUnix;

const SIDEBAR_WIDTH: f64 = 232.0;
#[cfg(target_os = "windows")]
const WV2_BROWSER_ARGS: &str = "--extensions-on-chrome-urls --disable-features=msEdgeTrackingPrevention,msEdgeBlockThirdPartyCookies";
const HORIZ_BAR_HEIGHT: f64 = 84.0;

fn theme_border_css(storage: &Storage) -> String {
    if !storage.data.custom_gradient_css.trim().is_empty() {
        return storage.data.custom_gradient_css.clone();
    }
    let it = storage.data.image_theme.as_str();
    if it == "custom" && !storage.data.custom_image_theme.is_empty() {
        return format!("url(\"{}\")", storage.data.custom_image_theme);
    }
    match it {
        "aurora" => "linear-gradient(135deg, #10b981 0%, #0ea5e9 45%, #8b5cf6 100%)".into(),
        "alpine" => "linear-gradient(135deg, #334155 0%, #6d28d9 55%, #0f172a 100%)".into(),
        "ocean" => "linear-gradient(135deg, #0284c7 0%, #0ea5e9 45%, #0c4a6e 100%)".into(),
        "nebula" => "linear-gradient(135deg, #ec4899 0%, #a855f7 50%, #38bdf8 100%)".into(),
        "dunes" => "linear-gradient(135deg, #f97316 0%, #c2410c 55%, #7c2d12 100%)".into(),
        "cyber" => "linear-gradient(135deg, #14b8a6 0%, #38bdf8 50%, #6366f1 100%)".into(),
        "multicolour" => "linear-gradient(135deg, #ec4899 0%, #8b5cf6 25%, #38bdf8 50%, #10b981 75%, #f59e0b 100%)".into(),
        _ => {
            if storage.data.theme_preset == "multicolour" {
                "linear-gradient(135deg, #ec4899 0%, #8b5cf6 25%, #38bdf8 50%, #10b981 75%, #f59e0b 100%)".into()
            } else {
                String::new()
            }
        }
    }
}

fn horiz_bar_height(v: &VivaldiConfig) -> f64 {
    let bm_extra = if !v.minimal_mode && v.show_bookmarks && (v.bookmarks_mode == "bar" || v.bookmarks_mode == "folders") {
        28.0
    } else {
        0.0
    };
    if v.minimal_mode {
        return 46.0;
    }
    let base = match v.ui_density.as_str() {
        "single" => 44.0,
        "compact" => 68.0,
        "spacious" => 96.0,
        _ => HORIZ_BAR_HEIGHT,
    };
    base + bm_extra
}

fn effective_sidebar_width(v: &VivaldiConfig) -> f64 {
    let density_mul = match v.ui_density.as_str() {
        "single" => 0.86,
        "compact" => 0.93,
        "spacious" => 1.12,
        _ => 1.0,
    };
    let zoom = if v.ui_scale >= 50 { (v.ui_scale as f64 / 100.0).clamp(0.80, 1.30) } else { 1.0 };
    (v.sidebar_width.clamp(196.0, 360.0) * density_mul * zoom).clamp(184.0, 380.0)
}
const COMPACT_HANDLE_WIDTH: f64 = 8.0;
const DARK_BG: (u8, u8, u8, u8) = (14, 14, 22, 255);
const CHROME_HTML: &str = include_str!("chrome.html");
const SETTINGS_HTML: &str = include_str!("settings.html");
const NEWTAB_HTML: &str = include_str!("newtab.html");
const WELCOME_HTML: &str = include_str!("welcome.html");
const PDF_VIEWER_HTML: &str = include_str!("pdf_viewer.html");
const PAGE_INJECT_JS: &str = include_str!("page_inject.js");

fn ease_in_out_cubic(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn user_agent_for(preset: &str) -> Option<&'static str> {
    match preset {
        "firefox" => Some("Mozilla/5.0 (X11; Linux x86_64; rv:136.0) Gecko/20100101 Firefox/136.0"),
        "chrome" => Some("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36"),
        _ => None,
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum AppEvent {
    ChromeReady,
    SettingsReady,
    NewtabReady,
    WelcomeReady,
    CompleteOnboarding,
    OpenWelcome,
    OpenSettings { #[serde(default)] section: String },
    OpenSpotlight { #[serde(default)] new_tab: bool },
    OpenIncognitoWindow,
    OpenInNewWindow { #[serde(default)] url: Option<String>, #[serde(default)] close_tab_id: Option<u64> },
    OpenExternalUrl { url: String, title: String },
    NewDownloadTab { url: String },
    SyncTabUrl { #[serde(default)] tab_id: u64, url: String, #[serde(default)] title: String },
    VerifyTabLoad { tab_id: u64, expected_url: String },
    CycleSwitcher,
    CommitSwitcher,
    CancelSwitcher,
    CompactPeek { peek: bool },
    NewTab { #[serde(default)] url: String, #[serde(default)] private: bool },
    SwitchTab { id: u64 },
    CloseTab { id: u64 },
    ReopenClosedTab,
    ClearWorkspaceTabs,
    TogglePin { id: u64 },
    AddToEssentials { id: u64 },
    RenameTab { id: u64, title: String },
    CreateFolder { name: String },
    ToggleFolder { id: String },
    MoveTabToFolder { tab_id: u64, folder_id: Option<String> },
    Navigate { url: String },
    Back,
    Forward,
    Reload,
    SwitchWorkspace { id: String },
    CreateWorkspace { name: String, #[serde(default)] icon: String, color: String, #[serde(default)] isolated_account: bool, #[serde(default)] search_ui_mode: Option<String> },
    UpdateWorkspace { id: String, name: String, icon: String, color: String, isolated_account: bool, #[serde(default)] search_ui_mode: Option<String> },
    SetSpaceSearchMode { #[serde(default)] id: String, mode: String },
    DeleteWorkspace { id: String },
    UnloadSpace { id: String },
    ToggleCompact,
    ToggleSplit,
    ToggleMod { id: String },
    AddMod { name: String, description: String, css: String },
    EditModCss { id: String, css: String },
    UpdateModPref { id: String, key: String, value: String },
    ResetMod { id: String },
    ResetAllMods,
    DeleteMod { id: String },
    ToggleUnload { id: u64 },
    ToggleMute { id: u64 },
    ToggleBookmark,
    ClearHistory,
    FindInPage { query: String },
    Zoom { delta: f64 },
    SetWorkspaceColor { color: String },
    SetTheme { theme: String, accent: String },
    SetUiFont { font: String },
    SetSearchEngine { engine: String },
    SetAnimMs { ms: f64 },
    SetRestoreSession { enabled: bool },
    SetAltTabSwitcher { enabled: bool },
    SetCycleOptions { other_spaces: bool, unloaded: bool },
    UpdateNetwork { network: NetworkSettings },
    UpdateAiTts { ai: AiSettings, tts: TtsSettings },
    UpdateSync { sync: SyncSettings },
    SyncNow,
    SyncRestore,
    SyncLoginAndShift { sync: SyncSettings },
    SyncDone { file_id: String, msg: String },
    SyncError { msg: String },
    SyncRestored { data: Box<PersistedData> },
    ReadAloud { text: String },
    ReadActivePage,
    RaAutonextArm { config: String },
    RaStateChanged { active: bool },
    TtsFallback { text: String },
    AskAi { prompt: String },
    SummarizeActivePage,
    AiResult { title: String, body: String },
    UpdateShield { host: String, config: SiteShieldConfig },
    ShieldBlocked { #[serde(default)] tab_id: u64 },
    TabAudio { #[serde(default)] tab_id: u64, playing: bool },
    PageStarted { tab_id: u64, #[serde(default)] url: String },
    PageLoaded { tab_id: u64 },
    DownloadStarted { #[serde(default)] tab_id: u64, filename: String, url: String, path: String },
    DownloadCompleted { #[serde(default)] tab_id: u64, url: String, success: bool },
    DownloadProgress {
        url: String,
        downloaded_bytes: u64,
        total_bytes: u64,
        speed_bps: u64,
        eta_secs: u64,
        method: String,
    },
    PauseDownload { url: String },
    ResumeDownload { url: String },
    CancelDownload { url: String },
    OpenExtPanel,
    ToggleExtension { id: String },
    AddExtension { name: String, icon: String, color: String, css: String },
    InstallExtension { path: String },
    RemoveExtension { id: String },
    ToggleSitePermission { host: String, field: String },
    UpdatePrefs { prefs: ZenPrefs },
    UpdateShortcut { id: String, keys: String },
    ResetAllShortcuts,
    ToggleFlag { id: String, enabled: bool },
    ResetAllFlags,
    DownloadTtsVoice { voice_id: String },
    VoiceDownloaded { voice_id: String, msg: String },
    VoiceError { msg: String },
    SelectTtsVoice { voice_id: String },
    RemoveTtsVoice { voice_id: String },
    PreviewTtsVoice { voice_id: String, #[serde(default)] label: String },
    PreviewTtsAudio { data_url: Option<String>, voice_id: String, label: String },
    SynthesizeRaChunk { req_id: u64, text: String, #[serde(default)] voice: String, #[serde(default)] rate: String },
    RaChunkAudio { req_id: u64, data_url: Option<String> },
    PdfViewerReady,
    PdfDataReady { tab_id: u64, payload_json: String },
    TtsPrev,
    TtsPause,
    TtsNext,
    TtsStop,
    TtsProgressUpdate { progress: TtsProgress },
    TtsFallbackChunks { chunks: Vec<String>, index: usize },
    CloseActiveTab,
    DuplicateActiveTab,
    TogglePinActive,
    ToggleUnloadActive,
    SwitchWorkspaceIndex { index: usize },
    RequestQuit,
    AddEssential { title: String, url: String },
    RemoveEssential { id: String },
    RenameFolder { id: String, name: String },
    DeleteFolder { id: String },
    TabPreview { #[serde(default)] tab_id: u64, #[serde(default)] preview: String, #[serde(default)] preview_img: String, #[serde(default)] title: String, #[serde(default)] native: bool },
    SetTabLayout { layout: String },
    SetImageTheme { theme: String, #[serde(default)] custom_data: String },
    UpdateToolbar { toolbar: ToolbarConfig },
    UpdateVivaldi { vivaldi: VivaldiConfig },
    ResetVivaldi,
    OpenEssential { id: String },
    OpenGlance { url: String },
    CloseGlance,
    PromoteGlanceToTab,
    OpenAppMenu,
    SetBookmarkFolder { url: String, folder: String },
    RemoveBookmark { url: String },
    ShowBookmarkHover { open: bool },
    ShowTabsHover { open: bool },
    ToggleBookmarksBar,
    TriggerFindInPage,
    OpenDownloadsPanel,
    ToggleFullscreen,
    SetPageFullscreen { active: bool },
    Relayout,
    SetCompactMode { active: bool },
    UpdateStatusChanged { status: updater::UpdateStatus },
    CheckForUpdates,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    WindowDrag,
    ImportBrowserData {
        engine: String,
        browser_name: String,
        source_path: String,
        #[serde(default = "default_true_ipc")]
        bookmarks: bool,
        #[serde(default = "default_true_ipc")]
        history: bool,
        #[serde(default = "default_true_ipc")]
        pinned: bool,
        #[serde(default = "default_true_ipc")]
        extensions: bool,
        #[serde(default = "default_true_ipc")]
        passwords: bool,
    },
    DeletePassword { id: String },
    ImportMultipleBrowsers {
        sources: Vec<ImportSourceSpec>,
        #[serde(default = "default_true_ipc")]
        bookmarks: bool,
        #[serde(default = "default_true_ipc")]
        history: bool,
        #[serde(default = "default_true_ipc")]
        pinned: bool,
        #[serde(default = "default_true_ipc")]
        extensions: bool,
        #[serde(default = "default_true_ipc")]
        passwords: bool,
    },
    ImportPasswordsCsvText {
        content: String,
        #[serde(default)]
        label: String,
    },
    InstallWebStoreExtension {
        ext_id: String,
        #[serde(default)]
        title: String,
    },
    InstallFirefoxAddon {
        slug: String,
        #[serde(default)]
        title: String,
    },
    ShowToast {
        title: String,
        msg: String,
    },
    RustFallbackDownload {
        url: String,
        filename: String,
        path: String,
        auto_install: bool,
    },
    FallbackDownloadDone {
        url: String,
        path: String,
        filename: String,
        success: bool,
        auto_install: bool,
    },
    ToggleAdblockGlobal,
    SetBlockYtShorts { enabled: bool },
    TabMetrics { tab_id: u64, js_mb: f64, dom_nodes: u32 },
    OpenTaskManager,
    TrimRamNow,
    OpenExtensionPopup { id: String, #[serde(default)] open_in_tab: bool },
    NativeExtensionsSynced { entries: Vec<(String, String)> },
    OpenDownloadFile { path: String },
    RevealDownloadFolder { path: String },
    OpenDownloadsDir,
    IdleCacheCleanupTick,
    SoftRamTrimAfterLoad,
    UpdateGestures { gestures: GestureConfig },
    SaveQuickNotes { text: String },
    OpenQuickNotes,
    ExportData { kind: String },
    UnloadOtherSpaces { keep_id: String },
    SetCustomGradient { css: String, colors: Vec<String>, angle: u16, accent: String },
    StartUpdateNow,
}

#[derive(Debug, Clone, Deserialize)]
struct ImportSourceSpec {
    engine: String,
    browser_name: String,
    source_path: String,
}

fn serve_extension_dir(dir: &Path) -> Option<u16> {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::OnceLock;

    static EXT_SERVERS: OnceLock<Mutex<HashMap<String, u16>>> = OnceLock::new();
    let map_lock = EXT_SERVERS.get_or_init(|| Mutex::new(HashMap::new()));
    let key = dir.to_string_lossy().to_string();
    if let Ok(g) = map_lock.lock() {
        if let Some(&port) = g.get(&key) {
            return Some(port);
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    let port = listener.local_addr().ok()?.port();
    let root = dir.to_path_buf();
    if let Ok(mut g) = map_lock.lock() {
        g.insert(key, port);
    }
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let root_c = root.clone();
            std::thread::spawn(move || {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let raw_path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                let clean = raw_path
                    .split('?')
                    .next()
                    .unwrap_or("/")
                    .trim_start_matches('/')
                    .replace("%20", " ");
                let mut rel = std::path::PathBuf::new();
                for comp in Path::new(&clean).components() {
                    if let std::path::Component::Normal(c) = comp {
                        rel.push(c);
                    }
                }
                let target = root_c.join(&rel);
                if let Ok(bytes) = std::fs::read(&target) {
                    let ext = target
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let mime = match ext.as_str() {
                        "html" | "htm" => "text/html; charset=utf-8",
                        "js" | "mjs" => "application/javascript; charset=utf-8",
                        "css" => "text/css; charset=utf-8",
                        "json" => "application/json; charset=utf-8",
                        "svg" => "image/svg+xml",
                        "png" => "image/png",
                        "jpg" | "jpeg" => "image/jpeg",
                        "gif" => "image/gif",
                        "webp" => "image/webp",
                        "woff2" => "font/woff2",
                        "woff" => "font/woff",
                        "wasm" => "application/wasm",
                        _ => "application/octet-stream",
                    };
                    let out_bytes: Vec<u8> = if ext == "html" || ext == "htm" {
                        let html_str = String::from_utf8_lossy(&bytes);
                        let manifest_raw = std::fs::read_to_string(root_c.join("manifest.json"))
                            .unwrap_or_else(|_| "{}".into());
                        let mut locale_raw = "{}".to_string();
                        for loc in ["en", "en_US", "en_GB", "en-US", "en-GB"] {
                            if let Ok(lr) = std::fs::read_to_string(root_c.join("_locales").join(loc).join("messages.json")) {
                                locale_raw = lr;
                                break;
                            }
                        }
                        if locale_raw == "{}" {
                            if let Ok(ents) = std::fs::read_dir(root_c.join("_locales")) {
                                for ent in ents.flatten() {
                                    if let Ok(lr) = std::fs::read_to_string(ent.path().join("messages.json")) {
                                        locale_raw = lr;
                                        break;
                                    }
                                }
                            }
                        }
                        let m_safe = manifest_raw.replace("</", "<\\/");
                        let l_safe = locale_raw.replace("</", "<\\/");
                        let shim = format!(
                            r#"<script>(function(){{
if(window.__STATRA_EXT_SHIM_DONE)return;window.__STATRA_EXT_SHIM_DONE=true;
var MANIFEST={m_safe};
var LOCALE={l_safe};
var QP=new URLSearchParams(location.search||"");
var EXT_ID=QP.get("__statra_ext")||"statra-ext";
var TAB_URL=QP.get("__statra_tab_url")||"https://example.com";
var TAB_TITLE=QP.get("__statra_tab_title")||"Active Tab";
var STORE_PFX="__statra_ext_v1_"+EXT_ID+"_";
function mkEvt(){{var ls=[];return{{addListener:function(f){{if(typeof f==="function")ls.push(f);}},removeListener:function(f){{ls=ls.filter(function(x){{return x!==f;}});}},hasListener:function(f){{return ls.indexOf(f)>=0;}},hasListeners:function(){{return ls.length>0;}},_emit:function(){{var a=arguments;ls.slice().forEach(function(f){{try{{f.apply(null,a);}}catch(_){{}}}});}}}};}}
function mkArea(area){{
  var pfx=STORE_PFX+area+"_";
  var onCh=mkEvt();
  function readAll(){{var o={{}};try{{for(var i=0;i<localStorage.length;i++){{var k=localStorage.key(i);if(k&&k.indexOf(pfx)===0){{try{{o[k.slice(pfx.length)]=JSON.parse(localStorage.getItem(k));}}catch(_){{o[k.slice(pfx.length)]=localStorage.getItem(k);}}}}}}}}catch(_){{}}return o;}}
  return{{
    get:function(keys,cb){{
      var all=readAll(),res={{}};
      if(keys===null||keys===undefined){{res=all;}}
      else if(typeof keys==="string"){{if(keys in all)res[keys]=all[keys];}}
      else if(Array.isArray(keys)){{keys.forEach(function(k){{if(k in all)res[k]=all[k];}});}}
      else if(typeof keys==="object"){{Object.keys(keys).forEach(function(k){{res[k]=(k in all)?all[k]:keys[k];}});}}
      if(typeof cb==="function")setTimeout(function(){{try{{cb(res);}}catch(_){{}}}},0);
      return Promise.resolve(res);
    }},
    set:function(items,cb){{
      var ch={{}};
      if(items&&typeof items==="object"){{
        Object.keys(items).forEach(function(k){{
          var oldV;try{{oldV=JSON.parse(localStorage.getItem(pfx+k));}}catch(_){{}}
          try{{localStorage.setItem(pfx+k,JSON.stringify(items[k]));}}catch(_){{}}
          ch[k]={{oldValue:oldV,newValue:items[k]}};
        }});
      }}
      onCh._emit(ch,area);
      if(typeof cb==="function")setTimeout(function(){{try{{cb();}}catch(_){{}}}},0);
      return Promise.resolve();
    }},
    remove:function(keys,cb){{
      var arr=Array.isArray(keys)?keys:[keys];
      arr.forEach(function(k){{try{{localStorage.removeItem(pfx+k);}}catch(_){{}}}});
      if(typeof cb==="function")setTimeout(function(){{try{{cb();}}catch(_){{}}}},0);
      return Promise.resolve();
    }},
    clear:function(cb){{
      try{{var ks=[];for(var i=0;i<localStorage.length;i++){{var k=localStorage.key(i);if(k&&k.indexOf(pfx)===0)ks.push(k);}}ks.forEach(function(k){{localStorage.removeItem(k);}});}}catch(_){{}}
      if(typeof cb==="function")setTimeout(function(){{try{{cb();}}catch(_){{}}}},0);
      return Promise.resolve();
    }},
    getBytesInUse:function(keys,cb){{if(typeof keys==="function")cb=keys;if(typeof cb==="function")cb(0);return Promise.resolve(0);}},
    onChanged:onCh
  }};
}}
var i18nMap={{}};
if(LOCALE&&typeof LOCALE==="object"){{Object.keys(LOCALE).forEach(function(k){{i18nMap[k.toLowerCase()]=LOCALE[k];}});}}
function getMsg(key,subs){{
  if(!key)return "";
  var entry=i18nMap[String(key).toLowerCase()];
  var msg=entry&&entry.message?String(entry.message):"";
  if(msg&&subs!==undefined){{
    var arr=Array.isArray(subs)?subs:[subs];
    arr.forEach(function(s,idx){{msg=msg.split("$"+(idx+1)).join(String(s));}});
  }}
  return msg||String(key);
}}
var activeTab={{id:1,index:0,windowId:1,active:true,highlighted:true,currentWindow:true,url:TAB_URL,title:TAB_TITLE,status:"complete",incognito:false}};
function openUrl(u){{
  if(!u)return;
  if(!/^https?:\/\//i.test(u)&&!/^statra:\/\//i.test(u)){{u=location.origin+"/"+String(u).replace(/^\/+/,"");}}
  try{{window.parent.postMessage({{__statra_ext_nav:true,url:u}},"*");}}catch(_){{window.open(u,"_blank");}}
}}
var rtOnMsg=mkEvt(),rtOnConn=mkEvt(),stOnCh=mkEvt();
var api={{
  runtime:{{
    id:EXT_ID,
    lastError:null,
    getManifest:function(){{return MANIFEST||{{}}; }},
    getURL:function(p){{return location.origin+"/"+String(p||"").replace(/^\/+/,"");}},
    sendMessage:function(a,b,c,d){{
      var cb=typeof d==="function"?d:(typeof c==="function"?c:(typeof b==="function"?b:null));
      if(cb)setTimeout(function(){{try{{cb({{}});}}catch(_){{}}}},0);
      return Promise.resolve({{}});
    }},
    connect:function(info){{
      var p={{name:(info&&info.name)||"",postMessage:function(){{}},disconnect:function(){{}},onMessage:mkEvt(),onDisconnect:mkEvt()}};
      return p;
    }},
    onMessage:rtOnMsg,
    onConnect:rtOnConn,
    onInstalled:mkEvt(),
    onStartup:mkEvt(),
    getPlatformInfo:function(cb){{var info={{os:"win",arch:"x86-64"}};if(typeof cb==="function")cb(info);return Promise.resolve(info);}},
    openOptionsPage:function(cb){{
      var opt=(MANIFEST&&MANIFEST.options_page)||(MANIFEST&&MANIFEST.options_ui&&MANIFEST.options_ui.page)||"";
      if(opt)location.href=location.origin+"/"+opt.replace(/^\/+/,"")+location.search;
      if(typeof cb==="function")cb();
      return Promise.resolve();
    }}
  }},
  i18n:{{
    getMessage:getMsg,
    getUILanguage:function(){{return "en-US";}},
    getAcceptLanguages:function(cb){{var a=["en-US","en"];if(typeof cb==="function")cb(a);return Promise.resolve(a);}}
  }},
  storage:{{
    local:mkArea("local"),
    sync:mkArea("sync"),
    session:mkArea("session"),
    managed:mkArea("managed"),
    onChanged:stOnCh
  }},
  tabs:{{
    query:function(q,cb){{var res=[activeTab];if(typeof cb==="function")setTimeout(function(){{try{{cb(res);}}catch(_){{}}}},0);return Promise.resolve(res);}},
    get:function(id,cb){{if(typeof cb==="function")cb(activeTab);return Promise.resolve(activeTab);}},
    getCurrent:function(cb){{if(typeof cb==="function")cb(activeTab);return Promise.resolve(activeTab);}},
    create:function(props,cb){{if(props&&props.url)openUrl(props.url);if(typeof cb==="function")cb(activeTab);return Promise.resolve(activeTab);}},
    update:function(id,props,cb){{var p=typeof id==="object"?id:props;if(p&&p.url)openUrl(p.url);if(typeof cb==="function")cb(activeTab);return Promise.resolve(activeTab);}},
    sendMessage:function(id,msg,opts,cb){{var f=typeof cb==="function"?cb:(typeof opts==="function"?opts:null);if(f)setTimeout(function(){{try{{f({{}});}}catch(_){{}}}},0);return Promise.resolve({{}});}},
    reload:function(id,opts,cb){{if(typeof cb==="function")cb();return Promise.resolve();}},
    onUpdated:mkEvt(),onActivated:mkEvt(),onRemoved:mkEvt(),onCreated:mkEvt()
  }},
  windows:{{
    getCurrent:function(opts,cb){{var f=typeof opts==="function"?opts:cb;var w={{id:1,focused:true,type:"normal",tabs:[activeTab]}};if(typeof f==="function")f(w);return Promise.resolve(w);}},
    getLastFocused:function(opts,cb){{var f=typeof opts==="function"?opts:cb;var w={{id:1,focused:true,type:"normal",tabs:[activeTab]}};if(typeof f==="function")f(w);return Promise.resolve(w);}},
    getAll:function(opts,cb){{var f=typeof opts==="function"?opts:cb;var w=[{{id:1,focused:true,type:"normal",tabs:[activeTab]}}];if(typeof f==="function")f(w);return Promise.resolve(w);}},
    create:function(props,cb){{if(props&&props.url)openUrl(props.url);if(typeof cb==="function")cb({{id:2}});return Promise.resolve({{id:2}});}}
  }},
  permissions:{{
    contains:function(p,cb){{if(typeof cb==="function")cb(true);return Promise.resolve(true);}},
    request:function(p,cb){{if(typeof cb==="function")cb(true);return Promise.resolve(true);}},
    getAll:function(cb){{var r={{permissions:[],origins:["<all_urls>"]}};if(typeof cb==="function")cb(r);return Promise.resolve(r);}},
    onAdded:mkEvt(),onRemoved:mkEvt()
  }},
  action:{{setIcon:function(){{return Promise.resolve();}},setBadgeText:function(){{return Promise.resolve();}},setBadgeBackgroundColor:function(){{return Promise.resolve();}},setTitle:function(){{return Promise.resolve();}},onClicked:mkEvt()}},
  browserAction:{{setIcon:function(){{return Promise.resolve();}},setBadgeText:function(){{return Promise.resolve();}},setBadgeBackgroundColor:function(){{return Promise.resolve();}},setTitle:function(){{return Promise.resolve();}},onClicked:mkEvt()}},
  extension:{{getURL:function(p){{return location.origin+"/"+String(p||"").replace(/^\/+/,"");}},getBackgroundPage:function(){{return window;}},isAllowedIncognitoAccess:function(cb){{if(typeof cb==="function")cb(true);return Promise.resolve(true);}},inIncognitoContext:false}},
  alarms:{{create:function(){{}},clear:function(){{return Promise.resolve(true);}},getAll:function(cb){{if(cb)cb([]);return Promise.resolve([]);}},onAlarm:mkEvt()}},
  contextMenus:{{create:function(){{}},removeAll:function(cb){{if(cb)cb();return Promise.resolve();}},onClicked:mkEvt()}},
  scripting:{{executeScript:function(){{return Promise.resolve([]);}},insertCSS:function(){{return Promise.resolve();}}}},
  webNavigation:{{onCommitted:mkEvt(),onCompleted:mkEvt(),onHistoryStateUpdated:mkEvt()}},
  notifications:{{create:function(){{return Promise.resolve("");}},clear:function(){{return Promise.resolve(true);}}}},
  commands:{{getAll:function(cb){{if(cb)cb([]);return Promise.resolve([]);}},onCommand:mkEvt()}},
  management:{{getSelf:function(cb){{var s={{id:EXT_ID,name:(MANIFEST&&MANIFEST.name)||EXT_ID,version:(MANIFEST&&MANIFEST.version)||"1.0",enabled:true,type:"extension"}};if(cb)cb(s);return Promise.resolve(s);}}}}
}};
window.chrome=Object.assign(window.chrome||{{}},api);
window.browser=Object.assign(window.browser||{{}},api);
window.addEventListener("DOMContentLoaded",function(){{
  document.addEventListener("click",function(e){{
    var a=e.target&&e.target.closest?e.target.closest("a[href]"):null;
    if(a&&a.href&&/^https?:\/\//i.test(a.href)&&a.origin!==location.origin){{e.preventDefault();openUrl(a.href);}}
  }},true);
  setTimeout(function(){{
    var txt=(document.body&&document.body.innerText||"").trim();
    var hasInputs=document.querySelectorAll("button,input,select,a,canvas,svg").length;
    if(txt.length===0&&hasInputs<2){{
      var rawN=(MANIFEST&&MANIFEST.name)||EXT_ID;
      var mMatch=rawN.match(/^__MSG_(.+)__$/);
      var dName=mMatch?getMsg(mMatch[1]):rawN;
      var rawD=(MANIFEST&&MANIFEST.description)||"";
      var dMatch=rawD.match(/^__MSG_(.+)__$/);
      var dDesc=dMatch?getMsg(dMatch[1]):rawD;
      var ver=(MANIFEST&&MANIFEST.version)||"1.0";
      var opt=(MANIFEST&&MANIFEST.options_page)||(MANIFEST&&MANIFEST.options_ui&&MANIFEST.options_ui.page)||"";
      var home=(MANIFEST&&MANIFEST.homepage_url)||"";
      document.body.style.cssText="margin:0;padding:20px;background:#151822;color:#eef0f6;font-family:-apple-system,Segoe UI,sans-serif;";
      var h='<div style="display:flex;flex-direction:column;gap:12px;">'
        +'<div style="display:flex;align-items:center;justify-content:space-between;gap:8px;">'
        +'<div style="font-size:15px;font-weight:700;color:#fff;">'+dName.replace(/</g,"&lt;")+'</div>'
        +'<span style="font-size:11px;padding:3px 8px;border-radius:99px;background:rgba(52,211,153,0.16);color:#6ee7b7;border:1px solid rgba(52,211,153,0.35);">Active · v'+ver.replace(/</g,"&lt;")+'</span></div>'
        +(dDesc?'<div style="font-size:12.5px;line-height:1.5;color:#a1a8bc;">'+dDesc.replace(/</g,"&lt;")+'</div>':'')
        +'<div style="font-size:11.5px;color:#8e95aa;background:rgba(255,255,255,0.04);border:1px solid rgba(255,255,255,0.08);border-radius:10px;padding:10px 12px;">Content scripts are active automatically on matching websites.</div>'
        +'<div style="display:flex;flex-wrap:wrap;gap:8px;margin-top:4px;">'
        +(opt?'<button id="__st_opt_btn" style="flex:1;padding:9px 12px;border-radius:10px;border:1px solid rgba(139,92,246,0.5);background:rgba(139,92,246,0.22);color:#fff;font-size:12.5px;font-weight:600;cursor:pointer;">Open Options</button>':'')
        +(home?'<button id="__st_home_btn" style="flex:1;padding:9px 12px;border-radius:10px;border:1px solid rgba(255,255,255,0.14);background:rgba(255,255,255,0.06);color:#e5e7eb;font-size:12.5px;font-weight:600;cursor:pointer;">Extension Website</button>':'')
        +'</div></div>';
      document.body.innerHTML=h;
      var ob=document.getElementById("__st_opt_btn");
      if(ob)ob.onclick=function(){{location.href=location.origin+"/"+opt.replace(/^\/+/,"")+location.search;}};
      var hb=document.getElementById("__st_home_btn");
      if(hb)hb.onclick=function(){{openUrl(home);}};
    }}
  }},1100);
}});
}})();</script>"#
                        );
                        let injected = if let Some(pos) = html_str.to_ascii_lowercase().find("<head>") {
                            let idx = pos + 6;
                            format!("{}{}{}", &html_str[..idx], shim, &html_str[idx..])
                        } else if let Some(pos) = html_str.to_ascii_lowercase().find("<head ") {
                            if let Some(gt) = html_str[pos..].find('>') {
                                let idx = pos + gt + 1;
                                format!("{}{}{}", &html_str[..idx], shim, &html_str[idx..])
                            } else {
                                format!("{shim}{html_str}")
                            }
                        } else {
                            format!("{shim}{html_str}")
                        };
                        injected.into_bytes()
                    } else {
                        bytes
                    };
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
                        out_bytes.len()
                    );
                    let _ = stream.write_all(hdr.as_bytes());
                    let _ = stream.write_all(&out_bytes);
                } else {
                    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nNot Found");
                }
            });
        }
    });
    Some(port)
}

fn default_true_ipc() -> bool {
    true
}

fn is_chrome_ext_id_token(tok: &str) -> bool {
    tok.len() == 32 && tok.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

fn extract_chrome_ext_id(url: &str, filename: &str) -> Option<String> {
    for tok in filename.split(|c: char| !c.is_ascii_alphanumeric()) {
        let low = tok.to_ascii_lowercase();
        if is_chrome_ext_id_token(&low) {
            return Some(low);
        }
    }
    let normalized = url
        .replace("%3D", "=")
        .replace("%3d", "=")
        .replace("%26", "&");
    for tok in normalized.split(|c: char| !c.is_ascii_alphanumeric()) {
        let low = tok.to_ascii_lowercase();
        if is_chrome_ext_id_token(&low) {
            return Some(low);
        }
    }
    None
}

fn build_crx_download_url(ext_id: &str) -> String {
    format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&os=win&arch=x64&os_arch=x86_64&nacl_arch=x86-64&prod=chromecrx&prodchannel=unknown&prodversion=147.0.7727.55&acceptformat=crx2,crx3&x=id%3D{ext_id}%26installsource%3Dondemand%26uc"
    )
}

fn download_url_robust(url: &str, out_path: &std::path::Path, min_bytes: u64) -> bool {
    const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.7727.55 Safari/537.36";
    if let Some(parent) = out_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::remove_file(out_path);

    if !(url.starts_with("http://") || url.starts_with("https://"))
        || url.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return false;
    }
    let mut curl_cmd = std::process::Command::new("curl");
    curl_cmd
        .args(["-L", "-s", "-S", "--fail", "--max-redirs", "10", "-A", CHROME_UA, "-o"])
        .arg(out_path)
        .arg("--")
        .arg(url);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        curl_cmd.creation_flags(0x08000000);
    }
    let curl_ok = curl_cmd
        .status()
        .map(|s| s.success() && out_path.metadata().map(|m| m.len() >= min_bytes).unwrap_or(false))
        .unwrap_or(false);
    if curl_ok {
        return true;
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::fs::remove_file(out_path);
        let url_esc = url.replace("'", "''");
        let out_esc = out_path.to_string_lossy().replace("'", "''");
        let ps_script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12;              Invoke-WebRequest -Uri '{url_esc}' -OutFile '{out_esc}' -UseBasicParsing -MaximumRedirection 10              -Headers @{{'User-Agent'='{CHROME_UA}'}}"
        );
        let mut ps_cmd = std::process::Command::new("powershell");
        ps_cmd
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
            .creation_flags(0x08000000);
        let ps_ok = ps_cmd
            .status()
            .map(|s| s.success() && out_path.metadata().map(|m| m.len() >= min_bytes).unwrap_or(false))
            .unwrap_or(false);
        if ps_ok {
            return true;
        }
    }

    let _ = std::fs::remove_file(out_path);
    false
}

fn probe_remote_content_length(url: &str) -> u64 {
    if !(url.starts_with("http://") || url.starts_with("https://"))
        || url.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return 0;
    }
    const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.7727.55 Safari/537.36";
    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-s", "-I", "-L", "--max-time", "6", "--max-redirs", "6", "-A", CHROME_UA, "--", url]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let Ok(out) = cmd.output() else { return 0; };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut len: u64 = 0;
    for line in text.lines() {
        let low = line.trim().to_ascii_lowercase();
        if let Some(rest) = low.strip_prefix("content-length:") {
            if let Ok(v) = rest.trim().parse::<u64>() {
                if v > 0 {
                    len = v;
                }
            }
        }
    }
    len
}

fn spawn_download_monitor(
    url: String,
    path: String,
    method: String,
    proxy: EventLoopProxy<AppEvent>,
    stop_flag: Arc<std::sync::atomic::AtomicBool>,
) {
    std::thread::spawn(move || {
        let total_bytes = probe_remote_content_length(&url);
        let p_main = std::path::PathBuf::from(&path);
        let p_cr = std::path::PathBuf::from(format!("{path}.crdownload"));
        let p_part = std::path::PathBuf::from(format!("{path}.part"));
        let mut last_bytes: u64 = 0;
        let mut last_t = Instant::now();
        let mut ewma_bps: u64 = 0;

        for _ in 0..4000 {
            if stop_flag.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(450));
            if stop_flag.load(Ordering::Relaxed) {
                break;
            }
            let sz_main = std::fs::metadata(&p_main).map(|m| m.len()).unwrap_or(0);
            let sz_cr = std::fs::metadata(&p_cr).map(|m| m.len()).unwrap_or(0);
            let sz_part = std::fs::metadata(&p_part).map(|m| m.len()).unwrap_or(0);
            let cur_bytes = sz_main.max(sz_cr).max(sz_part);
            let now = Instant::now();
            let dt = now.duration_since(last_t).as_secs_f64().max(0.1);
            if cur_bytes >= last_bytes {
                let delta = cur_bytes - last_bytes;
                let inst_bps = (delta as f64 / dt) as u64;
                ewma_bps = if ewma_bps == 0 {
                    inst_bps
                } else {
                    (ewma_bps * 6 + inst_bps * 4) / 10
                };
            }
            last_bytes = cur_bytes;
            last_t = now;

            let eff_total = if total_bytes >= cur_bytes { total_bytes } else { 0 };
            let remaining = eff_total.saturating_sub(cur_bytes);
            let eta_secs = if eff_total > cur_bytes && ewma_bps > 0 {
                remaining / ewma_bps
            } else {
                0
            };

            let _ = proxy.send_event(AppEvent::DownloadProgress {
                url: url.clone(),
                downloaded_bytes: cur_bytes,
                total_bytes: eff_total,
                speed_bps: ewma_bps,
                eta_secs,
                method: method.clone(),
            });
        }
    });
}


#[cfg(target_os = "windows")]
fn b64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if i + 1 < bytes.len() {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < bytes.len() {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

#[cfg(target_os = "windows")]
fn capture_native_tab_preview(tab_id: u64, wv: &WebView, proxy: &EventLoopProxy<AppEvent>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG;
    use webview2_com::CapturePreviewCompletedHandler;
    use windows::Win32::System::Com::STREAM_SEEK_SET;
    use windows::Win32::UI::Shell::SHCreateMemStream;
    use wry::WebViewExtWindows;

    let ctrl = wv.controller();
    let core = match unsafe { ctrl.CoreWebView2() } {
        Ok(c) => c,
        Err(_) => return,
    };
    let stream = match unsafe { SHCreateMemStream(None) } {
        Some(s) => s,
        None => return,
    };
    let out_stream = stream.clone();
    let px = proxy.clone();
    let handler = CapturePreviewCompletedHandler::create(Box::new(move |res| {
        if res.is_ok() {
            let mut buf: Vec<u8> = Vec::with_capacity(65536);
            unsafe {
                if out_stream.Seek(0, STREAM_SEEK_SET, None).is_ok() {
                    let mut chunk = [0u8; 16384];
                    loop {
                        let mut read_n: u32 = 0;
                        let hr = out_stream.Read(
                            chunk.as_mut_ptr() as *mut core::ffi::c_void,
                            chunk.len() as u32,
                            Some(&mut read_n),
                        );
                        if hr.is_err() || read_n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..read_n as usize]);
                        if buf.len() > 1_600_000 {
                            break;
                        }
                    }
                }
            }
            if !buf.is_empty() {
                let data_url = format!("data:image/jpeg;base64,{}", b64_encode(&buf));
                let _ = px.send_event(AppEvent::TabPreview {
                    tab_id,
                    preview: data_url,
                    preview_img: String::new(),
                    title: String::new(),
                    native: true,
                });
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &handler);
    }
}

#[cfg(not(target_os = "windows"))]
fn capture_native_tab_preview(_tab_id: u64, _wv: &WebView, _proxy: &EventLoopProxy<AppEvent>) {}

fn is_chromium_ext_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

fn resolve_extension_native_id(ex: &ExtensionItem) -> Option<String> {
    if is_chromium_ext_id(&ex.native_id) {
        return Some(ex.native_id.to_ascii_lowercase());
    }
    if is_chromium_ext_id(&ex.source_id) {
        return Some(ex.source_id.to_ascii_lowercase());
    }
    let dir_leaf = std::path::Path::new(&ex.install_dir)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    if is_chromium_ext_id(dir_leaf) {
        return Some(dir_leaf.to_ascii_lowercase());
    }
    if is_chromium_ext_id(&ex.id) {
        return Some(ex.id.to_ascii_lowercase());
    }
    if let Some(stripped) = ex.id.strip_prefix("ext-") {
        if is_chromium_ext_id(stripped) {
            return Some(stripped.to_ascii_lowercase());
        }
    }
    None
}

fn clean_and_verify_ext_rel_path(install_dir: &str, raw_path: &str) -> Option<String> {
    if install_dir.is_empty() || raw_path.trim().is_empty() {
        return None;
    }
    let normalized = raw_path.trim().replace('\\', "/");
    let mut s = normalized.as_str();
    loop {
        if let Some(rest) = s.strip_prefix("./") {
            s = rest;
        } else if let Some(rest) = s.strip_prefix('/') {
            s = rest;
        } else {
            break;
        }
    }
    if s.is_empty() {
        return None;
    }
    let file_part = s.split(&['?', '#'][..]).next().unwrap_or("").trim();
    if file_part.is_empty() {
        return None;
    }
    if std::path::Path::new(install_dir).join(file_part).is_file() {
        Some(s.to_string())
    } else {
        None
    }
}

fn find_fallback_ext_html(install_dir: &str, prefer_options: bool) -> Option<String> {
    if install_dir.is_empty() {
        return None;
    }
    let candidates: &[&str] = if prefer_options {
        &[
            "options.html", "pages/options.html", "options/options.html", "options/index.html",
            "html/options.html", "dist/options.html", "ui/options.html", "settings.html",
            "popup.html", "pages/popup.html", "popup/popup.html", "popup/index.html",
        ]
    } else {
        &[
            "popup.html", "pages/popup.html", "popup/popup.html", "popup/index.html",
            "html/popup.html", "dist/popup.html", "ui/popup.html", "action/popup.html",
            "sidepanel.html", "pages/sidepanel.html", "options.html", "pages/options.html",
        ]
    };
    let root = std::path::Path::new(install_dir);
    for c in candidates {
        if root.join(c).is_file() {
            return Some((*c).to_string());
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn wv2_profile7(wv: &WebView) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile7> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Profile7, ICoreWebView2_13};
    use windows::core::Interface;
    use wry::WebViewExtWindows;

    let ctrl = wv.controller();
    let core = unsafe { ctrl.CoreWebView2() }.ok()?;
    let core13: ICoreWebView2_13 = core.cast().ok()?;
    let profile = unsafe { core13.Profile() }.ok()?;
    profile.cast::<ICoreWebView2Profile7>().ok()
}

#[cfg(target_os = "windows")]
fn wv2_add_extension(wv: &WebView, install_dir: &str, proxy: &EventLoopProxy<AppEvent>) {
    use webview2_com::{ProfileAddBrowserExtensionCompletedHandler, take_pwstr};
    use windows::core::{PCWSTR, PWSTR};

    if install_dir.is_empty() || !std::path::Path::new(install_dir).join("manifest.json").exists() {
        return;
    }
    mods::sanitize_unpacked_extension_dir(std::path::Path::new(install_dir));
    let Some(profile7) = wv2_profile7(wv) else { return; };
    let wide: Vec<u16> = install_dir.encode_utf16().chain(std::iter::once(0)).collect();
    let px = proxy.clone();
    let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |res, ext| {
        if res.is_ok() {
            if let Some(ext) = ext {
                let mut id_p = PWSTR::null();
                let mut name_p = PWSTR::null();
                let ext_id = unsafe {
                    if ext.Id(&mut id_p).is_ok() { take_pwstr(id_p) } else { String::new() }
                };
                let ext_name = unsafe {
                    if ext.Name(&mut name_p).is_ok() { take_pwstr(name_p) } else { String::new() }
                };
                if !ext_id.is_empty() {
                    let _ = px.send_event(AppEvent::NativeExtensionsSynced {
                        entries: vec![(ext_id, ext_name)],
                    });
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = profile7.AddBrowserExtension(PCWSTR(wide.as_ptr()), &handler);
    }
}

#[cfg(not(target_os = "windows"))]
fn wv2_add_extension(_wv: &WebView, _install_dir: &str, _proxy: &EventLoopProxy<AppEvent>) {}

#[cfg(target_os = "windows")]
fn wv2_add_extension_and_open(
    wv: &WebView,
    install_dir: &str,
    display_name: &str,
    rel_path: &str,
    open_in_tab: bool,
    fallback_url: Option<String>,
    proxy: &EventLoopProxy<AppEvent>,
) {
    use webview2_com::{ProfileAddBrowserExtensionCompletedHandler, take_pwstr};
    use windows::core::{PCWSTR, PWSTR};

    if install_dir.is_empty() || !std::path::Path::new(install_dir).join("manifest.json").exists() {
        if let Some(fb) = fallback_url {
            let _ = proxy.send_event(AppEvent::NewTab { url: fb, private: false });
        }
        return;
    }
    mods::sanitize_unpacked_extension_dir(std::path::Path::new(install_dir));
    mods::ensure_extension_popup_accessible(std::path::Path::new(install_dir));
    let Some(profile7) = wv2_profile7(wv) else {
        if let Some(fb) = fallback_url {
            let _ = proxy.send_event(AppEvent::NewTab { url: fb, private: false });
        }
        return;
    };
    use webview2_com::ProfileGetBrowserExtensionsCompletedHandler;
    let clean_rel = clean_and_verify_ext_rel_path(install_dir, rel_path).unwrap_or_else(|| rel_path.replace("\\", "/").trim_start_matches("./").trim_start_matches('/').to_string());
    let manifest_name = std::fs::read_to_string(std::path::Path::new(install_dir).join("manifest.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("name").and_then(|n| n.as_str()).map(|s| s.to_ascii_lowercase()))
        .unwrap_or_default();
    let dir_leaf = std::path::Path::new(install_dir)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let disp_low = display_name.trim().to_ascii_lowercase();
    let disp_short = disp_low.split([':', '-', '—', '|']).next().unwrap_or("").trim().to_string();
    let wide: Vec<u16> = install_dir.encode_utf16().chain(std::iter::once(0)).collect();
    let px = proxy.clone();
    let px_sync_err = proxy.clone();
    let fb_sync_err = fallback_url.clone();
    let profile_fallback = profile7.clone();
    let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |res, ext| {
        let mut opened = false;
        if res.is_ok() {
            if let Some(ext) = ext {
                let mut id_p = PWSTR::null();
                let mut name_p = PWSTR::null();
                let ext_id = unsafe {
                    if ext.Id(&mut id_p).is_ok() { take_pwstr(id_p) } else { String::new() }
                };
                let ext_name = unsafe {
                    if ext.Name(&mut name_p).is_ok() { take_pwstr(name_p) } else { String::new() }
                };
                if !ext_id.is_empty() {
                    let _ = px.send_event(AppEvent::NativeExtensionsSynced {
                        entries: vec![(ext_id.clone(), ext_name)],
                    });
                    if !clean_rel.is_empty() {
                        let url = format!("chrome-extension://{ext_id}/{clean_rel}");
                        if open_in_tab {
                            let _ = px.send_event(AppEvent::NewTab { url, private: false });
                        } else {
                            let _ = px.send_event(AppEvent::OpenGlance { url });
                        }
                        opened = true;
                    }
                }
            }
        }
        if !opened {
            // Extension may already be loaded in WebView2 under a live ID -> query GetBrowserExtensions before falling back
            let px2 = px.clone();
            let rel2 = clean_rel.clone();
            let fb2 = fallback_url.clone();
            let get_cb = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |gres, list| {
                let mut found_id = String::new();
                let mut entries: Vec<(String, String)> = Vec::new();
                if gres.is_ok() {
                    if let Some(list) = list {
                        let mut count: u32 = 0;
                        if unsafe { list.Count(&mut count) }.is_ok() {
                            for i in 0..count {
                                if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                                    let mut id_p = PWSTR::null();
                                    let mut name_p = PWSTR::null();
                                    let eid = unsafe { if ext.Id(&mut id_p).is_ok() { take_pwstr(id_p) } else { String::new() } };
                                    let enm = unsafe { if ext.Name(&mut name_p).is_ok() { take_pwstr(name_p) } else { String::new() } };
                                    if !eid.is_empty() {
                                        let low_eid = eid.to_ascii_lowercase();
                                        let low_enm = enm.to_ascii_lowercase();
                                        if found_id.is_empty() && (
                                            low_eid == dir_leaf
                                                || (!manifest_name.is_empty() && !manifest_name.starts_with("__msg_") && (low_enm == manifest_name || low_enm.contains(&manifest_name) || manifest_name.contains(&low_enm)))
                                                || (!disp_low.is_empty() && (low_enm == disp_low || low_enm.contains(&disp_low) || disp_low.contains(&low_enm)))
                                                || (disp_short.len() >= 4 && (low_enm.contains(&disp_short) || disp_short.contains(&low_enm)))
                                        ) {
                                            found_id = low_eid;
                                        }
                                        entries.push((eid, enm));
                                    }
                                }
                            }
                        }
                    }
                }
                if !entries.is_empty() {
                    let _ = px2.send_event(AppEvent::NativeExtensionsSynced { entries });
                }
                if !found_id.is_empty() && !rel2.is_empty() {
                    let url = format!("chrome-extension://{found_id}/{rel2}");
                    if open_in_tab {
                        let _ = px2.send_event(AppEvent::NewTab { url, private: false });
                    } else {
                        let _ = px2.send_event(AppEvent::OpenGlance { url });
                    }
                } else if let Some(fb) = fb2 {
                    if open_in_tab || fb.starts_with("http://") || fb.starts_with("https://") {
                        if !open_in_tab && fb.starts_with("http://127.0.0.1:") {
                            let _ = px2.send_event(AppEvent::OpenGlance { url: fb });
                        } else {
                            let _ = px2.send_event(AppEvent::NewTab { url: fb, private: false });
                        }
                    } else {
                        let _ = px2.send_event(AppEvent::OpenGlance { url: fb });
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = profile_fallback.GetBrowserExtensions(&get_cb);
            }
        }
        Ok(())
    }));
    unsafe {
        if profile7.AddBrowserExtension(PCWSTR(wide.as_ptr()), &handler).is_err() {
            if let Some(fb) = fb_sync_err {
                if open_in_tab {
                    let _ = px_sync_err.send_event(AppEvent::NewTab { url: fb, private: false });
                } else {
                    let _ = px_sync_err.send_event(AppEvent::OpenGlance { url: fb });
                }
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn wv2_add_extension_and_open(
    _wv: &WebView,
    _install_dir: &str,
    _display_name: &str,
    _rel_path: &str,
    open_in_tab: bool,
    fallback_url: Option<String>,
    proxy: &EventLoopProxy<AppEvent>,
) {
    if let Some(fb) = fallback_url {
        if open_in_tab {
            let _ = proxy.send_event(AppEvent::NewTab { url: fb, private: false });
        } else {
            let _ = proxy.send_event(AppEvent::OpenGlance { url: fb });
        }
    }
}

#[cfg(target_os = "windows")]
fn wv2_sync_all_extensions(wv: &WebView, exts: &[ExtensionItem], proxy: &EventLoopProxy<AppEvent>) {
    use webview2_com::{
        BrowserExtensionEnableCompletedHandler,
        ProfileAddBrowserExtensionCompletedHandler,
        ProfileGetBrowserExtensionsCompletedHandler,
        take_pwstr,
    };
    use windows::core::{PCWSTR, PWSTR};

    let Some(profile7) = wv2_profile7(wv) else { return; };
    let profile_for_cb = profile7.clone();
    let disk_exts: Vec<(String, String, String, String, bool)> = exts
        .iter()
        .filter(|e| e.id != "ext-statra-origin" && !e.install_dir.is_empty())
        .map(|e| (
            e.native_id.to_ascii_lowercase(),
            e.source_id.to_ascii_lowercase(),
            e.name.clone(),
            e.install_dir.clone(),
            e.enabled,
        ))
        .collect();
    let px = proxy.clone();
    let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |res, list| {
        if res.is_ok() {
            let mut entries: Vec<(String, String)> = Vec::new();
            let mut loaded_ids: Vec<String> = Vec::new();
            let mut loaded_names: Vec<String> = Vec::new();
            if let Some(list) = list {
                let mut count: u32 = 0;
                if unsafe { list.Count(&mut count) }.is_ok() {
                    for i in 0..count {
                        if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                            let mut id_p = PWSTR::null();
                            let mut name_p = PWSTR::null();
                            let ext_id = unsafe {
                                if ext.Id(&mut id_p).is_ok() { take_pwstr(id_p) } else { String::new() }
                            };
                            let ext_name = unsafe {
                                if ext.Name(&mut name_p).is_ok() { take_pwstr(name_p) } else { String::new() }
                            };
                            if !ext_id.is_empty() {
                                let low_id = ext_id.to_ascii_lowercase();
                                let low_name = ext_name.to_ascii_lowercase();
                                // Sync enabled state from Statra storage
                                if let Some((_, _, _, _, want_enabled)) = disk_exts.iter().find(|(nid, sid, nm, _, _)| {
                                    (!nid.is_empty() && *nid == low_id)
                                        || (!sid.is_empty() && *sid == low_id)
                                        || (!low_name.is_empty() && nm.eq_ignore_ascii_case(&ext_name))
                                }) {
                                    let en_cb = BrowserExtensionEnableCompletedHandler::create(Box::new(move |_| Ok(())));
                                    unsafe { let _ = ext.Enable(*want_enabled, &en_cb); }
                                }
                                loaded_ids.push(low_id);
                                loaded_names.push(low_name);
                                entries.push((ext_id, ext_name));
                            }
                        }
                    }
                }
            }
            if !entries.is_empty() {
                let _ = px.send_event(AppEvent::NativeExtensionsSynced { entries });
            }
            // Hot-load any enabled disk extension not yet registered in this WebView2 profile
            for (nid, sid, nm, install_dir, want_enabled) in &disk_exts {
                if !*want_enabled { continue; }
                if !std::path::Path::new(install_dir).join("manifest.json").exists() { continue; }
                let low_nm = nm.to_ascii_lowercase();
                let already_loaded = (!nid.is_empty() && loaded_ids.iter().any(|x| x == nid))
                    || (!sid.is_empty() && loaded_ids.iter().any(|x| x == sid))
                    || (!low_nm.is_empty() && loaded_names.iter().any(|x| x == &low_nm));
                if !already_loaded {
                    mods::sanitize_unpacked_extension_dir(std::path::Path::new(install_dir));
                    let wide: Vec<u16> = install_dir.encode_utf16().chain(std::iter::once(0)).collect();
                    let px_add = px.clone();
                    let add_cb = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |ares, aext| {
                        if ares.is_ok() {
                            if let Some(aext) = aext {
                                let mut id_p = PWSTR::null();
                                let mut name_p = PWSTR::null();
                                let ext_id = unsafe {
                                    if aext.Id(&mut id_p).is_ok() { take_pwstr(id_p) } else { String::new() }
                                };
                                let ext_name = unsafe {
                                    if aext.Name(&mut name_p).is_ok() { take_pwstr(name_p) } else { String::new() }
                                };
                                if !ext_id.is_empty() {
                                    let _ = px_add.send_event(AppEvent::NativeExtensionsSynced {
                                        entries: vec![(ext_id, ext_name)],
                                    });
                                }
                            }
                        }
                        Ok(())
                    }));
                    unsafe {
                        let _ = profile_for_cb.AddBrowserExtension(PCWSTR(wide.as_ptr()), &add_cb);
                    }
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = profile7.GetBrowserExtensions(&handler);
    }
}

#[cfg(not(target_os = "windows"))]
fn wv2_sync_all_extensions(_wv: &WebView, _exts: &[ExtensionItem], _proxy: &EventLoopProxy<AppEvent>) {}

#[cfg(target_os = "windows")]
fn wv2_set_extension_enabled(wv: &WebView, native_id: &str, source_id: &str, name: &str, enabled: bool) {
    use webview2_com::{
        BrowserExtensionEnableCompletedHandler,
        ProfileGetBrowserExtensionsCompletedHandler,
        take_pwstr,
    };
    use windows::core::PWSTR;

    let Some(profile7) = wv2_profile7(wv) else { return; };
    let nid = native_id.to_ascii_lowercase();
    let sid = source_id.to_ascii_lowercase();
    let nm = name.to_ascii_lowercase();
    let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |res, list| {
        if res.is_ok() {
            if let Some(list) = list {
                let mut count: u32 = 0;
                if unsafe { list.Count(&mut count) }.is_ok() {
                    for i in 0..count {
                        if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                            let mut id_p = PWSTR::null();
                            let mut name_p = PWSTR::null();
                            let ext_id = unsafe {
                                if ext.Id(&mut id_p).is_ok() { take_pwstr(id_p).to_ascii_lowercase() } else { String::new() }
                            };
                            let ext_name = unsafe {
                                if ext.Name(&mut name_p).is_ok() { take_pwstr(name_p).to_ascii_lowercase() } else { String::new() }
                            };
                            let matched = (!nid.is_empty() && ext_id == nid)
                                || (!sid.is_empty() && ext_id == sid)
                                || (!nm.is_empty() && ext_name == nm);
                            if matched {
                                let cb = BrowserExtensionEnableCompletedHandler::create(Box::new(move |_| Ok(())));
                                unsafe { let _ = ext.Enable(enabled, &cb); }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = profile7.GetBrowserExtensions(&handler);
    }
}

#[cfg(not(target_os = "windows"))]
fn wv2_set_extension_enabled(_wv: &WebView, _native_id: &str, _source_id: &str, _name: &str, _enabled: bool) {}

#[cfg(target_os = "windows")]
fn wv2_remove_extension(wv: &WebView, native_id: &str, source_id: &str, name: &str) {
    use webview2_com::{
        BrowserExtensionRemoveCompletedHandler,
        ProfileGetBrowserExtensionsCompletedHandler,
        take_pwstr,
    };
    use windows::core::PWSTR;

    let Some(profile7) = wv2_profile7(wv) else { return; };
    let nid = native_id.to_ascii_lowercase();
    let sid = source_id.to_ascii_lowercase();
    let nm = name.to_ascii_lowercase();
    let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |res, list| {
        if res.is_ok() {
            if let Some(list) = list {
                let mut count: u32 = 0;
                if unsafe { list.Count(&mut count) }.is_ok() {
                    for i in 0..count {
                        if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                            let mut id_p = PWSTR::null();
                            let mut name_p = PWSTR::null();
                            let ext_id = unsafe {
                                if ext.Id(&mut id_p).is_ok() { take_pwstr(id_p).to_ascii_lowercase() } else { String::new() }
                            };
                            let ext_name = unsafe {
                                if ext.Name(&mut name_p).is_ok() { take_pwstr(name_p).to_ascii_lowercase() } else { String::new() }
                            };
                            let matched = (!nid.is_empty() && ext_id == nid)
                                || (!sid.is_empty() && ext_id == sid)
                                || (!nm.is_empty() && ext_name == nm);
                            if matched {
                                let cb = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_| Ok(())));
                                unsafe { let _ = ext.Remove(&cb); }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = profile7.GetBrowserExtensions(&handler);
    }
}

#[cfg(not(target_os = "windows"))]
fn wv2_remove_extension(_wv: &WebView, _native_id: &str, _source_id: &str, _name: &str) {}

#[cfg(target_os = "windows")]
fn wv2_purge_search_engine_cookies(wv: &WebView, url: &str) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
    use windows::core::{Interface, PCWSTR};
    use wry::WebViewExtWindows;

    let low = url.to_ascii_lowercase();
    let host = extract_host(&low);
    let path_is_google_search = host.contains("google.")
        && (low.contains("/search") || low.ends_with(".com") || low.ends_with(".com/") || low.ends_with(".co.in") || low.ends_with(".co.in/"));

    let (domain, cookie_names): (&str, &[&str]) = if path_is_google_search {
        (".google.com", &["NID", "AEC", "SOCS", "CONSENT", "DV", "OTZ", "SEARCH_SAMESITE", "UULE"])
    } else if host == "bing.com" || host.ends_with(".bing.com") {
        (".bing.com", &["MUID", "MUIDB", "SRCHUID", "SRCHUSR", "SRCHD", "SRCHHPGUSR", "_EDGE_S", "_EDGE_V", "_SS", "SUID", "USRLOC", "BCP", "ABDEF"])
    } else if host == "duckduckgo.com" || host.ends_with(".duckduckgo.com") {
        (".duckduckgo.com", &["ae", "ah", "ax", "s", "d"])
    } else if host == "search.brave.com" {
        ("search.brave.com", &["__cf_bm", "useLocation"])
    } else if host == "search.yahoo.com" || host.ends_with(".search.yahoo.com") {
        (".yahoo.com", &["B", "GUC", "A1", "A1S", "A3", "GUCS"])
    } else if host == "yandex.com" || host == "yandex.ru" || host.ends_with(".yandex.com") || host.ends_with(".yandex.ru") {
        (".yandex.com", &["yandexuid", "yp", "ys", "i", "bh"])
    } else if host == "baidu.com" || host.ends_with(".baidu.com") {
        (".baidu.com", &["BAIDUID", "BIDUPSID", "PSTM", "H_PS_PSSID"])
    } else {
        return;
    };

    let ctrl = wv.controller();
    let Ok(core) = (unsafe { ctrl.CoreWebView2() }) else { return; };
    let Ok(core2) = core.cast::<ICoreWebView2_2>() else { return; };
    let Ok(cm) = (unsafe { core2.CookieManager() }) else { return; };
    let dom_w: Vec<u16> = domain.encode_utf16().chain(std::iter::once(0)).collect();
    let path_w: Vec<u16> = "/".encode_utf16().chain(std::iter::once(0)).collect();
    for name in cookie_names {
        let name_w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = cm.DeleteCookiesWithDomainAndPath(
                PCWSTR(name_w.as_ptr()),
                PCWSTR(dom_w.as_ptr()),
                PCWSTR(path_w.as_ptr()),
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn wv2_purge_search_engine_cookies(_wv: &WebView, _url: &str) {}


fn detect_display_hz(window: &tao::window::Window) -> u32 {
    window
        .current_monitor()
        .and_then(|m| {
            let cur_sz = m.size();
            m.video_modes()
                .filter(|vm| vm.size() == cur_sz)
                .map(|vm| vm.refresh_rate() as u32)
                .max()
                .or_else(|| m.video_modes().map(|vm| vm.refresh_rate() as u32).max())
        })
        .unwrap_or(60)
        .clamp(30, 240)
}

fn effective_frame_dt(cached_display_hz: u32, target_fps: u32) -> (u32, Duration) {
    let fps = if target_fps == 0 {
        cached_display_hz.clamp(30, 240)
    } else {
        target_fps.clamp(30, 240)
    };
    let us = (1_000_000u64 / fps as u64).max(3500);
    (fps, Duration::from_micros(us))
}

fn sync_live_urls_into_state(state: &mut BrowserState, tab_views: &HashMap<u64, WebView>) {
    for t in &mut state.tabs {
        if t.unloaded || t.url.starts_with("statra://") || t.url.starts_with("zen://") {
            continue;
        }
        if let Some(wv) = tab_views.get(&t.id) {
            if let Ok(live) = wv.url() {
                if (live.starts_with("http://") || live.starts_with("https://") || live.starts_with("file://"))
                    && live != "about:blank"
                    && live != t.url
                {
                    t.url = live;
                }
            }
        }
    }
}

fn try_forward_to_running_instance(root: &Path, targets: &[(String, String)]) -> bool {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};
    let port_file = root.join("instance.port");
    let Ok(raw) = std::fs::read_to_string(&port_file) else {
        return false;
    };
    let mut parts = raw.lines();
    let Some(port) = parts.next().and_then(|s| s.trim().parse::<u16>().ok()) else {
        return false;
    };
    let Some(token) = parts.next().map(|s| s.trim()).filter(|s| !s.is_empty()) else {
        return false;
    };
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(280)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
    let mut payload = String::new();
    for (u, t) in targets {
        let safe_u = u.replace(['\r', '\n', '\t'], " ");
        let safe_t = t.replace(['\r', '\n', '\t'], " ");
        payload.push_str(&format!("{token}\t{safe_u}\t{safe_t}\n"));
    }
    if stream.write_all(payload.as_bytes()).is_err() {
        return false;
    }
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut resp = [0u8; 8];
    matches!(stream.read(&mut resp), Ok(n) if n >= 2 && &resp[..2] == b"OK")
}

fn start_single_instance_listener(root: std::path::PathBuf, proxy: tao::event_loop::EventLoopProxy<AppEvent>) {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else {
        return;
    };
    let Ok(local_addr) = listener.local_addr() else {
        return;
    };
    let token = format!("st-{}-{}", std::process::id(), chrono::Utc::now().timestamp_millis());
    let _ = std::fs::create_dir_all(&root);
    let _ = std::fs::write(root.join("instance.port"), format!("{}\n{token}\n", local_addr.port()));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
            let mut reader = BufReader::new(stream);
            let mut accepted = false;
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                let trimmed = line.trim_end_matches(['\r', '\n']);
                let mut cols = trimmed.splitn(3, '\t');
                if let (Some(tok), Some(url), Some(title)) = (cols.next(), cols.next(), cols.next()) {
                    if tok == token && !url.is_empty() {
                        accepted = true;
                        let _ = proxy.send_event(AppEvent::OpenExternalUrl {
                            url: url.to_string(),
                            title: title.to_string(),
                        });
                    }
                }
                line.clear();
            }
            if accepted {
                let mut w = reader.into_inner();
                let _ = w.write_all(b"OK");
            }
        }
    });
}

fn main() -> wry::Result<()> {
    updater::cleanup_old_binary();
    if std::env::args().any(|a| a == "--background-update") {
        let root = dirs::config_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("zen-rust-browser");
        let updates_dir = root.join("updates");
        updater::run_silent_auto_update(updates_dir, |_| {});
        return Ok(());
    }
    edge_ram::configure_engine_memory_flags();
    let incognito = std::env::args().any(|a| a == "--incognito");
    let force_new_window = std::env::args().any(|a| a == "--new-window");
    let startup_targets: Vec<(String, String)> = std::env::args()
        .skip(1)
        .filter(|a| !a.is_empty() && !a.starts_with('-'))
        .filter_map(|raw| {
            let trimmed = raw.trim().trim_matches('"');
            if trimmed.is_empty() {
                return None;
            }
            if trimmed.starts_with("http://")
                || trimmed.starts_with("https://")
                || trimmed.starts_with("file://")
                || trimmed.starts_with("statra://")
            {
                let norm = normalize_url(trimmed, "brave");
                let title = trimmed
                    .rsplit('/')
                    .find(|s| !s.is_empty())
                    .unwrap_or(trimmed)
                    .to_string();
                return Some((norm, title));
            }
            if let Some(file_url) = state::local_path_to_file_url(trimmed) {
                let target_url = if file_url.to_ascii_lowercase().ends_with(".pdf") {
                    format!("statra://pdf#{file_url}")
                } else {
                    file_url
                };
                let title = std::path::Path::new(trimmed)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Local File".to_string());
                return Some((target_url, title));
            }
            None
        })
        .collect();
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let win_title = if incognito { "statra-browser — INCOGNITO" } else { "statra-browser" };
    let window = std::rc::Rc::new(
        WindowBuilder::new()
            .with_title(win_title)
            .with_decorations(false)
            .with_window_icon(
                tao::window::Icon::from_rgba(
                    include_bytes!("../assets/statra-browser-icon.rgba").to_vec(),
                    32,
                    32,
                )
                .ok(),
            )
            .with_theme(Some(tao::window::Theme::Dark))
            .with_inner_size(LogicalSize::new(1320.0, 820.0))
            .build(&event_loop)
            .expect("failed to create main window"),
    );

    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        let main_hwnd_raw = window.hwnd() as isize;
        edge_ram::set_dark_window_brush(main_hwnd_raw);
        let hk_proxy = proxy.clone();
        std::thread::spawn(move || {
            let mut prev_w = false;
            let mut prev_t = false;
            let mut prev_l = false;
            let mut prev_tab = false;
            let mut prev_ctrl = false;
            loop {
                std::thread::sleep(Duration::from_millis(25));
                if !edge_ram::is_window_foreground(main_hwnd_raw) {
                    prev_w = false;
                    prev_t = false;
                    prev_l = false;
                    prev_tab = false;
                    prev_ctrl = false;
                    continue;
                }
                let ctrl = edge_ram::is_vk_down(0x11);
                let alt = edge_ram::is_vk_down(0x12);
                let shift = edge_ram::is_vk_down(0x10);
                let w = edge_ram::is_vk_down(0x57);
                let t = edge_ram::is_vk_down(0x54);
                let l = edge_ram::is_vk_down(0x4C);
                let tab = edge_ram::is_vk_down(0x09);

                if prev_ctrl && !ctrl && !alt {
                    let _ = hk_proxy.send_event(AppEvent::CommitSwitcher);
                }
                if ctrl && !alt {
                    if w && !prev_w && !shift {
                        let _ = hk_proxy.send_event(AppEvent::CloseActiveTab);
                    }
                    if t && !prev_t {
                        if shift {
                            let _ = hk_proxy.send_event(AppEvent::ReopenClosedTab);
                        } else {
                            let _ = hk_proxy.send_event(AppEvent::OpenSpotlight { new_tab: true });
                        }
                    }
                    if l && !prev_l && !shift {
                        let _ = hk_proxy.send_event(AppEvent::OpenSpotlight { new_tab: false });
                    }
                    if tab && !prev_tab {
                        let _ = hk_proxy.send_event(AppEvent::CycleSwitcher);
                    }
                }
                prev_w = w;
                prev_t = t;
                prev_l = l;
                prev_tab = tab;
                prev_ctrl = ctrl;
            }
        });
    }

    #[cfg(target_os = "linux")]
    let fixed = {
        use gtk::prelude::*;
        let provider = gtk::CssProvider::new();
        let _ = provider.load_from_data(b"* { background-color: #0e0e16; }");
        window.gtk_window().style_context().add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let vbox = window.default_vbox().expect("tao linux window missing default_vbox");
        vbox.style_context().add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let fixed = gtk::Fixed::new();
        fixed.style_context().add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        vbox.pack_start(&fixed, true, true, 0);
        fixed.show_all();
        let alloc_proxy = proxy.clone();
        let last_alloc = std::cell::Cell::new((0i32, 0i32));
        fixed.connect_size_allocate(move |_w, alloc| {
            let cur = (alloc.width(), alloc.height());
            if cur.0 > 100 && cur.1 > 100 && cur != last_alloc.get() {
                last_alloc.set(cur);
                let _ = alloc_proxy.send_event(AppEvent::Relayout);
            }
        });
        fixed
    };

    let mut storage = Storage::load(incognito);
    if !incognito && !force_new_window && !startup_targets.is_empty() {
        if try_forward_to_running_instance(&storage.root, &startup_targets) {
            return Ok(());
        }
    }
    if !incognito && !force_new_window {
        start_single_instance_listener(storage.root.clone(), proxy.clone());
    }
    {
        let mut ext_names_fixed = false;
        for ex in storage.data.extensions.iter_mut() {
            if ex.install_dir.is_empty() {
                continue;
            }
            let raw = ex.name.trim();
            let looks_like_slug = raw.is_empty()
                || raw.starts_with("__MSG_")
                || (raw.len() >= 32
                    && raw
                        .split('_')
                        .next()
                        .map(|p| p.len() == 32 && p.bytes().all(|b| (b'a'..=b'p').contains(&b)))
                        .unwrap_or(false));
            if looks_like_slug {
                let resolved = mods::resolve_extension_display_name(
                    std::path::Path::new(&ex.install_dir),
                    &ex.name,
                );
                if !resolved.is_empty() && resolved != ex.name {
                    ex.name = resolved;
                    ext_names_fixed = true;
                }
            }
        }
        if ext_names_fixed && !incognito {
            storage.save();
        }
    }
    if !incognito && !storage.data.default_migrated_v0751 {
        storage.data.tab_layout = "horizontal".into();
        storage.data.vivaldi.tab_position = "top".into();
        storage.data.vivaldi.default_tab_position = "top".into();
        storage.data.vivaldi.default_compact_mode = false;
        storage.data.default_migrated_v0751 = true;
        storage.save();
    }
    let shared_shortcuts: Arc<Mutex<Vec<ShortcutEntry>>> =
        Arc::new(Mutex::new(storage.data.shortcuts.clone()));

    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        let key_proxy = proxy.clone();
        let key_shortcuts = Arc::clone(&shared_shortcuts);
        window.gtk_window().connect_key_press_event(move |_win, ev| {
            if ev.is_modifier() {
                return gtk::glib::Propagation::Proceed;
            }
            let mods = ev.state();
            let ctrl = mods.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let alt = mods.contains(gtk::gdk::ModifierType::MOD1_MASK);
            let shift = mods.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let raw_name = ev.keyval().name().map(|s| s.to_string()).unwrap_or_default();
            let low_name = ev.keyval().to_lower().name().map(|s| s.to_string()).unwrap_or_default();

            let key_token: String = match raw_name.as_str() {
                "Tab" | "ISO_Left_Tab" => "Tab".into(),
                "Left" => "ArrowLeft".into(),
                "Right" => "ArrowRight".into(),
                "Up" => "ArrowUp".into(),
                "Down" => "ArrowDown".into(),
                "comma" => ",".into(),
                "period" => ".".into(),
                "equal" | "plus" | "KP_Add" => "=".into(),
                "minus" | "underscore" | "KP_Subtract" => "-".into(),
                "space" => "Space".into(),
                "Escape" => "Escape".into(),
                "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12" => raw_name.clone(),
                _ => {
                    if low_name.len() == 1 {
                        low_name.to_ascii_uppercase()
                    } else if let Some(ch) = ev.keyval().to_lower().to_unicode() {
                        if ch.is_ascii_alphanumeric() {
                            ch.to_ascii_uppercase().to_string()
                        } else {
                            ch.to_string()
                        }
                    } else {
                        raw_name.clone()
                    }
                }
            };

            if key_token == "F5" && !ctrl && !alt {
                let _ = key_proxy.send_event(AppEvent::Reload);
                return gtk::glib::Propagation::Stop;
            }
            if key_token == "F11" && !ctrl && !alt && !shift {
                let _ = key_proxy.send_event(AppEvent::ToggleFullscreen);
                return gtk::glib::Propagation::Stop;
            }
            if (ctrl || alt) && key_token == "Tab" {
                let _ = key_proxy.send_event(AppEvent::CycleSwitcher);
                return gtk::glib::Propagation::Stop;
            }
            if ctrl && !alt && !shift && key_token.len() == 1 {
                if let Some(d) = key_token.chars().next() {
                    if ('1'..='6').contains(&d) {
                        let _ = key_proxy.send_event(AppEvent::SwitchWorkspaceIndex {
                            index: (d as usize) - ('1' as usize),
                        });
                        return gtk::glib::Propagation::Stop;
                    }
                }
            }

            if !ctrl && !alt {
                return gtk::glib::Propagation::Proceed;
            }

            let mut parts: Vec<&str> = Vec::new();
            if ctrl { parts.push("Ctrl"); }
            if alt { parts.push("Alt"); }
            if shift { parts.push("Shift"); }
            parts.push(&key_token);
            let combo = parts.join("+").to_ascii_lowercase();
            let alt_plus_combo = if ctrl && shift && !alt && key_token == "=" {
                Some("ctrl+=".to_string())
            } else {
                None
            };

            let matched_id: Option<String> = key_shortcuts.lock().ok().and_then(|list| {
                list.iter()
                    .find(|s| {
                        let sk = s.keys.trim().to_ascii_lowercase();
                        sk == combo || alt_plus_combo.as_deref() == Some(sk.as_str())
                    })
                    .map(|s| s.id.clone())
            });

            if let Some(id) = matched_id {
                let dispatched = match id.as_str() {
                    "new_tab" => { let _ = key_proxy.send_event(AppEvent::OpenSpotlight { new_tab: true }); true }
                    "close_tab" => { let _ = key_proxy.send_event(AppEvent::CloseActiveTab); true }
                    "reopen_tab" => { let _ = key_proxy.send_event(AppEvent::ReopenClosedTab); true }
                    "duplicate_tab" => { let _ = key_proxy.send_event(AppEvent::DuplicateActiveTab); true }
                    "pin_tab" => { let _ = key_proxy.send_event(AppEvent::TogglePinActive); true }
                    "unload_tab" => { let _ = key_proxy.send_event(AppEvent::ToggleUnloadActive); true }
                    "spotlight" => { let _ = key_proxy.send_event(AppEvent::OpenSpotlight { new_tab: false }); true }
                    "reload" => { let _ = key_proxy.send_event(AppEvent::Reload); true }
                    "back" => { let _ = key_proxy.send_event(AppEvent::Back); true }
                    "forward" => { let _ = key_proxy.send_event(AppEvent::Forward); true }
                    "find_in_page" => { let _ = key_proxy.send_event(AppEvent::TriggerFindInPage); true }
                    "bookmark" => { let _ = key_proxy.send_event(AppEvent::ToggleBookmark); true }
                    "toggle_bookmarks_bar" => { let _ = key_proxy.send_event(AppEvent::ToggleBookmarksBar); true }
                    "zoom_in" => { let _ = key_proxy.send_event(AppEvent::Zoom { delta: 0.1 }); true }
                    "zoom_out" => { let _ = key_proxy.send_event(AppEvent::Zoom { delta: -0.1 }); true }
                    "zoom_reset" => { let _ = key_proxy.send_event(AppEvent::Zoom { delta: -99.0 }); true }
                    "toggle_compact" => { let _ = key_proxy.send_event(AppEvent::ToggleCompact); true }
                    "toggle_split" => { let _ = key_proxy.send_event(AppEvent::ToggleSplit); true }
                    "new_incognito" => { let _ = key_proxy.send_event(AppEvent::OpenIncognitoWindow); true }
                    "open_settings" => { let _ = key_proxy.send_event(AppEvent::OpenSettings { section: "general".into() }); true }
                    "read_aloud" => { let _ = key_proxy.send_event(AppEvent::ReadActivePage); true }
                    "ai_summarize" => { let _ = key_proxy.send_event(AppEvent::SummarizeActivePage); true }
                    "quit_browser" => { let _ = key_proxy.send_event(AppEvent::RequestQuit); true }
                    _ => false,
                };
                if dispatched {
                    return gtk::glib::Propagation::Stop;
                }
            }
            gtk::glib::Propagation::Proceed
        });

        let rel_proxy = proxy.clone();
        window.gtk_window().connect_key_release_event(move |_win, ev| {
            let raw_name = ev.keyval().name().map(|s| s.to_string()).unwrap_or_default();
            if matches!(raw_name.as_str(), "Alt_L" | "Alt_R" | "Control_L" | "Control_R") {
                let _ = rel_proxy.send_event(AppEvent::CommitSwitcher);
            }
            gtk::glib::Propagation::Proceed
        });
    }

    let profiles_dir = storage.root.join("profiles");
    let mut mod_mgr = ModManager::init();
    let mut shields = ShieldsEngine::new(&storage.root);
    let mut state = BrowserState::from_storage(&storage);
    if (storage.data.vivaldi.sidebar_width - 268.0).abs() < 0.5 {
        storage.data.vivaldi.sidebar_width = SIDEBAR_WIDTH;
    }
    state.compact_mode = storage.data.vivaldi.default_compact_mode;
    let mut tab_views: HashMap<u64, WebView> = HashMap::new();
    let mut web_contexts: HashMap<String, WebContext> = HashMap::new();
    {
        let shared_dir = profiles_dir.join("shared");
        let _ = std::fs::create_dir_all(&shared_dir);
        web_contexts.insert("shared".to_string(), WebContext::new(Some(shared_dir)));
    }
    let mut pending_settings_section: Option<String> = None;
    let mut glance_view: Option<WebView> = None;
    let mut glance_url: Option<String> = None;
    let mut last_chrome_css = String::new();
    let mut last_sidebar_json = String::new();
    let mut loaded_native_ext_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut synced_wv2_profiles: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut last_preview_capture: HashMap<u64, std::time::Instant> = HashMap::new();
    let mut last_soft_trim = Instant::now();
    let detected_browsers = importer::detect_installed_browsers();
    {
        let upd_proxy = proxy.clone();
        let updates_dir = storage.root.join("updates");
        std::thread::spawn(move || {
            updater::ensure_windows_installed();
            updater::ensure_background_updater_registered();
            std::thread::sleep(Duration::from_secs(5));
            updater::run_silent_auto_update(updates_dir, move |status| {
                let _ = upd_proxy.send_event(AppEvent::UpdateStatusChanged { status });
            });
        });
        let cache_proxy = proxy.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(600));
                if cache_proxy.send_event(AppEvent::IdleCacheCleanupTick).is_err() {
                    break;
                }
            }
        });
    }

    let mut switcher_active = false;
    let mut win_ctrl_down = false;
    let mut pending_dl_close: HashMap<String, u64> = HashMap::new();
    let mut pending_dl_close_tabs: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut dl_monitors: HashMap<String, Arc<std::sync::atomic::AtomicBool>> = HashMap::new();
    let mut download_only_tabs: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut last_close_tab_at = Instant::now() - Duration::from_secs(5);
    let mut last_reopen_tab_at = Instant::now() - Duration::from_secs(5);
    let mut last_spotlight_at = Instant::now() - Duration::from_secs(5);
    let mut last_cycle_at = Instant::now() - Duration::from_secs(5);
    let mut win_alt_down = false;
    let mut window_fullscreen = false;
    let mut page_fullscreen = false;
    let mut switcher_index: usize = 1;
    let mut switcher_ids: Vec<u64> = Vec::new();
    let tts_ctrl = TtsController::new();
    let mut ra_autonext_tabs: HashMap<u64, String> = HashMap::new();

    let sidebar_proxy = proxy.clone();
    let ext_root_dir = storage.root.join("extensions");
    let _ = std::fs::create_dir_all(&ext_root_dir);
    mods::sanitize_all_installed_extensions(&ext_root_dir);
    let sidebar_builder = {
        let b = WebViewBuilder::new_with_web_context(web_contexts.get_mut("shared").expect("shared context"))
            .with_background_color(DARK_BG);
        #[cfg(target_os = "windows")]
        let b = {
            use wry::WebViewBuilderExtWindows;
            b.with_browser_extensions_enabled(true).with_additional_browser_args(WV2_BROWSER_ARGS)
        };
        #[cfg(target_os = "linux")]
        let b = b.with_transparent(true);
        b
    }
        .with_html(CHROME_HTML)
        .with_bounds(Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(SIDEBAR_WIDTH, 820.0).into(),
        })
        .with_ipc_handler(move |req| {
            if let Ok(cmd) = serde_json::from_str::<AppEvent>(req.body()) {
                let _ = sidebar_proxy.send_event(cmd);
            }
        });

    #[cfg(target_os = "linux")]
    let sidebar = sidebar_builder.build_gtk(&fixed)?;
    #[cfg(not(target_os = "linux"))]
    let sidebar = sidebar_builder.build_as_child(&*window)?;
    #[cfg(target_os = "windows")]
    let sidebar_hwnd: isize = {
        use tao::platform::windows::WindowExtWindows;
        edge_ram::get_first_child_hwnd(window.hwnd() as isize)
    };
    #[cfg(not(target_os = "windows"))]
    let sidebar_hwnd: isize = 0;

    let block_yt_shorts_flag = Arc::new(std::sync::atomic::AtomicBool::new(storage.data.block_yt_shorts));
    let block_yt_shorts_spawn = Arc::clone(&block_yt_shorts_flag);
    let allow_ext_incog_flag = Arc::new(std::sync::atomic::AtomicBool::new(storage.data.prefs.allow_extensions_in_incognito));
    let allow_ext_incog_spawn = Arc::clone(&allow_ext_incog_flag);
    let spawn_proxy = proxy.clone();
    #[cfg(not(target_os = "linux"))]
    let spawn_win = std::rc::Rc::clone(&window);
    let ext_loaded_profiles: Arc<Mutex<std::collections::HashSet<String>>> = {
        let mut s = std::collections::HashSet::new();
        s.insert("shared".to_string());
        Arc::new(Mutex::new(s))
    };
    let ext_loaded_spawn = Arc::clone(&ext_loaded_profiles);
    let spawn_tab_view = move |tab_id: u64,
                               url: &str,
                               private: bool,
                               profile_key: &str,
                               profiles_root: &Path,
                               web_ctxs: &mut HashMap<String, WebContext>,
                               net_cfg: &NetworkSettings,
                               shield_cfg: &SiteShieldConfig,
                               shields_ref: &ShieldsEngine,
                               mods_ref: &ModManager|
     -> wry::Result<WebView> {
        let ipc_proxy = spawn_proxy.clone();

        if url.starts_with("statra://settings") || url.starts_with("statra://newtab") || url.starts_with("statra://welcome") || url.starts_with("statra://pdf") {
            let html = if url.starts_with("statra://settings") {
                SETTINGS_HTML
            } else if url.starts_with("statra://welcome") {
                WELCOME_HTML
            } else if url.starts_with("statra://pdf") {
                PDF_VIEWER_HTML
            } else {
                NEWTAB_HTML
            };
            let shared_ctx = web_ctxs
                .entry("shared".to_string())
                .or_insert_with(|| WebContext::new(Some(profiles_root.join("shared"))));
            let mut builder = WebViewBuilder::new_with_web_context(shared_ctx)
                .with_background_color(DARK_BG)
                .with_html(html);
            #[cfg(target_os = "windows")]
            {
                use wry::WebViewBuilderExtWindows;
                builder = builder.with_browser_extensions_enabled(true).with_additional_browser_args(WV2_BROWSER_ARGS);
            }
            let builder = builder
                .with_initialization_script(PAGE_INJECT_JS)
                .with_bounds(Rect {
                    position: LogicalPosition::new(SIDEBAR_WIDTH, 0.0).into(),
                    size: LogicalSize::new(1320.0 - SIDEBAR_WIDTH, 820.0).into(),
                })
                .with_ipc_handler(move |req| {
                    if let Ok(mut cmd) = serde_json::from_str::<AppEvent>(req.body()) {
                        if let AppEvent::TabPreview { tab_id: tid, .. } = &mut cmd { *tid = tab_id; }
                        let _ = ipc_proxy.send_event(cmd);
                    }
                });

            #[cfg(target_os = "linux")]
            let wv = {
                use gtk::prelude::WidgetExt;
                use wry::WebViewExtUnix;
                let w = builder.build_gtk(&fixed)?;
                w.webview().show();
                w
            };
            #[cfg(not(target_os = "linux"))]
            let wv = builder.build_as_child(&*spawn_win)?;
            return Ok(wv);
        }

        let (cleaned_url, _) = shields_ref.strip_tracking_params(url, shield_cfg);
        let upgraded = if net_cfg.force_https || shield_cfg.upgrade_https {
            shields_ref.maybe_upgrade_https(&cleaned_url, shield_cfg)
        } else {
            cleaned_url
        };

        let is_native_ext_page = upgraded.starts_with("chrome-extension://") || upgraded.starts_with("edge-extension://");
        let mut eff_shield = shield_cfg.clone();
        if private || incognito {
            eff_shield.enabled = true;
            eff_shield.block_ads_trackers = true;
        }
        let init_js = if is_native_ext_page {
            String::new()
        } else {
            format!(
                "{}\n{}\n{}",
                shields_ref.build_shields_script(&eff_shield, block_yt_shorts_spawn.load(std::sync::atomic::Ordering::Relaxed)),
                mods_ref.build_page_init_script(),
                PAGE_INJECT_JS
            )
        };

        let dl_start_proxy = spawn_proxy.clone();
        let dl_done_proxy = spawn_proxy.clone();
        let load_proxy = spawn_proxy.clone();

        let ctx_dir = profiles_root.join(profile_key);
        let _ = std::fs::create_dir_all(&ctx_dir);
        let ctx = web_ctxs
            .entry(profile_key.to_string())
            .or_insert_with(|| WebContext::new(Some(ctx_dir)));

        let mut builder = WebViewBuilder::new_with_web_context(&mut *ctx)
            .with_background_color(DARK_BG)
            .with_url(&upgraded)
            .with_incognito(private || incognito);
        #[cfg(target_os = "windows")]
        {
            use wry::WebViewBuilderExtWindows;
            builder = builder.with_browser_extensions_enabled(true).with_additional_browser_args(WV2_BROWSER_ARGS);
            let _ = (&ext_loaded_spawn, &allow_ext_incog_spawn);
        }
        if !init_js.is_empty() {
            builder = builder.with_initialization_script(&init_js);
        }
        builder = builder
            .with_bounds(Rect {
                position: LogicalPosition::new(SIDEBAR_WIDTH, 0.0).into(),
                size: LogicalSize::new(1320.0 - SIDEBAR_WIDTH, 820.0).into(),
            })
            .with_ipc_handler(move |req| {
                if let Ok(mut ev) = serde_json::from_str::<AppEvent>(req.body()) {
                    match &mut ev {
                        AppEvent::ShieldBlocked { tab_id: tid } => *tid = tab_id,
                        AppEvent::TabAudio { tab_id: tid, .. } => *tid = tab_id,
                        AppEvent::TabPreview { tab_id: tid, .. } => *tid = tab_id,
                        AppEvent::TabMetrics { tab_id: tid, .. } => *tid = tab_id,
                        AppEvent::SyncTabUrl { tab_id: tid, .. } => *tid = tab_id,
                        _ => {}
                    }
                    let _ = ipc_proxy.send_event(ev);
                }
            })
            .with_on_page_load_handler(move |ev, url| {
                match ev {
                    wry::PageLoadEvent::Started => {
                        let _ = load_proxy.send_event(AppEvent::PageStarted { tab_id, url });
                    }
                    wry::PageLoadEvent::Finished => {
                        let _ = load_proxy.send_event(AppEvent::PageLoaded { tab_id });
                    }
                }
            })
            .with_download_started_handler(move |url, dest| {
                let dl_dir = dirs::download_dir()
                    .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                let _ = std::fs::create_dir_all(&dl_dir);
                let raw_name = dest
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        url.split('?')
                            .next()
                            .unwrap_or("")
                            .split('/')
                            .last()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or("download.bin")
                            .to_string()
                    });
                let mut clean: String = raw_name
                    .chars()
                    .map(|c| {
                        if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                            '_'
                        } else {
                            c
                        }
                    })
                    .take(120)
                    .collect();
                let trimmed = clean.trim_matches(|c| c == '.' || c == ' ').to_string();
                clean = if trimmed.is_empty() { "download.bin".into() } else { trimmed };
                let mut target = dl_dir.join(&clean);
                if target.exists() {
                    let stem = std::path::Path::new(&clean)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("download");
                    let ext = std::path::Path::new(&clean)
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("");
                    for n in 1..=999 {
                        let cand = if ext.is_empty() {
                            format!("{stem} ({n})")
                        } else {
                            format!("{stem} ({n}).{ext}")
                        };
                        let p = dl_dir.join(&cand);
                        if !p.exists() {
                            target = p;
                            clean = cand;
                            break;
                        }
                    }
                }
                let low_name = clean.to_ascii_lowercase();
                let low_url = url.to_ascii_lowercase();
                let is_ext_dl = low_name.ends_with(".crx")
                    || low_name.ends_with(".xpi")
                    || low_name.ends_with(".user.js")
                    || low_url.contains("clients2.google.com/service/update2/crx");
                if is_ext_dl && (low_url.starts_with("http://") || low_url.starts_with("https://")) {
                    let _ = dl_start_proxy.send_event(AppEvent::RustFallbackDownload {
                        url,
                        filename: clean,
                        path: target.to_string_lossy().to_string(),
                        auto_install: true,
                    });
                    return false;
                }
                *dest = target.clone();
                let _ = dl_start_proxy.send_event(AppEvent::DownloadStarted {
                    tab_id,
                    filename: clean,
                    url,
                    path: target.to_string_lossy().to_string(),
                });
                true
            })
            .with_download_completed_handler(move |url, _path, success| {
                let _ = dl_done_proxy.send_event(AppEvent::DownloadCompleted { tab_id, url, success });
            })
            .with_navigation_handler({
                let nav_proxy = spawn_proxy.clone();
                let shield_nav_on = eff_shield.enabled && eff_shield.block_ads_trackers;
                move |nav_url| {
                    if shield_nav_on && shields::is_blocked_popup_or_ad_url(&nav_url) {
                        let _ = nav_proxy.send_event(AppEvent::ShieldBlocked { tab_id });
                        return false;
                    }
                    true
                }
            })
            .with_new_window_req_handler({
                let nw_proxy = spawn_proxy.clone();
                let shield_nw_on = eff_shield.enabled && eff_shield.block_ads_trackers;
                let from_ext_tab = is_native_ext_page;
                move |req_url, _features| {
                    if req_url.starts_with("chrome-extension://") || req_url.starts_with("edge-extension://") {
                        let _ = nw_proxy.send_event(AppEvent::NewTab { url: req_url, private: false });
                        return wry::NewWindowResponse::Deny;
                    }
                    if from_ext_tab && (req_url.starts_with("http://") || req_url.starts_with("https://")) {
                        let _ = nw_proxy.send_event(AppEvent::NewTab { url: req_url, private: false });
                        return wry::NewWindowResponse::Deny;
                    }
                    if shield_nw_on && shields::is_blocked_popup_or_ad_url(&req_url) {
                        let _ = nw_proxy.send_event(AppEvent::ShieldBlocked { tab_id });
                        return wry::NewWindowResponse::Deny;
                    }
                    if req_url.starts_with("http://") || req_url.starts_with("https://") {
                        let low = req_url.to_ascii_lowercase();
                        let is_dl = low.contains("clients2.google.com/service/update2/crx")
                            || low.contains("contribution.usercontent.google.com")
                            || low.contains("usercontent.google.com/download")
                            || low.contains("objects.githubusercontent.com")
                            || low.contains("release-assets.githubusercontent.com")
                            || low.contains("export=download")
                            || low.contains("download=1")
                            || low.contains("/download")
                            || low.contains("/downloads/")
                            || low.contains("response-content-disposition=attachment")
                            || low.ends_with(".crx")
                            || low.ends_with(".xpi")
                            || low.ends_with(".zip")
                            || low.ends_with(".7z")
                            || low.ends_with(".rar")
                            || low.ends_with(".tar.gz")
                            || low.ends_with(".exe")
                            || low.ends_with(".msi")
                            || low.ends_with(".dmg")
                            || low.ends_with(".appimage");
                        let is_auth = low.contains("proton.me")
                            || low.contains("protonvpn.")
                            || low.contains("accounts.google.")
                            || low.contains("login.microsoftonline.")
                            || low.contains("bitwarden.")
                            || low.contains("1password.")
                            || low.contains("dashlane.")
                            || low.contains("lastpass.")
                            || low.contains("auth0.")
                            || low.contains("okta.")
                            || low.contains("oauth")
                            || low.contains("/signin")
                            || low.contains("/login")
                            || low.contains("/auth")
                            || low.contains("/sso")
                            || low.contains("/authorize");
                        if is_auth {
                            let _ = nw_proxy.send_event(AppEvent::NewTab { url: req_url, private: false });
                            return wry::NewWindowResponse::Deny;
                        }
                        if is_dl {
                            let _ = nw_proxy.send_event(AppEvent::NewDownloadTab { url: req_url });
                        } else {
                            let _ = nw_proxy.send_event(AppEvent::OpenGlance { url: req_url });
                        }
                    }
                    wry::NewWindowResponse::Deny
                }
            });

        if let Some(ua) = user_agent_for(&net_cfg.user_agent_preset) {
            builder = builder.with_user_agent(ua);
        }

        #[cfg(target_os = "linux")]
        let wv = {
            use gtk::prelude::WidgetExt;
            use wry::WebViewExtUnix;
            let w = builder.build_gtk(&fixed)?;
            w.webview().show();
            w
        };
        #[cfg(not(target_os = "linux"))]
        let wv = {
            let first_try = builder.build_as_child(&*spawn_win);
            match first_try {
                Ok(w) => w,
                Err(first_err) => {
                    let fb_ipc = spawn_proxy.clone();
                    let fb_load = spawn_proxy.clone();
                    let mut fb = WebViewBuilder::new_with_web_context(&mut *ctx)
                        .with_background_color(DARK_BG)
                        .with_url(&upgraded)
                        .with_incognito(private || incognito)
                        .with_bounds(Rect {
                            position: LogicalPosition::new(SIDEBAR_WIDTH, 0.0).into(),
                            size: LogicalSize::new(1320.0 - SIDEBAR_WIDTH, 820.0).into(),
                        })
                        .with_ipc_handler(move |req| {
                            if let Ok(mut ev) = serde_json::from_str::<AppEvent>(req.body()) {
                                match &mut ev {
                                    AppEvent::ShieldBlocked { tab_id: tid } => *tid = tab_id,
                                    AppEvent::TabAudio { tab_id: tid, .. } => *tid = tab_id,
                                    AppEvent::TabPreview { tab_id: tid, .. } => *tid = tab_id,
                                    AppEvent::TabMetrics { tab_id: tid, .. } => *tid = tab_id,
                        AppEvent::SyncTabUrl { tab_id: tid, .. } => *tid = tab_id,
                                    _ => {}
                                }
                                let _ = fb_ipc.send_event(ev);
                            }
                        })
                        .with_on_page_load_handler(move |ev, url| match ev {
                            wry::PageLoadEvent::Started => { let _ = fb_load.send_event(AppEvent::PageStarted { tab_id, url }); }
                            wry::PageLoadEvent::Finished => { let _ = fb_load.send_event(AppEvent::PageLoaded { tab_id }); }
                        });
                    #[cfg(target_os = "windows")]
                    {
                        use wry::WebViewBuilderExtWindows;
                        fb = fb.with_browser_extensions_enabled(true).with_additional_browser_args(WV2_BROWSER_ARGS);
                    }
                    if !init_js.is_empty() {
                        fb = fb.with_initialization_script(&init_js);
                    }
                    match fb.build_as_child(&*spawn_win) {
                        Ok(w) => w,
                        Err(_) => {
                            let safe_key = format!("{profile_key}_safe");
                            let safe_dir = profiles_root.join(&safe_key);
                            let _ = std::fs::create_dir_all(&safe_dir);
                            let safe_ctx = web_ctxs
                                .entry(safe_key)
                                .or_insert_with(|| WebContext::new(Some(safe_dir)));
                            let fb2_ipc = spawn_proxy.clone();
                            let fb2_load = spawn_proxy.clone();
                            let mut fb2 = WebViewBuilder::new_with_web_context(&mut *safe_ctx)
                                .with_background_color(DARK_BG)
                                .with_url(&upgraded)
                                .with_incognito(private || incognito)
                                .with_bounds(Rect {
                                    position: LogicalPosition::new(SIDEBAR_WIDTH, 0.0).into(),
                                    size: LogicalSize::new(1320.0 - SIDEBAR_WIDTH, 820.0).into(),
                                })
                                .with_ipc_handler(move |req| {
                                    if let Ok(mut ev) = serde_json::from_str::<AppEvent>(req.body()) {
                                        match &mut ev {
                                            AppEvent::ShieldBlocked { tab_id: tid } => *tid = tab_id,
                                            AppEvent::TabAudio { tab_id: tid, .. } => *tid = tab_id,
                                            AppEvent::TabPreview { tab_id: tid, .. } => *tid = tab_id,
                                            AppEvent::TabMetrics { tab_id: tid, .. } => *tid = tab_id,
                        AppEvent::SyncTabUrl { tab_id: tid, .. } => *tid = tab_id,
                                            _ => {}
                                        }
                                        let _ = fb2_ipc.send_event(ev);
                                    }
                                })
                                .with_on_page_load_handler(move |ev, url| match ev {
                                    wry::PageLoadEvent::Started => { let _ = fb2_load.send_event(AppEvent::PageStarted { tab_id, url }); }
                                    wry::PageLoadEvent::Finished => { let _ = fb2_load.send_event(AppEvent::PageLoaded { tab_id }); }
                                });
                            if !init_js.is_empty() {
                                fb2 = fb2.with_initialization_script(&init_js);
                            }
                            match fb2.build_as_child(&*spawn_win) {
                                Ok(w) => w,
                                Err(_) => {
                                    let _ = spawn_proxy.send_event(AppEvent::ShowToast {
                                        title: "Page Recovery".into(),
                                        msg: format!("Recovered tab in safe WebView ({first_err})"),
                                    });
                                    let fb3_ipc = spawn_proxy.clone();
                                    let fb3_load = spawn_proxy.clone();
                                    WebViewBuilder::new()
                                        .with_background_color(DARK_BG)
                                        .with_url(&upgraded)
                                        .with_bounds(Rect {
                                            position: LogicalPosition::new(SIDEBAR_WIDTH, 0.0).into(),
                                            size: LogicalSize::new(1320.0 - SIDEBAR_WIDTH, 820.0).into(),
                                        })
                                        .with_ipc_handler(move |req| {
                                            if let Ok(mut ev) = serde_json::from_str::<AppEvent>(req.body()) {
                                                match &mut ev {
                                                    AppEvent::ShieldBlocked { tab_id: tid } => *tid = tab_id,
                                                    AppEvent::TabAudio { tab_id: tid, .. } => *tid = tab_id,
                                                    AppEvent::TabPreview { tab_id: tid, .. } => *tid = tab_id,
                                                    AppEvent::TabMetrics { tab_id: tid, .. } => *tid = tab_id,
                        AppEvent::SyncTabUrl { tab_id: tid, .. } => *tid = tab_id,
                                                    _ => {}
                                                }
                                                let _ = fb3_ipc.send_event(ev);
                                            }
                                        })
                                        .with_on_page_load_handler(move |ev, url| match ev {
                                            wry::PageLoadEvent::Started => { let _ = fb3_load.send_event(AppEvent::PageStarted { tab_id, url }); }
                                            wry::PageLoadEvent::Finished => { let _ = fb3_load.send_event(AppEvent::PageLoaded { tab_id }); }
                                        })
                                        .build_as_child(&*spawn_win)?
                                }
                            }
                        }
                    }
                }
            }
        };
        Ok(wv)
    };

    let profile_key_for = |st: &BrowserState, ws_id: &str| -> String {
        if st.incognito {
            return "incognito".to_string();
        }
        st.workspaces
            .iter()
            .find(|w| w.id == ws_id)
            .filter(|w| w.isolated_account)
            .map(|w| format!("space_{}", w.id))
            .unwrap_or_else(|| "shared".to_string())
    };

    // Session restore (skipped in incognito)
    if !incognito && storage.data.restore_session && !storage.data.saved_tabs.is_empty() {
        let saved = storage.data.saved_tabs.clone();
        let mut seen_restored: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
        for st_tab in saved {
            if state.workspaces.iter().any(|w| w.id == st_tab.workspace_id)
                && seen_restored.insert((st_tab.workspace_id.clone(), st_tab.url.clone()))
            {
                let restored = state.alloc_tab_in(
                    st_tab.workspace_id,
                    st_tab.url,
                    st_tab.title,
                    false,
                    true,
                    st_tab.pinned,
                    st_tab.folder_id,
                );
                if let Some(eid) = st_tab.essential_id {
                    if let Some(t) = state.tabs.iter_mut().find(|t| t.id == restored.id) {
                        t.essential_id = Some(eid);
                    }
                }
            }
        }
        let target_id = state
            .workspace_tabs()
            .iter()
            .find(|t| !storage.data.last_active_tab_url.is_empty() && t.url == storage.data.last_active_tab_url)
            .map(|t| t.id)
            .or_else(|| state.workspace_tabs().last().map(|t| t.id))
            .or_else(|| state.tabs.last().map(|t| t.id));
        if startup_targets.is_empty() {
        if let Some(last_id) = target_id {
            let wake_info = if let Some(t) = state.tabs.iter_mut().find(|t| t.id == last_id) {
                t.unloaded = false;
                if t.url.starts_with("http://") || t.url.starts_with("https://") {
                    t.loading = true;
                }
                Some((t.url.clone(), t.workspace_id.clone()))
            } else {
                None
            };
            if let Some((_, ref ws_id)) = wake_info {
                state.active_workspace = ws_id.clone();
            }
            if let Some((url, ws_id)) = wake_info {
                let pkey = profile_key_for(&state, &ws_id);
                let cfg = storage.shield_for(&extract_host(&url));
                state.active_tab = Some(last_id);
                state.touch_mru(last_id);
                if let Ok(wv) = spawn_tab_view(
                    last_id, &url, false, &pkey, &profiles_dir,
                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                ) {
                    tab_views.insert(last_id, wv);
                    if url.starts_with("http://") || url.starts_with("https://") {
                        let verify_proxy = proxy.clone();
                        let verify_url = url.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(1600));
                            let _ = verify_proxy.send_event(AppEvent::VerifyTabLoad {
                                tab_id: last_id,
                                expected_url: verify_url,
                            });
                        });
                    }
                }
            }
        }
        }
    }

    if !incognito && !storage.data.onboarding_completed {
        storage.data.onboarding_completed = true;
        storage.save();
        let welcome_tab = state.alloc_tab("statra://welcome".into(), "Welcome to Statra".into(), false);
        let cfg = SiteShieldConfig::default();
        if let Ok(wv) = spawn_tab_view(
            welcome_tab.id, "statra://welcome", false, "shared", &profiles_dir,
            &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
        ) {
            tab_views.insert(welcome_tab.id, wv);
        }
        state.active_tab = Some(welcome_tab.id);
    }

    if !startup_targets.is_empty() {
        let active_ws = state.active_workspace.clone();
        let pkey = profile_key_for(&state, &active_ws);
        for (target_url, target_title) in startup_targets {
            let opened = state.alloc_tab(target_url.clone(), target_title, incognito);
            let cfg = storage.shield_for(&extract_host(&target_url));
            if let Ok(wv) = spawn_tab_view(
                opened.id,
                &target_url,
                incognito,
                &pkey,
                &profiles_dir,
                &mut web_contexts,
                &storage.data.network,
                &cfg,
                &shields,
                &mod_mgr,
            ) {
                tab_views.insert(opened.id, wv);
            }
            state.active_tab = Some(opened.id);
            state.touch_mru(opened.id);
        }
    }

    if state.active_tab.is_none() {
        let first = state.alloc_tab("statra://newtab".into(), "New Tab".into(), incognito);
        let cfg = SiteShieldConfig::default();
        if let Ok(wv) = spawn_tab_view(
            first.id, "statra://newtab", incognito, "shared", &profiles_dir,
            &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
        ) {
            tab_views.insert(first.id, wv);
        }
    }

    if let Some(aid) = state.active_tab {
        if let Some(wv) = tab_views.get(&aid) {
            let _ = wv.focus();
        }
    }

    let init_pos = storage.data.vivaldi.tab_position.as_str();
    let init_expanded = if init_pos == "top" || init_pos == "bottom" {
        horiz_bar_height(&storage.data.vivaldi)
    } else {
        effective_sidebar_width(&storage.data.vivaldi)
    };
    let init_w = if state.compact_mode { COMPACT_HANDLE_WIDTH } else { init_expanded };
    let mut current_sb_w: f64 = init_w;
    let mut anim_from_w: f64 = init_w;
    let mut anim_to_w: f64 = init_w;
    let mut anim_start: Option<Instant> = None;
    let mut cached_display_hz: u32 = detect_display_hz(&window);
    let mut last_anim_w: f64 = init_w;

    sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
    sync_chrome_ui(&sidebar, &state, &tab_views, &mod_mgr, &shields, &storage, &mut last_chrome_css, &mut last_sidebar_json, &detected_browsers);

    event_loop.run(move |event, _, control_flow| {
        if anim_start.is_some() {
            let (_, fdt) = effective_frame_dt(cached_display_hz, storage.data.prefs.target_fps);
            *control_flow = ControlFlow::WaitUntil(Instant::now() + fdt);
        } else {
            *control_flow = ControlFlow::Wait;
        }

        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                tts_ctrl.stop();
                sync_live_urls_into_state(&mut state, &tab_views);
                state.snapshot_to_storage(&mut storage);
                storage.cleanup_incognito();
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
            }
            Event::WindowEvent { event: WindowEvent::ScaleFactorChanged { .. }, .. } => {
                cached_display_hz = detect_display_hz(&window);
                sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
            }
            Event::WindowEvent { event: WindowEvent::Focused(focused), .. } => {
                if focused {
                    if let Some(aid) = state.active_tab {
                        if let Some(wv) = tab_views.get(&aid) {
                            let _ = wv.focus();
                        }
                    }
                } else {
                    win_ctrl_down = false;
                    win_alt_down = false;
                    edge_ram::trim_browser_tree_ram(true);
                }
            }
            Event::WindowEvent { event: WindowEvent::KeyboardInput { event: key_ev, .. }, .. } => {
                let pressed = key_ev.state == ElementState::Pressed;
                match key_ev.physical_key {
                    KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::SuperLeft | KeyCode::SuperRight => {
                        win_ctrl_down = pressed;
                        if !pressed && switcher_active && !win_alt_down {
                            let _ = proxy.send_event(AppEvent::CommitSwitcher);
                        }
                    }
                    KeyCode::AltLeft | KeyCode::AltRight => {
                        win_alt_down = pressed;
                        if !pressed && switcher_active && !win_ctrl_down {
                            let _ = proxy.send_event(AppEvent::CommitSwitcher);
                        }
                    }
                    KeyCode::Tab if pressed && (win_ctrl_down || win_alt_down) => {
                        let _ = proxy.send_event(AppEvent::CycleSwitcher);
                    }
                    KeyCode::KeyL if pressed && win_ctrl_down && !win_alt_down => {
                        let _ = proxy.send_event(AppEvent::OpenSpotlight { new_tab: false });
                    }
                    KeyCode::KeyT if pressed && win_ctrl_down && !win_alt_down => {
                        let _ = proxy.send_event(AppEvent::OpenSpotlight { new_tab: true });
                    }
                    #[cfg(not(target_os = "windows"))]
                    KeyCode::KeyW if pressed && win_ctrl_down && !win_alt_down => {
                        let _ = proxy.send_event(AppEvent::CloseActiveTab);
                    }
                    KeyCode::KeyR if pressed && win_ctrl_down && !win_alt_down => {
                        let _ = proxy.send_event(AppEvent::Reload);
                    }
                    _ => {}
                }
            }
            Event::MainEventsCleared => {
                if let Some(start) = anim_start {
                    let duration_ms = storage.data.sidebar_anim_ms.clamp(110.0, 420.0);
                    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
                    let t = (elapsed_ms / duration_ms).clamp(0.0, 1.0);
                    let eased = 1.0 - (1.0 - t).powi(3);
                    let pos = storage.data.vivaldi.tab_position.as_str();
                    let expanded_sz = if pos == "top" || pos == "bottom" {
                        horiz_bar_height(&storage.data.vivaldi)
                    } else {
                        effective_sidebar_width(&storage.data.vivaldi)
                    };
                    current_sb_w = anim_from_w + (anim_to_w - anim_from_w) * eased;
                    let open_ratio = ((current_sb_w - COMPACT_HANDLE_WIDTH)
                        / (expanded_sz - COMPACT_HANDLE_WIDTH).max(1.0))
                        .clamp(0.0, 1.0);

                    if (current_sb_w - last_anim_w).abs() >= 0.75 || t >= 1.0 {
                        last_anim_w = current_sb_w;
                        let float_zen_anim = state.compact_mode && (storage.data.vivaldi.zen_float_bar || storage.data.vivaldi.zen_translucent_bar);
                        if float_zen_anim && !(window_fullscreen || page_fullscreen) {
                            sync_floating_sidebar_only(&window, &sidebar, sidebar_hwnd, current_sb_w, &storage.data.vivaldi);
                        } else {
                            sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
                        }
                        let _ = sidebar.evaluate_script(&format!(
                            "window.__ZEN_ANIM_FRAME({open_ratio:.4});"
                        ));
                    }

                    if t >= 1.0 {
                        current_sb_w = anim_to_w;
                        anim_start = None;
                        let fully_collapsed = state.compact_mode && !state.compact_peek;
                        let _ = sidebar.evaluate_script(&format!(
                            "window.__ZEN_SET_COMPACT({},{},{});",
                            state.compact_mode, state.compact_peek, fully_collapsed
                        ));
                        *control_flow = ControlFlow::Wait;
                    } else {
                        *control_flow = ControlFlow::WaitUntil(
                            Instant::now() + effective_frame_dt(cached_display_hz, storage.data.prefs.target_fps).1,
                        );
                    }
                }
            }
            Event::UserEvent(ev) => {
                let mut needs_full_ui = true;
                let mut needs_layout = true;
                let mut save_session = false;

                match ev {
                    AppEvent::ChromeReady => {
                        synced_wv2_profiles.insert("shared".to_string());
                        wv2_sync_all_extensions(&sidebar, &storage.data.extensions, &proxy);
                        if let Some(aid) = state.active_tab {
                            if !tab_views.contains_key(&aid) {
                                let wake = state.tabs.iter_mut().find(|t| t.id == aid).map(|t| {
                                    t.unloaded = false;
                                    if t.url.starts_with("http://") || t.url.starts_with("https://") { t.loading = true; }
                                    (t.url.clone(), t.private, t.workspace_id.clone())
                                });
                                if let Some((url, private, ws_id)) = wake {
                                    let pkey = profile_key_for(&state, &ws_id);
                                    let cfg = storage.shield_for(&extract_host(&url));
                                    if let Ok(wv) = spawn_tab_view(
                                        aid, &url, private, &pkey, &profiles_dir,
                                        &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                    ) {
                                        tab_views.insert(aid, wv);
                                    }
                                }
                            }
                        }
                        needs_layout = true;
                    }
                    AppEvent::WelcomeReady => {
                        needs_layout = false;
                    }
                    AppEvent::CompleteOnboarding => {
                        storage.data.onboarding_completed = true;
                        storage.save();
                        if let Some(aid) = state.active_tab {
                            if let Some(t) = state.tabs.iter_mut().find(|t| t.id == aid && t.url.starts_with("statra://welcome")) {
                                t.url = "statra://newtab".into();
                                t.title = "New Tab".into();
                                let cfg = SiteShieldConfig::default();
                                if let Ok(wv) = spawn_tab_view(
                                    aid, "statra://newtab", t.private, "shared", &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(aid, wv);
                                }
                            }
                        }
                        last_sidebar_json.clear();
                        save_session = true;
                    }
                    AppEvent::OpenWelcome => {
                        if let Some(existing) = state.tabs.iter().find(|t| t.url.starts_with("statra://welcome")).map(|t| t.id) {
                            state.active_tab = Some(existing);
                        } else {
                            let tab = state.alloc_tab("statra://welcome".into(), "Welcome to Statra".into(), false);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, "statra://welcome", false, "shared", &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                            state.active_tab = Some(tab.id);
                        }
                        last_sidebar_json.clear();
                    }
                    AppEvent::NewtabReady => {
                        needs_layout = false;
                    }
                    AppEvent::SettingsReady => {
                        if let Some(sec) = pending_settings_section.take() {
                            if let Ok(sec_json) = serde_json::to_string(&sec) {
                                for t in &state.tabs {
                                    if t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings") {
                                        if let Some(wv) = tab_views.get(&t.id) {
                                            let _ = wv.evaluate_script(&format!(
                                                "window.__ZEN_SETTINGS_SECTION({sec_json});"
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::OpenSpotlight { new_tab } => {
                        if last_spotlight_at.elapsed() < Duration::from_millis(180) {
                            needs_full_ui = false;
                            needs_layout = false;
                        } else {
                        last_spotlight_at = Instant::now();
                        let mut items: Vec<serde_json::Value> = Vec::new();
                        let mut seen = std::collections::HashSet::new();
                        for t in state.workspace_tabs() {
                            if !(t.url.starts_with("statra://") || t.url.starts_with("zen://")) && seen.insert(t.url.clone()) {
                                items.push(serde_json::json!({ "title": t.title, "url": t.url, "tab_id": t.id }));
                            }
                        }
                        if !state.incognito {
                            for b in &storage.data.bookmarks {
                                if seen.insert(b.url.clone()) {
                                    items.push(serde_json::json!({ "title": b.title, "url": b.url }));
                                }
                            }
                            for e in &state.essentials {
                                if seen.insert(e.url.clone()) {
                                    items.push(serde_json::json!({ "title": e.title, "url": e.url }));
                                }
                            }
                            for h in storage.data.history.iter().take(25) {
                                if seen.insert(h.url.clone()) {
                                    items.push(serde_json::json!({ "title": h.title, "url": h.url }));
                                }
                            }
                            let recs = [
                                ("GitHub", "https://github.com"),
                                ("YouTube", "https://www.youtube.com"),
                                ("Google Gemini", "https://gemini.google.com"),
                                ("Google", "https://www.google.com"),
                                ("Gmail", "https://mail.google.com"),
                                ("ChatGPT", "https://chatgpt.com"),
                                ("Reddit", "https://www.reddit.com"),
                                ("Wikipedia", "https://en.wikipedia.org"),
                                ("X", "https://x.com"),
                            ];
                            for (rt, ru) in recs {
                                if seen.insert(ru.to_string()) {
                                    items.push(serde_json::json!({ "title": rt, "url": ru }));
                                }
                            }
                        }
                        items.truncate(45);
                        let mut spawned_view = false;
                        if let Some(id) = state.active_tab {
                            if !tab_views.contains_key(&id) {
                                if let Some((url, private, ws_id)) = state.tabs.iter().find(|t| t.id == id).map(|t| (t.url.clone(), t.private, t.workspace_id.clone())) {
                                    let pkey = profile_key_for(&state, &ws_id);
                                    let cfg = storage.shield_for(&extract_host(&url));
                                    if let Ok(wv) = spawn_tab_view(
                                        id, &url, private, &pkey, &profiles_dir,
                                        &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                    ) {
                                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                                            t.unloaded = false;
                                        }
                                        tab_views.insert(id, wv);
                                        spawned_view = true;
                                    }
                                }
                            }
                            let cur_url = if new_tab {
                                String::new()
                            } else {
                                state.tabs.iter().find(|t| t.id == id)
                                    .map(|t| t.url.clone())
                                    .filter(|u| !u.starts_with("statra://newtab") && !u.starts_with("zen://newtab") && u != "about:blank")
                                    .unwrap_or_default()
                            };
                            let active_ws_id = state.active_workspace.clone();
                            let space_search_mode = state
                                .workspaces
                                .iter()
                                .find(|w| w.id == active_ws_id)
                                .map(|w| if w.search_ui_mode.is_empty() { "ask".to_string() } else { w.search_ui_mode.clone() })
                                .unwrap_or_else(|| "ask".to_string());
                            if new_tab && space_search_mode == "newtab" {
                                let pkey = profile_key_for(&state, &active_ws_id);
                                let tab = state.alloc_tab("statra://newtab".into(), "New Tab".into(), incognito);
                                let cfg = SiteShieldConfig::default();
                                if let Ok(wv) = spawn_tab_view(
                                    tab.id, "statra://newtab", incognito, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    let _ = wv.focus();
                                    tab_views.insert(tab.id, wv);
                                }
                                spawned_view = true;
                                save_session = true;
                            } else if let Some(wv) = tab_views.get(&id) {
                                let _ = wv.focus();
                                if let (Ok(json), Ok(url_json), Ok(mode_json), Ok(ws_json)) = (
                                    serde_json::to_string(&items),
                                    serde_json::to_string(&cur_url),
                                    serde_json::to_string(&space_search_mode),
                                    serde_json::to_string(&active_ws_id),
                                ) {
                                    let _ = wv.evaluate_script(&format!("window.__ZEN_OPEN_SPOTLIGHT && window.__ZEN_OPEN_SPOTLIGHT({json},{new_tab},{url_json},{mode_json},{ws_json});"));
                                }
                            }
                        } else if new_tab {
                            let active_ws_id = state.active_workspace.clone();
                            let pkey = profile_key_for(&state, &active_ws_id);
                            let tab = state.alloc_tab("statra://newtab".into(), "New Tab".into(), incognito);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, "statra://newtab", incognito, &pkey, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                let _ = wv.focus();
                                tab_views.insert(tab.id, wv);
                            }
                            spawned_view = true;
                            save_session = true;
                        }
                        if !spawned_view {
                            needs_full_ui = false;
                            needs_layout = false;
                        }
                        }
                    }
                    AppEvent::OpenIncognitoWindow => {
                        if let Ok(exe) = std::env::current_exe() {
                            let _ = std::process::Command::new(exe).arg("--incognito").spawn();
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenInNewWindow { url, close_tab_id } => {
                        if let Ok(exe) = std::env::current_exe() {
                            let mut cmd = std::process::Command::new(exe);
                            cmd.arg("--new-window");
                            if let Some(ref u) = url {
                                if !u.trim().is_empty() {
                                    cmd.arg(u);
                                }
                            }
                            let _ = cmd.spawn();
                        }
                        if let Some(cid) = close_tab_id {
                            if state.tabs.len() > 1 && state.tabs.iter().any(|t| t.id == cid) {
                                state.tabs.retain(|t| t.id != cid);
                                state.mru_order.retain(|&id| id != cid);
                                tab_views.remove(&cid);
                                if state.split_tab == Some(cid) {
                                    state.split_tab = None;
                                }
                                if state.active_tab == Some(cid) {
                                    state.active_tab = state
                                        .mru_order
                                        .iter()
                                        .copied()
                                        .find(|&id| state.tabs.iter().any(|t| t.id == id))
                                        .or_else(|| state.workspace_tabs().first().map(|t| t.id))
                                        .or_else(|| state.tabs.first().map(|t| t.id));
                                }
                                save_session = true;
                            } else {
                                needs_full_ui = false;
                                needs_layout = false;
                            }
                        } else {
                            needs_full_ui = false;
                            needs_layout = false;
                        }
                    }
                    AppEvent::OpenExternalUrl { url, title } => {
                        let active_ws = state.active_workspace.clone();
                        let pkey = profile_key_for(&state, &active_ws);
                        let opened = state.alloc_tab(url.clone(), title, state.incognito);
                        let cfg = storage.shield_for(&extract_host(&url));
                        if let Ok(wv) = spawn_tab_view(
                            opened.id,
                            &url,
                            state.incognito,
                            &pkey,
                            &profiles_dir,
                            &mut web_contexts,
                            &storage.data.network,
                            &cfg,
                            &shields,
                            &mod_mgr,
                        ) {
                            let _ = wv.focus();
                            tab_views.insert(opened.id, wv);
                        }
                        state.active_tab = Some(opened.id);
                        state.touch_mru(opened.id);
                        window.set_minimized(false);
                        window.set_focus();
                        save_session = true;
                    }
                    AppEvent::NewDownloadTab { url } => {
                        let prev_active = state.active_tab;
                        let active_ws = state.active_workspace.clone();
                        let pkey = profile_key_for(&state, &active_ws);
                        let dl_tab = state.alloc_tab(url.clone(), "Downloading...".into(), state.incognito);
                        download_only_tabs.insert(dl_tab.id);
                        pending_dl_close_tabs.insert(dl_tab.id);
                        let cfg = storage.shield_for(&extract_host(&url));
                        if let Ok(wv) = spawn_tab_view(
                            dl_tab.id,
                            &url,
                            state.incognito,
                            &pkey,
                            &profiles_dir,
                            &mut web_contexts,
                            &storage.data.network,
                            &cfg,
                            &shields,
                            &mod_mgr,
                        ) {
                            let _ = wv.set_visible(false);
                            tab_views.insert(dl_tab.id, wv);
                        }
                        if let Some(pid) = prev_active {
                            state.active_tab = Some(pid);
                            state.touch_mru(pid);
                        }
                        needs_layout = true;
                        needs_full_ui = false;
                    }
                    AppEvent::SyncTabUrl { tab_id, url, title } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab_id) {
                            let mut changed = false;
                            if (url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://"))
                                && url != "about:blank"
                                && t.url != url
                            {
                                t.url = url;
                                changed = true;
                            }
                            if !title.trim().is_empty() && t.title != title {
                                t.title = title;
                            }
                            if changed {
                                save_session = true;
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::VerifyTabLoad { tab_id, expected_url } => {
                        if let Some(t) = state.tabs.iter().find(|t| t.id == tab_id) {
                            if t.loading {
                                if let Some(wv) = tab_views.get(&tab_id) {
                                    let cur_u = wv.url().unwrap_or_default();
                                    if cur_u.is_empty() || cur_u == "about:blank" {
                                        let _ = wv.load_url(&expected_url);
                                    }
                                }
                            }
                        }
                        needs_layout = false;
                        needs_full_ui = false;
                    }
                    AppEvent::CycleSwitcher => {
                        if last_cycle_at.elapsed() >= Duration::from_millis(90) {
                        last_cycle_at = Instant::now();
                        let mru = state.mru_filtered_tabs(
                            storage.data.cycle_other_spaces,
                            storage.data.cycle_unloaded_tabs,
                        );
                        if mru.len() >= 2 {
                            if !storage.data.alt_tab_switcher_enabled {
                                let target_id = mru[1].id;
                                let _ = proxy.send_event(AppEvent::SwitchTab { id: target_id });
                            } else {
                                let first_open = !switcher_active;
                                if first_open {
                                    switcher_active = true;
                                    switcher_index = 1;
                                    switcher_ids = mru.iter().map(|t| t.id).collect();
                                } else {
                                    switcher_index = (switcher_index + 1) % mru.len();
                                }
                                if let Some(active_id) = state.active_tab {
                                    if let Some(wv) = tab_views.get(&active_id) {
                                        if first_open {
                                            capture_native_tab_preview(active_id, wv, &proxy);
                                            let _ = wv.focus();
                                        }
                                        if let Ok(json) = serde_json::to_string(&mru) {
                                            let _ = wv.evaluate_script(&format!(
                                                "window.__ZEN_SHOW_SWITCHER({json},{switcher_index});"
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                        }
                    }
                    AppEvent::CommitSwitcher => {
                        #[cfg(target_os = "windows")]
                        let modifier_still_held = edge_ram::is_vk_down(0x11) || edge_ram::is_vk_down(0x12);
                        #[cfg(not(target_os = "windows"))]
                        let modifier_still_held = false;
                        if switcher_active && !modifier_still_held {
                            switcher_active = false;
                            if let Some(active_id) = state.active_tab {
                                if let Some(wv) = tab_views.get(&active_id) {
                                    let _ = wv.evaluate_script("window.__ZEN_HIDE_SWITCHER();");
                                }
                            }
                            if let Some(&target_id) = switcher_ids.get(switcher_index) {
                                let _ = proxy.send_event(AppEvent::SwitchTab { id: target_id });
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::CancelSwitcher => {
                        switcher_active = false;
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenSettings { section } => {
                        let sec = if section.is_empty() { "general".to_string() } else { section };
                        if let Some(existing) = state
                            .workspace_tabs()
                            .into_iter()
                            .find(|t| t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings"))
                        {
                            state.active_tab = Some(existing.id);
                            state.touch_mru(existing.id);
                            if !tab_views.contains_key(&existing.id) {
                                if let Some(t) = state.tabs.iter_mut().find(|t| t.id == existing.id) {
                                    t.unloaded = false;
                                }
                                let cfg = SiteShieldConfig::default();
                                if let Ok(wv) = spawn_tab_view(
                                    existing.id, "statra://settings", false, "shared", &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(existing.id, wv);
                                }
                                pending_settings_section = Some(sec.clone());
                            }
                            if let Ok(sec_json) = serde_json::to_string(&sec) {
                                if let Some(wv) = tab_views.get(&existing.id) {
                                    let _ = wv.evaluate_script(&format!(
                                        "window.__ZEN_SETTINGS_SECTION({sec_json});"
                                    ));
                                }
                            }
                        } else {
                            let tab = state.alloc_tab("statra://settings".into(), "Statra Settings".into(), false);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, "statra://settings", false, "shared", &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                            pending_settings_section = Some(sec);
                        }
                    }
                    AppEvent::NewTab { url, private } => {
                        let clean = normalize_url(&url, &storage.data.search_engine);
                        let is_ext_url = clean.starts_with("chrome-extension://")
                            || clean.starts_with("edge-extension://")
                            || clean.starts_with("moz-extension://")
                            || clean.contains("__statra_ext=");
                        let pkey = if !private && !state.incognito && is_ext_url && storage.data.prefs.share_extension_account_across_spaces {
                            "shared".to_string()
                        } else {
                            profile_key_for(&state, &state.active_workspace)
                        };
                        if clean.starts_with("statra://flags") || clean.starts_with("zen://flags") {
                            let _ = proxy.send_event(AppEvent::OpenSettings { section: "advanced".into() });
                        } else if clean.starts_with("statra://extensions") || clean.starts_with("zen://extensions") {
                            let _ = proxy.send_event(AppEvent::OpenSettings { section: "ai_ext".into() });
                        } else if clean.starts_with("chrome-extension://") || clean.starts_with("edge-extension://") {
                            let ext_host = clean
                                .split("://")
                                .nth(1)
                                .and_then(|rest| rest.split('/').next())
                                .unwrap_or("")
                                .to_ascii_lowercase();
                            let title = storage
                                .data
                                .extensions
                                .iter()
                                .find(|e| {
                                    resolve_extension_native_id(e)
                                        .map(|nid| nid == ext_host)
                                        .unwrap_or(false)
                                })
                                .map(|e| e.name.clone())
                                .unwrap_or_else(|| "Extension".to_string());
                            let tab = state.alloc_tab(clean.clone(), title, private);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, &clean, private, &pkey, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                        } else if clean.starts_with("statra://") || clean.starts_with("zen://") {
                            let title = if clean.starts_with("statra://settings") || clean.starts_with("zen://settings") { "Statra Settings" } else if clean.starts_with("statra://pdf") { clean.split('#').nth(1).and_then(|u| u.split('?').next()).and_then(|u| u.rsplit('/').next()).filter(|s| !s.is_empty()).unwrap_or("Statra PDF") } else { "New Tab" };
                            let tab = state.alloc_tab(clean.clone(), title.into(), private);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, &clean, private, &pkey, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                        } else {
                            let host0 = extract_host(&clean);
                            let cfg = storage.shield_for(&host0);
                            let (stripped_url, n_stripped) = shields.strip_tracking_params(&clean, &cfg);
                            let final_url = shields.maybe_upgrade_https(&stripped_url, &cfg);
                            let host = extract_host(&final_url);
                            let tab = state.alloc_tab(final_url.clone(), host.clone(), private);
                            for _ in 0..n_stripped { shields.record_block(tab.id); }
                            if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab.id) {
                                t.loading = true;
                            }
                            if !private {
                                storage.add_history(host, final_url.clone());
                            }
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, &final_url, private, &pkey, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::SwitchTab { id } => {
                        switcher_active = false;
                        let prev_tab_opt = state.active_tab.filter(|&pid| pid != id);
                        if page_fullscreen {
                            page_fullscreen = false;
                            if !window_fullscreen {
                                window.set_fullscreen(None);
                            }
                        }
                        let tab_info = if let Some(tab) = state.tabs.iter_mut().find(|t| t.id == id) {
                            let info = (tab.unloaded, tab.url.clone(), tab.private, tab.workspace_id.clone());
                            tab.unloaded = false;
                            Some(info)
                        } else {
                            None
                        };
                        if let Some((needs_wake, url, private, ws_id)) = tab_info {
                            // If switching to a tab in another Space (e.g. from cross-space Alt+Tab), switch Space too
                            state.active_workspace = ws_id.clone();
                            if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == ws_id) {
                                ws.unloaded = false;
                            }
                            state.active_tab = Some(id);
                            state.touch_mru(id);
                            if state.split_tab == Some(id) {
                                state.split_tab = None;
                            }
                            let _ = needs_wake;
                            if !tab_views.contains_key(&id) {
                                let pkey = profile_key_for(&state, &ws_id);
                                let cfg = storage.shield_for(&extract_host(&url));
                                if let Ok(wv) = spawn_tab_view(
                                    id, &url, private, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(id, wv);
                                }
                            }
                            if let Some(wv) = tab_views.get(&id) {
                                let _ = wv.focus();
                            }
                            // Throttled preview capture (max once per 30s per tab) so switching tabs stays instantaneous
                            if let Some(prev_id) = prev_tab_opt {
                                let now_inst = std::time::Instant::now();
                                let should_cap = last_preview_capture
                                    .get(&prev_id)
                                    .map(|t| now_inst.duration_since(*t).as_secs() >= 30)
                                    .unwrap_or(true);
                                if should_cap {
                                    if let Some(prev_wv) = tab_views.get(&prev_id) {
                                        last_preview_capture.insert(prev_id, now_inst);
                                        capture_native_tab_preview(prev_id, prev_wv, &proxy);
                                    }
                                }
                            }
                        }
                    }
                    AppEvent::CloseTab { id } => {
                        if let Some(t) = state.tabs.iter().find(|t| t.id == id).cloned() {
                            if !(t.url.starts_with("statra://") || t.url.starts_with("zen://")) {
                                state.closed_tabs.push(SavedTab {
                                    workspace_id: t.workspace_id,
                                    title: t.title,
                                    url: t.url,
                                    private: t.private,
                                    pinned: t.pinned,
                                    folder_id: t.folder_id,
                                    essential_id: t.essential_id,
                                });
                            }
                        }
                        state.tabs.retain(|t| t.id != id);
                        state.mru_order.retain(|x| *x != id);
                        tab_views.remove(&id);
                        if state.split_tab == Some(id) {
                            state.split_tab = None;
                        }
                        if state.active_tab == Some(id) {
                            if storage.data.vivaldi.close_tab_activation == "mru" {
                                let ws_ids: Vec<u64> = state.workspace_tabs().iter().map(|t| t.id).collect();
                                state.active_tab = state.mru_order.iter().copied().find(|x| ws_ids.contains(x))
                                    .or_else(|| ws_ids.last().copied());
                            } else {
                                state.active_tab = state.workspace_tabs().last().map(|t| t.id);
                            }
                            if let Some(next_id) = state.active_tab {
                                if !tab_views.contains_key(&next_id) {
                                    let wake = state.tabs.iter_mut().find(|t| t.id == next_id).map(|t| {
                                        t.unloaded = false;
                                        if t.url.starts_with("http://") || t.url.starts_with("https://") { t.loading = true; }
                                        (t.url.clone(), t.private, t.workspace_id.clone())
                                    });
                                    if let Some((url, private, ws_id)) = wake {
                                        let pkey = profile_key_for(&state, &ws_id);
                                        let cfg = storage.shield_for(&extract_host(&url));
                                        if let Ok(wv) = spawn_tab_view(
                                            next_id, &url, private, &pkey, &profiles_dir,
                                            &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                        ) {
                                            tab_views.insert(next_id, wv);
                                        }
                                    }
                                }
                            }
                        }
                        last_close_tab_at = Instant::now();
                        save_session = true;
                    }
                    AppEvent::ReopenClosedTab => {
                        if last_reopen_tab_at.elapsed() < Duration::from_millis(200) {
                            needs_full_ui = false;
                            needs_layout = false;
                        } else {
                        last_reopen_tab_at = Instant::now();
                        if let Some(last) = state.closed_tabs.pop() {
                            let pkey = profile_key_for(&state, &last.workspace_id);
                            let cfg = storage.shield_for(&extract_host(&last.url));
                            let tab = state.alloc_tab_in(
                                last.workspace_id, last.url.clone(), last.title, last.private, false, last.pinned, last.folder_id,
                            );
                            if let Some(eid) = last.essential_id {
                                if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab.id) {
                                    t.essential_id = Some(eid);
                                }
                            }
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, &last.url, last.private, &pkey, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                            save_session = true;
                        }
                        }
                    }
                    AppEvent::ClearWorkspaceTabs => {
                        let ws = state.active_workspace.clone();
                        let to_remove: Vec<u64> = state
                            .tabs
                            .iter()
                            .filter(|t| t.workspace_id == ws && !t.pinned && !(t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings")))
                            .map(|t| t.id)
                            .collect();
                        for id in to_remove {
                            tab_views.remove(&id);
                            state.mru_order.retain(|x| *x != id);
                        }
                        state.tabs.retain(|t| t.workspace_id != ws || t.pinned || (t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings")));
                        state.split_tab = None;
                        if state.workspace_tabs().is_empty() {
                            let nt = state.alloc_tab("statra://newtab".into(), "New Tab".into(), false);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                nt.id, "statra://newtab", false, "shared", &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(nt.id, wv);
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::TogglePin { id } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                            t.pinned = !t.pinned;
                        }
                        save_session = true;
                    }
                    AppEvent::AddToEssentials { id } => {
                        if let Some(t) = state.tabs.iter().find(|t| t.id == id).cloned() {
                            if !(t.url.starts_with("statra://") || t.url.starts_with("zen://")) && state.essentials.len() < 12 {
                                let icon = t.title.chars().take(2).collect::<String>().to_uppercase();
                                state.essentials.push(Essential {
                                    id: format!("ess-{}", chrono::Utc::now().timestamp_millis()),
                                    title: t.title,
                                    url: t.url,
                                    icon,
                                });
                                save_session = true;
                            }
                        }
                    }
                    AppEvent::RenameTab { id, title } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                            t.title = title;
                        }
                        save_session = true;
                    }
                    AppEvent::CreateFolder { name } => {
                        let fid = format!("fld-{}", state.folders.len() + 1);
                        state.folders.push(TabFolder {
                            id: fid,
                            workspace_id: state.active_workspace.clone(),
                            name,
                            collapsed: false,
                        });
                        save_session = true;
                    }
                    AppEvent::ToggleFolder { id } => {
                        if let Some(f) = state.folders.iter_mut().find(|f| f.id == id) {
                            f.collapsed = !f.collapsed;
                        }
                        save_session = true;
                    }
                    AppEvent::MoveTabToFolder { tab_id, folder_id } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.folder_id = folder_id;
                        }
                        save_session = true;
                    }
                    AppEvent::Navigate { url } => {
                        let clean = normalize_url(&url, &storage.data.search_engine);
                        let clean_lower = clean.to_ascii_lowercase();
                        let pkey = profile_key_for(&state, &state.active_workspace);
                        if clean_lower.starts_with("mailto:")
                            || clean_lower.starts_with("tel:")
                            || clean_lower.starts_with("sms:")
                            || clean_lower.starts_with("magnet:")
                            || clean_lower.starts_with("geo:")
                        {
                            if !clean.bytes().any(|b| b < 0x20 || b == 0x7f) {
                                #[cfg(target_os = "windows")]
                                {
                                    use std::os::windows::process::CommandExt;
                                    let _ = std::process::Command::new("rundll32.exe")
                                        .args(["url.dll,FileProtocolHandler", &clean])
                                        .creation_flags(0x08000000)
                                        .spawn();
                                }
                            }
                            #[cfg(target_os = "macos")]
                            {
                                let _ = std::process::Command::new("open").arg(&clean).spawn();
                            }
                            #[cfg(all(unix, not(target_os = "macos")))]
                            {
                                let _ = std::process::Command::new("xdg-open").arg(&clean).spawn();
                            }
                            needs_layout = false;
                        } else if clean_lower.starts_with("data:")
                            || clean_lower.starts_with("blob:")
                            || clean_lower.starts_with("view-source:")
                            || clean_lower.starts_with("ftp://")
                            || clean_lower == "about:blank"
                        {
                            let cfg = SiteShieldConfig::default();
                            if let Some(id) = state.active_tab {
                                let was_internal = state
                                    .tabs
                                    .iter()
                                    .find(|t| t.id == id)
                                    .map(|t| (t.url.starts_with("statra://") || t.url.starts_with("zen://")) || t.unloaded)
                                    .unwrap_or(false);
                                if was_internal || !tab_views.contains_key(&id) {
                                    tab_views.remove(&id);
                                    if let Ok(wv) = spawn_tab_view(
                                        id, &clean, false, &pkey, &profiles_dir,
                                        &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                    ) {
                                        tab_views.insert(id, wv);
                                    }
                                } else if let Some(wv) = tab_views.get(&id) {
                                    let _ = wv.load_url(&clean);
                                }
                                if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                                    t.url = clean.clone();
                                    t.title = clean.chars().take(48).collect();
                                    t.loading = false;
                                    t.unloaded = false;
                                }
                                save_session = true;
                            }
                        } else if clean.starts_with("statra://flags") || clean.starts_with("zen://flags") {
                            let _ = proxy.send_event(AppEvent::OpenSettings { section: "advanced".into() });
                        } else if clean.starts_with("statra://extensions") || clean.starts_with("zen://extensions") {
                            let _ = proxy.send_event(AppEvent::OpenSettings { section: "ai_ext".into() });
                        } else if clean.starts_with("statra://") || clean.starts_with("zen://") {
                            let title = if clean.starts_with("statra://settings") || clean.starts_with("zen://settings") { "Statra Settings" } else if clean.starts_with("statra://pdf") { clean.split('#').nth(1).and_then(|u| u.split('?').next()).and_then(|u| u.rsplit('/').next()).filter(|s| !s.is_empty()).unwrap_or("Statra PDF") } else { "New Tab" };
                            let cfg = SiteShieldConfig::default();
                            if let Some(id) = state.active_tab {
                                tab_views.remove(&id);
                                if let Ok(wv) = spawn_tab_view(
                                    id, &clean, false, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(id, wv);
                                }
                                if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                                    t.url = clean.clone();
                                    t.title = title.into();
                                    t.loading = false;
                                    t.unloaded = false;
                                }
                                save_session = true;
                            } else {
                                let tab = state.alloc_tab(clean.clone(), title.into(), false);
                                if let Ok(wv) = spawn_tab_view(
                                    tab.id, &clean, false, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(tab.id, wv);
                                }
                                save_session = true;
                            }
                        } else {
                            let host = extract_host(&clean);
                            let cfg = storage.shield_for(&host);
                            if shields.should_block_navigation(&clean, &clean, &cfg) {
                                if let Some(id) = state.active_tab {
                                    shields.record_block(id);
                                }
                            } else {
                                let (stripped_url, n_stripped) = shields.strip_tracking_params(&clean, &cfg);
                                let final_url = shields.maybe_upgrade_https(&stripped_url, &cfg);
                                let host = extract_host(&final_url);
                                if let Some(id) = state.active_tab {
                                    let was_internal = state
                                        .tabs
                                        .iter()
                                        .find(|t| t.id == id)
                                        .map(|t| (t.url.starts_with("statra://") || t.url.starts_with("zen://")) || t.unloaded)
                                        .unwrap_or(false);
                                    shields.reset_tab(id);
                                    for _ in 0..n_stripped { shields.record_block(id); }
                                    if was_internal || !tab_views.contains_key(&id) {
                                        tab_views.remove(&id);
                                        if let Ok(wv) = spawn_tab_view(
                                            id, &final_url, false, &pkey, &profiles_dir,
                                            &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                        ) {
                                            tab_views.insert(id, wv);
                                        }
                                    } else if let Some(wv) = tab_views.get(&id) {
                                        let _ = wv.load_url(&final_url);
                                    }
                                    if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                                        t.url = final_url.clone();
                                        t.title = host.clone();
                                        t.loading = true;
                                        t.unloaded = false;
                                        t.can_go_back = true;
                                        if !t.private {
                                            storage.add_history(host, final_url);
                                        }
                                    }
                                }
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::Back => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                let _ = wv.evaluate_script("history.back()");
                            }
                            if let Some(t) = state.active_tab_mut() {
                                t.can_go_forward = true;
                            }
                        }
                    }
                    AppEvent::Forward => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                let _ = wv.evaluate_script("history.forward()");
                            }
                        }
                    }
                    AppEvent::Reload => {
                        if let Some(id) = state.active_tab {
                            shields.reset_tab(id);
                            let tab_meta = state.tabs.iter_mut().find(|t| t.id == id).map(|t| {
                                t.loading = true;
                                t.unloaded = false;
                                (t.url.clone(), t.private, t.workspace_id.clone())
                            });
                            if let Some(wv) = tab_views.get(&id) {
                                if let Some((ref target_url, _, _)) = tab_meta {
                                    if target_url.starts_with("http://") || target_url.starts_with("https://") {
                                        if let Ok(uj) = serde_json::to_string(target_url) {
                                            let _ = wv.evaluate_script(&format!(
                                                "if(!location.href||location.href==='about:blank')location.href={uj};else location.reload();"
                                            ));
                                        } else {
                                            let _ = wv.evaluate_script("location.reload()");
                                        }
                                    } else {
                                        let _ = wv.evaluate_script("location.reload()");
                                    }
                                } else {
                                    let _ = wv.evaluate_script("location.reload()");
                                }
                                needs_layout = false;
                            } else if let Some((url, private, ws_id)) = tab_meta {
                                let pkey = profile_key_for(&state, &ws_id);
                                let cfg = storage.shield_for(&extract_host(&url));
                                if let Ok(wv) = spawn_tab_view(
                                    id, &url, private, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(id, wv);
                                }
                                needs_layout = true;
                            }
                        } else {
                            needs_layout = false;
                        }
                    }
                    AppEvent::SwitchWorkspace { id } => {
                        state.active_workspace = id.clone();
                        state.split_tab = None;
                        if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == id) {
                            ws.unloaded = false;
                        }
                        if let Some(first) = state.workspace_tabs().first().cloned() {
                            state.active_tab = Some(first.id);
                            state.touch_mru(first.id);
                            if !tab_views.contains_key(&first.id) {
                                if let Some(t) = state.tabs.iter_mut().find(|t| t.id == first.id) {
                                    t.unloaded = false;
                                }
                                let pkey = profile_key_for(&state, &id);
                                let cfg = storage.shield_for(&extract_host(&first.url));
                                if let Ok(wv) = spawn_tab_view(
                                    first.id, &first.url, first.private, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(first.id, wv);
                                }
                            }
                        } else {
                            let tab = state.alloc_tab("statra://newtab".into(), "New Tab".into(), false);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, "statra://newtab", false, "shared", &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::CreateWorkspace { name, icon, color, isolated_account, search_ui_mode } => {
                        if !incognito && state.workspaces.len() < MAX_WORKSPACES {
                            let slug = name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
                            let ws_id = if slug.is_empty() || state.workspaces.iter().any(|w| w.id == slug) {
                                format!("space-{}", state.workspaces.len() + 1)
                            } else {
                                slug
                            };
                            let ws_icon = if icon.trim().is_empty() { "✨".to_string() } else { icon };
                            let ws_search_mode = search_ui_mode.filter(|m| matches!(m.as_str(), "ask" | "floating" | "newtab")).unwrap_or_else(|| "ask".to_string());
                            state.workspaces.push(Workspace {
                                id: ws_id.clone(),
                                name,
                                icon: ws_icon,
                                accent: color.clone(),
                                gradient: make_gradient(&color),
                                isolated_account,
                                search_ui_mode: ws_search_mode,
                                unloaded: false,
                            });
                            let pk = profile_key_for(&state, &ws_id);
                            state.active_workspace = ws_id;
                            let tab = state.alloc_tab("statra://newtab".into(), "New Tab".into(), false);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                tab.id, "statra://newtab", false, &pk, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(tab.id, wv);
                            }
                            save_session = true;
                        }
                    }
                    AppEvent::SetSpaceSearchMode { id, mode } => {
                        let clean_mode = match mode.as_str() {
                            "floating" | "newtab" | "ask" => mode,
                            _ => "ask".to_string(),
                        };
                        if id == "__all__" {
                            for ws in state.workspaces.iter_mut() {
                                ws.search_ui_mode = clean_mode.clone();
                            }
                        } else {
                            let target_id = if id.is_empty() { state.active_workspace.clone() } else { id };
                            if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == target_id) {
                                ws.search_ui_mode = clean_mode.clone();
                            }
                        }
                        save_session = true;
                        last_sidebar_json.clear();
                    }
                    AppEvent::UpdateWorkspace { id, name, icon, color, isolated_account, search_ui_mode } => {
                        let mut iso_changed = false;
                        let mut ws_label = name.clone();
                        if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == id) {
                            iso_changed = ws.isolated_account != isolated_account;
                            ws.name = name;
                            ws.icon = icon;
                            ws.accent = color.clone();
                            ws.gradient = make_gradient(&color);
                            ws.isolated_account = isolated_account;
                            if let Some(m) = search_ui_mode {
                                if matches!(m.as_str(), "ask" | "floating" | "newtab") {
                                    ws.search_ui_mode = m;
                                }
                            }
                            ws_label = ws.name.clone();
                        }
                        if iso_changed {
                            let new_pk = profile_key_for(&state, &id);
                            let respawn_list: Vec<(u64, String, bool)> = state
                                .tabs
                                .iter()
                                .filter(|t| {
                                    t.workspace_id == id
                                        && !t.unloaded
                                        && !t.url.starts_with("statra://settings")
                                        && !t.url.starts_with("zen://settings")
                                })
                                .map(|t| (t.id, t.url.clone(), t.private))
                                .collect();
                            for (tid, turl, tpriv) in respawn_list {
                                tab_views.remove(&tid);
                                let cfg = storage.shield_for(&extract_host(&turl));
                                if let Ok(wv) = spawn_tab_view(
                                    tid, &turl, tpriv, &new_pk, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(tid, wv);
                                }
                            }
                            if let Some(aid) = state.active_tab {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let msg = if isolated_account {
                                        format!("{} now uses its own separate Gmail & cookie session.", ws_label)
                                    } else {
                                        format!("{} now uses the shared account session.", ws_label)
                                    };
                                    if let (Ok(tj), Ok(mj)) = (serde_json::to_string("Space Account Updated"), serde_json::to_string(&msg)) {
                                        let _ = wv.evaluate_script(&format!("window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST({tj},{mj});"));
                                    }
                                }
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::DeleteWorkspace { id } => {
                        if state.workspaces.len() > 1 {
                            let drop_ids: Vec<u64> = state.tabs.iter().filter(|t| t.workspace_id == id).map(|t| t.id).collect();
                            for tid in drop_ids {
                                tab_views.remove(&tid);
                                state.mru_order.retain(|x| *x != tid);
                            }
                            state.tabs.retain(|t| t.workspace_id != id);
                            state.workspaces.retain(|w| w.id != id);
                            if state.active_workspace == id {
                                state.active_workspace = state.workspaces[0].id.clone();
                                state.active_tab = state.workspace_tabs().first().map(|t| t.id);
                            }
                            save_session = true;
                        }
                    }
                    AppEvent::UnloadSpace { id } => {
                        for t in state.tabs.iter_mut().filter(|t| t.workspace_id == id && !(t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings"))) {
                            t.unloaded = true;
                            t.playing_audio = false;
                            tab_views.remove(&t.id);
                            if state.split_tab == Some(t.id) {
                                state.split_tab = None;
                            }
                        }
                        if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == id) {
                            ws.unloaded = true;
                        }
                    }
                    AppEvent::CompactPeek { peek } => {
                        if state.compact_peek != peek {
                            state.compact_peek = peek;
                            let expanded_sz = if storage.data.vivaldi.tab_position == "top" || storage.data.vivaldi.tab_position == "bottom" { horiz_bar_height(&storage.data.vivaldi) } else { effective_sidebar_width(&storage.data.vivaldi) };
                            let desired_w = if state.compact_mode && !state.compact_peek { COMPACT_HANDLE_WIDTH } else { expanded_sz };
                            anim_from_w = current_sb_w;
                            anim_to_w = desired_w;
                            anim_start = Some(Instant::now());
                            let _ = sidebar.evaluate_script(&format!("window.__ZEN_SET_COMPACT({},{},false);", state.compact_mode, state.compact_peek));
                            let (_, fdt) = effective_frame_dt(cached_display_hz, storage.data.prefs.target_fps);
            *control_flow = ControlFlow::WaitUntil(Instant::now() + fdt);
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ToggleCompact => {
                        state.compact_mode = !state.compact_mode;
                        state.compact_peek = false;
                        let expanded_sz = if storage.data.vivaldi.tab_position == "top" || storage.data.vivaldi.tab_position == "bottom" { horiz_bar_height(&storage.data.vivaldi) } else { effective_sidebar_width(&storage.data.vivaldi) };
                        let desired_w = if state.compact_mode { COMPACT_HANDLE_WIDTH } else { expanded_sz };
                        if state.compact_mode {
                            sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
                        }
                        anim_from_w = current_sb_w;
                        anim_to_w = desired_w;
                        anim_start = Some(Instant::now());
                        let _ = sidebar.evaluate_script(&format!("window.__ZEN_SET_COMPACT({},{},false);", state.compact_mode, state.compact_peek));
                        let (_, fdt) = effective_frame_dt(cached_display_hz, storage.data.prefs.target_fps);
            *control_flow = ControlFlow::WaitUntil(Instant::now() + fdt);
                        last_sidebar_json.clear();
                        save_session = true;
                        needs_full_ui = true;
                        needs_layout = false;
                    }
                    AppEvent::SetCompactMode { active } => {
                        if state.compact_mode != active || state.compact_peek {
                            state.compact_mode = active;
                            state.compact_peek = false;
                            let expanded_sz = if storage.data.vivaldi.tab_position == "top" || storage.data.vivaldi.tab_position == "bottom" { horiz_bar_height(&storage.data.vivaldi) } else { effective_sidebar_width(&storage.data.vivaldi) };
                            let desired_w = if state.compact_mode { COMPACT_HANDLE_WIDTH } else { expanded_sz };
                            if state.compact_mode {
                                sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
                            }
                            anim_from_w = current_sb_w;
                            anim_to_w = desired_w;
                            anim_start = Some(Instant::now());
                            let _ = sidebar.evaluate_script(&format!("window.__ZEN_SET_COMPACT({},{},false);", state.compact_mode, state.compact_peek));
                            let (_, fdt) = effective_frame_dt(cached_display_hz, storage.data.prefs.target_fps);
            *control_flow = ControlFlow::WaitUntil(Instant::now() + fdt);
                            last_sidebar_json.clear();
                            save_session = true;
                        }
                        needs_full_ui = true;
                        needs_layout = false;
                    }
                    AppEvent::UpdateStatusChanged { status } => {
                        let show_pill = status.state == "downloading" || status.state == "ready";
                        if show_pill {
                            if let (Some(aid), Ok(sj)) = (state.active_tab, serde_json::to_string(&status)) {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let _ = wv.evaluate_script(&format!(
                                        "window.__STATRA_UPDATE_TOAST && window.__STATRA_UPDATE_TOAST({sj});"
                                    ));
                                }
                            }
                        }
                        state.update_status = status;
                        last_sidebar_json.clear();
                        needs_full_ui = true;
                        needs_layout = false;
                    }
                    AppEvent::CheckForUpdates => {
                        let upd_proxy = proxy.clone();
                        let updates_dir = storage.root.join("updates");
                        std::thread::spawn(move || {
                            updater::run_silent_auto_update(updates_dir, move |status| {
                                let _ = upd_proxy.send_event(AppEvent::UpdateStatusChanged { status });
                            });
                        });
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::WindowMinimize => {
                        window.set_minimized(true);
                        edge_ram::trim_browser_tree_ram(true);
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::WindowToggleMaximize => {
                        window.set_maximized(!window.is_maximized());
                        needs_full_ui = false;
                        needs_layout = true;
                    }
                    AppEvent::WindowClose => {
                        tts_ctrl.stop();
                        sync_live_urls_into_state(&mut state, &tab_views);
                state.snapshot_to_storage(&mut storage);
                        storage.cleanup_incognito();
                        *control_flow = ControlFlow::Exit;
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::WindowDrag => {
                        let _ = window.drag_window();
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ToggleSplit => {
                        if state.split_tab.is_some() {
                            state.split_tab = None;
                        } else {
                            state.split_tab = state.workspace_tabs().into_iter().find(|t| Some(t.id) != state.active_tab && !t.unloaded).map(|t| t.id);
                        }
                    }
                    AppEvent::ToggleMod { id } => mod_mgr.toggle_mod(&id),
                    AppEvent::AddMod { name, description, css } => mod_mgr.add_custom_mod(name, description, css),
                    AppEvent::EditModCss { id, css } => mod_mgr.update_mod_css(&id, css),
                    AppEvent::UpdateModPref { id, key, value } => mod_mgr.update_mod_pref(&id, &key, value),
                    AppEvent::ResetMod { id } => mod_mgr.reset_mod(&id),
                    AppEvent::ResetAllMods => mod_mgr.reset_all_mods(),
                    AppEvent::DeleteMod { id } => mod_mgr.delete_custom_mod(&id),
                    AppEvent::ToggleUnload { id } => {
                        let wake_info = if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                            if t.unloaded {
                                t.unloaded = false;
                                Some((t.url.clone(), t.private, t.workspace_id.clone()))
                            } else {
                                t.unloaded = true;
                                t.playing_audio = false;
                                tab_views.remove(&id);
                                if state.split_tab == Some(id) { state.split_tab = None; }
                                None
                            }
                        } else {
                            None
                        };
                        if let Some((url, private, ws_id)) = wake_info {
                            if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == ws_id) { ws.unloaded = false; }
                            let pkey = profile_key_for(&state, &ws_id);
                            let cfg = storage.shield_for(&extract_host(&url));
                            if let Ok(wv) = spawn_tab_view(
                                id, &url, private, &pkey, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(id, wv);
                            }
                        }
                    }
                    AppEvent::ToggleMute { id } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                            t.muted = !t.muted;
                            let muted = t.muted;
                            if let Some(wv) = tab_views.get(&id) {
                                let _ = wv.evaluate_script(&format!("document.querySelectorAll('audio,video').forEach(m => m.muted = {muted});"));
                            }
                        }
                    }
                    AppEvent::ToggleBookmark => {
                        if let Some(t) = state.active_tab_ref() {
                            storage.toggle_bookmark(t.title.clone(), t.url.clone());
                        }
                    }
                    AppEvent::ClearHistory => storage.clear_history(),
                    AppEvent::DeletePassword { id } => {
                        storage.data.passwords.retain(|p| p.id != id);
                        storage.save();
                        last_sidebar_json.clear();
                    }
                    AppEvent::ImportBrowserData {
                        engine,
                        browser_name,
                        source_path,
                        bookmarks,
                        history,
                        pinned,
                        extensions,
                        passwords,
                    } => {
                        let opts = importer::ImportOptions {
                            bookmarks,
                            history,
                            pinned,
                            extensions,
                            passwords,
                        };
                        let summary = importer::import_from_source(
                            &engine,
                            &browser_name,
                            &source_path,
                            &opts,
                            &mut storage,
                            &mut state,
                            &mut mod_mgr,
                        );
                        if let Ok(sum_json) = serde_json::to_string(&summary) {
                            for t in &state.tabs {
                                if t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings") || t.url.starts_with("statra://welcome") {
                                    if let Some(wv) = tab_views.get(&t.id) {
                                        let _ = wv.evaluate_script(&format!(
                                            "window.__ZEN_IMPORT_STATUS && window.__ZEN_IMPORT_STATUS({sum_json});"
                                        ));
                                    }
                                }
                            }
                        }
                        last_sidebar_json.clear();
                    }
                    AppEvent::ImportMultipleBrowsers {
                        sources,
                        bookmarks,
                        history,
                        pinned,
                        extensions,
                        passwords,
                    } => {
                        let opts = importer::ImportOptions {
                            bookmarks,
                            history,
                            pinned,
                            extensions,
                            passwords,
                        };
                        let mut total = importer::ImportSummary {
                            ok: true,
                            browser: String::new(),
                            ..Default::default()
                        };
                        let mut names: Vec<String> = Vec::new();
                        for src in sources {
                            let s = importer::import_from_source(
                                &src.engine,
                                &src.browser_name,
                                &src.source_path,
                                &opts,
                                &mut storage,
                                &mut state,
                                &mut mod_mgr,
                            );
                            if s.ok {
                                names.push(src.browser_name);
                                total.bookmarks += s.bookmarks;
                                total.history += s.history;
                                total.pinned += s.pinned;
                                total.extensions += s.extensions;
                                total.passwords += s.passwords;
                            }
                        }
                        total.browser = if names.is_empty() {
                            "Selected Browsers".into()
                        } else {
                            names.join(" + ")
                        };
                        total.ok = !names.is_empty();
                        total.message = format!(
                            "Imported from {}: {} bookmarks, {} history, {} pinned, {} extensions, {} passwords",
                            total.browser, total.bookmarks, total.history, total.pinned, total.extensions, total.passwords
                        );
                        if let Ok(sum_json) = serde_json::to_string(&total) {
                            for t in &state.tabs {
                                if t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings") || t.url.starts_with("statra://welcome") {
                                    if let Some(wv) = tab_views.get(&t.id) {
                                        let _ = wv.evaluate_script(&format!(
                                            "window.__ZEN_IMPORT_STATUS && window.__ZEN_IMPORT_STATUS({sum_json});"
                                        ));
                                    }
                                }
                            }
                        }
                        last_sidebar_json.clear();
                    }
                    AppEvent::ImportPasswordsCsvText { content, label } => {
                        let src_name = if label.trim().is_empty() { "Passwords CSV".into() } else { label };
                        let summary = importer::import_passwords_csv_text(&content, &src_name, &mut storage);
                        if let Ok(sum_json) = serde_json::to_string(&summary) {
                            for t in &state.tabs {
                                if t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings") || t.url.starts_with("statra://welcome") {
                                    if let Some(wv) = tab_views.get(&t.id) {
                                        let _ = wv.evaluate_script(&format!(
                                            "window.__ZEN_IMPORT_STATUS && window.__ZEN_IMPORT_STATUS({sum_json});"
                                        ));
                                    }
                                }
                            }
                        }
                        last_sidebar_json.clear();
                    }
                    AppEvent::InstallWebStoreExtension { ext_id, title } => {
                        let clean_id: String = ext_id.chars().filter(|c| c.is_ascii_alphanumeric()).take(48).collect();
                        let label = if title.trim().is_empty() { clean_id.clone() } else { title };
                        if clean_id.len() >= 16 {
                            let dl_proxy = proxy.clone();
                            let _ = proxy.send_event(AppEvent::ShowToast {
                                title: "Downloading Extension…".into(),
                                msg: format!("Fetching {label} from Chrome Web Store…"),
                            });
                            std::thread::spawn(move || {
                                let dl_dir = dirs::download_dir()
                                    .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
                                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                                let _ = std::fs::create_dir_all(&dl_dir);
                                let out_path = dl_dir.join(format!("{clean_id}.crx"));
                                let crx_url = build_crx_download_url(&clean_id);
                                if download_url_robust(&crx_url, &out_path, 100) {
                                    let _ = dl_proxy.send_event(AppEvent::InstallExtension {
                                        path: out_path.to_string_lossy().to_string(),
                                    });
                                } else {
                                    let _ = dl_proxy.send_event(AppEvent::ShowToast {
                                        title: "Extension Download Failed".into(),
                                        msg: format!("Could not fetch CRX for {label}. Check network or try importing a local .crx/.zip."),
                                    });
                                }
                            });
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::InstallFirefoxAddon { slug, title } => {
                        let clean_slug: String = slug
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                            .take(80)
                            .collect();
                        let label = if title.trim().is_empty() { clean_slug.clone() } else { title };
                        if !clean_slug.is_empty() {
                            let dl_proxy = proxy.clone();
                            let _ = proxy.send_event(AppEvent::ShowToast {
                                title: "Downloading Add-on…".into(),
                                msg: format!("Fetching {label} from Firefox Add-ons…"),
                            });
                            std::thread::spawn(move || {
                                let dl_dir = dirs::download_dir()
                                    .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
                                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                                let _ = std::fs::create_dir_all(&dl_dir);
                                let out_path = dl_dir.join(format!("{clean_slug}.xpi"));
                                let xpi_url = format!(
                                    "https://addons.mozilla.org/firefox/downloads/latest/{clean_slug}/latest.xpi"
                                );
                                if download_url_robust(&xpi_url, &out_path, 100) {
                                    let _ = dl_proxy.send_event(AppEvent::InstallExtension {
                                        path: out_path.to_string_lossy().to_string(),
                                    });
                                } else {
                                    let _ = dl_proxy.send_event(AppEvent::ShowToast {
                                        title: "Add-on Download Failed".into(),
                                        msg: format!("Could not fetch XPI for {label}. Check network or try importing a local .xpi/.zip."),
                                    });
                                }
                            });
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ShowToast { title, msg } => {
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                if let (Ok(tj), Ok(mj)) = (serde_json::to_string(&title), serde_json::to_string(&msg)) {
                                    let _ = wv.evaluate_script(&format!(
                                        "window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST({tj},{mj});"
                                    ));
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::FindInPage { query } => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                let q = serde_json::to_string(&query).unwrap_or_else(|_| String::from("\"\""));
                                let _ = wv.evaluate_script(&format!("window.find({q});"));
                            }
                        }
                    }
                    AppEvent::Zoom { delta } => {
                        if let Some(t) = state.active_tab_mut() {
                            t.zoom = if delta < -10.0 {
                                1.0
                            } else {
                                (((t.zoom + delta) * 100.0).round() / 100.0).clamp(0.25, 4.0)
                            };
                            let z = t.zoom;
                            let id = t.id;
                            let is_pdf = t.url.starts_with("statra://pdf");
                            if let Some(wv) = tab_views.get(&id) {
                                if is_pdf {
                                    let _ = wv.zoom(1.0);
                                    let _ = wv.evaluate_script(&format!(
                                        "window.__STATRA_PDF_ZOOM && window.__STATRA_PDF_ZOOM({delta});"
                                    ));
                                } else {
                                    let _ = wv.zoom(z);
                                    let _ = wv.evaluate_script(&format!(
                                        "window.__STATRA_SHOW_ZOOM_HUD && window.__STATRA_SHOW_ZOOM_HUD({z:.2});"
                                    ));
                                }
                            }
                        }
                    }
                    AppEvent::SetWorkspaceColor { color } => {
                        if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == state.active_workspace) {
                            ws.accent = color.clone();
                            ws.gradient = make_gradient(&color);
                        }
                        save_session = true;
                    }
                    AppEvent::SetTheme { theme, accent } => {
                        storage.data.theme_preset = theme;
                        if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == state.active_workspace) {
                            ws.accent = accent.clone();
                            ws.gradient = make_gradient(&accent);
                        }
                        if let Ok(tb_json) = serde_json::to_string(&theme_border_css(&storage)) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_THEME_BORDER && window.__ZEN_SET_THEME_BORDER({tb_json});"));
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::SetUiFont { font } => { storage.data.ui_font = font; storage.save(); }
                    AppEvent::SetSearchEngine { engine } => storage.set_search_engine(engine),
                    AppEvent::SetAnimMs { ms } => storage.set_sidebar_anim_ms(ms),
                    AppEvent::SetRestoreSession { enabled } => { storage.data.restore_session = enabled; storage.save(); }
                    AppEvent::SetAltTabSwitcher { enabled } => { storage.data.alt_tab_switcher_enabled = enabled; storage.save(); }
                    AppEvent::SetCycleOptions { other_spaces, unloaded } => {
                        storage.data.cycle_other_spaces = other_spaces;
                        storage.data.cycle_unloaded_tabs = unloaded;
                        storage.save();
                    }
                    AppEvent::UpdateNetwork { network } => { storage.data.network = network; storage.save(); }
                    AppEvent::UpdateAiTts { ai, tts } => {
                        storage.data.ai = ai;
                        storage.data.tts = tts;
                        storage.save();
                    }
                    AppEvent::UpdateSync { sync } => {
                        storage.data.sync = sync;
                        storage.save();
                    }
                    AppEvent::SyncNow => {
                        sync_live_urls_into_state(&mut state, &tab_views);
                state.snapshot_to_storage(&mut storage);
                        let data_clone = storage.data.clone();
                        let sync_cfg = storage.data.sync.clone();
                        let tx = proxy.clone();
                        state.sync_status = "Syncing to cloud...".into();
                        std::thread::spawn(move || {
                            match tts_ai_sync::cloud_sync_upload(&data_clone, &sync_cfg) {
                                Ok((fid, msg)) => { let _ = tx.send_event(AppEvent::SyncDone { file_id: fid, msg }); }
                                Err(e) => { let _ = tx.send_event(AppEvent::SyncError { msg: e }); }
                            }
                        });
                    }
                    AppEvent::SyncRestore => {
                        let sync_cfg = storage.data.sync.clone();
                        let tx = proxy.clone();
                        state.sync_status = "Restoring from cloud...".into();
                        std::thread::spawn(move || {
                            match tts_ai_sync::cloud_sync_restore(&sync_cfg) {
                                Ok(data) => { let _ = tx.send_event(AppEvent::SyncRestored { data: Box::new(data) }); }
                                Err(e) => { let _ = tx.send_event(AppEvent::SyncError { msg: e }); }
                            }
                        });
                    }
                    AppEvent::SyncDone { file_id, msg } => {
                        if file_id != "local" {
                            storage.data.sync.remote_file_id = file_id;
                        }
                        storage.data.sync.last_synced = chrono::Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
                        storage.save();
                        state.sync_status = msg;
                    }
                    AppEvent::SyncError { msg } => {
                        state.sync_status = format!("Error: {msg}");
                    }
                    AppEvent::SyncLoginAndShift { sync } => {
                        storage.data.sync = sync.clone();
                        storage.save();
                        sync_live_urls_into_state(&mut state, &tab_views);
                state.snapshot_to_storage(&mut storage);
                        let data_clone = storage.data.clone();
                        let tx = proxy.clone();
                        state.sync_status = "Signing in & checking cloud backup...".into();
                        std::thread::spawn(move || {
                            match tts_ai_sync::cloud_sync_discover_and_restore(&sync) {
                                Ok(Some((fid, mut restored))) => {
                                    restored.sync = sync.clone();
                                    restored.sync.remote_file_id = fid;
                                    restored.sync.last_synced = chrono::Utc::now().format("%Y-%m-%d %H:%M UTC").to_string();
                                    let _ = tx.send_event(AppEvent::SyncRestored { data: Box::new(restored) });
                                }
                                Ok(None) => {
                                    match tts_ai_sync::cloud_sync_upload(&data_clone, &sync) {
                                        Ok((fid, msg)) => { let _ = tx.send_event(AppEvent::SyncDone { file_id: fid, msg }); }
                                        Err(e) => { let _ = tx.send_event(AppEvent::SyncError { msg: e }); }
                                    }
                                }
                                Err(e) => { let _ = tx.send_event(AppEvent::SyncError { msg: e }); }
                            }
                        });
                    }
                    AppEvent::SyncRestored { data } => {
                        let keep_sync = storage.data.sync.clone();
                        let include_tabs = keep_sync.include_tabs;
                        let mut next_data = *data;
                        if next_data.sync.token.trim().is_empty() {
                            next_data.sync = keep_sync;
                        }
                        next_data.onboarding_completed = true;
                        storage.data = next_data;
                        storage.save();
                        allow_ext_incog_flag.store(storage.data.prefs.allow_extensions_in_incognito, Ordering::Relaxed);
                        block_yt_shorts_flag.store(storage.data.block_yt_shorts, Ordering::Relaxed);
                        tab_views.clear();
                        state = BrowserState::from_storage(&storage);
                        if include_tabs && !storage.data.saved_tabs.is_empty() {
                            let saved_tabs = storage.data.saved_tabs.clone();
                            let active_ws = state.active_workspace.clone();
                            let mut spawned_active = false;
                            for st in saved_tabs {
                                let is_cur_ws = st.workspace_id == active_ws;
                                let should_load_now = is_cur_ws && !spawned_active;
                                let mut tab = state.alloc_tab_in(
                                    st.workspace_id.clone(),
                                    st.url.clone(),
                                    st.title.clone(),
                                    false,
                                    !should_load_now,
                                    st.pinned,
                                    st.folder_id.clone(),
                                );
                                if let Some(t) = state.tabs.iter_mut().find(|x| x.id == tab.id) {
                                    t.essential_id = st.essential_id.clone();
                                    tab.essential_id = st.essential_id.clone();
                                }
                                if should_load_now {
                                    let pkey = profile_key_for(&state, &st.workspace_id);
                                    let cfg = storage.shield_for(&extract_host(&st.url));
                                    if let Ok(wv) = spawn_tab_view(
                                        tab.id, &st.url, false, &pkey, &profiles_dir,
                                        &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                    ) {
                                        tab_views.insert(tab.id, wv);
                                        spawned_active = true;
                                    }
                                }
                            }
                        }
                        if state.active_tab.is_none() {
                            let nt = state.alloc_tab("statra://newtab".into(), "New Tab".into(), false);
                            let pk = profile_key_for(&state, &state.active_workspace);
                            let cfg = SiteShieldConfig::default();
                            if let Ok(wv) = spawn_tab_view(
                                nt.id, "statra://newtab", false, &pk, &profiles_dir,
                                &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                            ) {
                                tab_views.insert(nt.id, wv);
                            }
                        }
                        state.sync_status = if include_tabs {
                            "Browser shifted automatically with all spaces, bookmarks, settings & tabs!".into()
                        } else {
                            "Browser shifted automatically with all spaces, bookmarks & settings (without old tabs)!".into()
                        };
                        last_sidebar_json.clear();
                        needs_layout = true;
                    }
                    AppEvent::ReadAloud { text } => {
                        let chunks = tts_ai_sync::split_sentences(&text);
                        if !chunks.is_empty() {
                            tts_ctrl.stop();
                            if let Ok(mut c) = tts_ctrl.chunks.lock() { *c = chunks.clone(); }
                            if let Ok(mut i) = tts_ctrl.index.lock() { *i = 0; }
                            state.tts_playing = true;
                            let gen = tts_ctrl.generation.fetch_add(1, Ordering::SeqCst) + 1;
                            let ctrl = tts_ctrl.clone();
                            let root = storage.root.clone();
                            let cfg = storage.data.tts.clone();
                            let tx = proxy.clone();
                            std::thread::spawn(move || {
                                let total = chunks.len();
                                let mut idx = 0usize;
                                while idx < total {
                                    if ctrl.generation.load(Ordering::SeqCst) != gen { return; }
                                    if let Ok(mut ii) = ctrl.index.lock() { *ii = idx; }
                                    let chunk_txt = chunks[idx].clone();
                                    let _ = tx.send_event(AppEvent::TtsProgressUpdate {
                                        progress: TtsProgress {
                                            active: true,
                                            paused: false,
                                            index: idx,
                                            total,
                                            text: chunk_txt.clone(),
                                            voice: cfg.edge_voice.clone(),
                                            using_fallback: false,
                                        },
                                    });
                                    match ctrl.play_chunk_edge(gen, &root, &chunk_txt, &cfg) {
                                        Ok(true) => { idx += 1; }
                                        _ => {
                                            let _ = tx.send_event(AppEvent::TtsFallbackChunks { chunks, index: idx });
                                            return;
                                        }
                                    }
                                }
                                if ctrl.generation.load(Ordering::SeqCst) == gen {
                                    let _ = tx.send_event(AppEvent::TtsProgressUpdate {
                                        progress: TtsProgress {
                                            active: false, paused: false, index: 0, total,
                                            text: String::new(), voice: cfg.edge_voice, using_fallback: false,
                                        },
                                    });
                                }
                            });
                        }
                        needs_layout = false;
                    }
                    AppEvent::ReadActivePage => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                let rate: f64 = {
                                    let s = storage.data.tts.rate.trim();
                                    if let Some(pct_str) = s.strip_suffix('%') {
                                        let pct = pct_str.trim().parse::<f64>().unwrap_or(0.0);
                                        (1.0 + pct / 100.0).clamp(0.5, 3.0)
                                    } else {
                                        s.parse::<f64>().unwrap_or(1.0).clamp(0.5, 3.0)
                                    }
                                };
                                let voice_json = serde_json::to_string(&storage.data.tts.edge_voice).unwrap_or_else(|_| "\"\"".into());
                                let script = format!(
                                    "if(window.__STATRA_READ_ALOUD_TOGGLE){{window.__STATRA_READ_ALOUD_TOGGLE({{rate:{rate},voice:{voice_json}}});}}else if(window.ipc){{window.ipc.postMessage(JSON.stringify({{cmd:'read_aloud', text:(document.body.innerText||'').trim().slice(0,2200)}}));}}"
                                );
                                let _ = wv.evaluate_script(&script);
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::RaAutonextArm { config } => {
                        if let Some(id) = state.active_tab {
                            if config.is_empty() {
                                ra_autonext_tabs.remove(&id);
                            } else {
                                ra_autonext_tabs.insert(id, config);
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::RaStateChanged { active } => {
                        state.tts_playing = active;
                        needs_layout = false;
                    }
                    AppEvent::TtsFallback { text } => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                if let Ok(js_txt) = serde_json::to_string(&text) {
                                    let _ = wv.evaluate_script(&format!("window.__ZEN_SPEAK_FALLBACK({js_txt});"));
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::AskAi { prompt } => {
                        let cfg = storage.data.ai.clone();
                        let tx = proxy.clone();
                        std::thread::spawn(move || {
                            let res = tts_ai_sync::run_ai_prompt(&prompt, &cfg).unwrap_or_else(|e| e);
                            let _ = tx.send_event(AppEvent::AiResult { title: "Statra AI".into(), body: res });
                        });
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::SummarizeActivePage => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                let prov_json = serde_json::to_string(&storage.data.ai.provider).unwrap_or_else(|_| "\"gemini\"".into());
                                let active_model = if !storage.data.ai.model.trim().is_empty() {
                                    storage.data.ai.model.as_str()
                                } else {
                                    storage.data.ai.ollama_model.as_str()
                                };
                                let model_json = serde_json::to_string(active_model).unwrap_or_else(|_| "\"gemini-2.5-flash\"".into());
                                let _ = wv.evaluate_script(&format!(
                                    "if(window.__STATRA_OPEN_AI_HUB){{window.__STATRA_OPEN_AI_HUB({{provider:{prov_json},model:{model_json}}});}}else{{window.__ZEN_SHOW_TOAST('Statra AI Summary','Summarizing page...'); if(window.ipc) window.ipc.postMessage(JSON.stringify({{cmd:'ask_ai', prompt:'Summarize this webpage in 4 crisp bullet points:\\n\\n'+(document.body.innerText||'').trim().slice(0,4000)}}));}}"
                                ));
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::AiResult { title, body } => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                if let (Ok(tj), Ok(bj)) = (serde_json::to_string(&title), serde_json::to_string(&body)) {
                                    let _ = wv.evaluate_script(&format!(
                                        "if(window.__STATRA_AI_HUB_RESULT && window.__STATRA_AI_HUB_RESULT({tj},{bj})){{}}else if(window.__ZEN_SHOW_TOAST){{window.__ZEN_SHOW_TOAST({tj},{bj});}}"
                                    ));
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::UpdateShield { host, config } => {
                        storage.set_shield_for(host, config.clone());
                        if let Some(t) = state.active_tab_ref() {
                            if !(t.url.starts_with("statra://") || t.url.starts_with("zen://")) {
                                let id = t.id;
                                let url = t.url.clone();
                                let private = t.private;
                                let pkey = profile_key_for(&state, &t.workspace_id);
                                tab_views.remove(&id);
                                shields.reset_tab(id);
                                if let Ok(wv) = spawn_tab_view(
                                    id, &url, private, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &config, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(id, wv);
                                }
                            }
                        }
                    }
                    AppEvent::ShieldBlocked { tab_id } => {
                        let id = if tab_id == 0 { state.active_tab.unwrap_or(0) } else { tab_id };
                        shields.record_block(id);
                        if Some(id) == state.active_tab {
                            let count = shields.count_for(id);
                            let _ = sidebar.evaluate_script(&format!(
                                "var el=document.getElementById('shield-count');if(el)el.textContent='{count}';"
                            ));
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::TabAudio { tab_id, playing } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab_id) { t.playing_audio = playing; }
                    }
                    AppEvent::PageStarted { tab_id, url } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.loading = true;
                            if (url.starts_with("http://") || url.starts_with("https://")) && t.url != url {
                                t.url = url.clone();
                                let h = extract_host(&url);
                                if !h.is_empty() {
                                    t.title = h;
                                }
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::PageLoaded { tab_id } => {
                        if let (Some(wv), Some(t)) = (tab_views.get(&tab_id), state.tabs.iter().find(|t| t.id == tab_id)) {
                            wv2_purge_search_engine_cookies(wv, &t.url);
                            let pkey = profile_key_for(&state, &t.workspace_id);
                            let allow_this_profile = (!t.private && !state.incognito) || storage.data.prefs.allow_extensions_in_incognito;
                            if allow_this_profile && synced_wv2_profiles.insert(pkey) {
                                wv2_sync_all_extensions(wv, &storage.data.extensions, &proxy);
                            }
                        }
                        let host = if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.loading = false;
                            extract_host(&t.url)
                        } else {
                            String::new()
                        };
                        if state.active_tab == Some(tab_id) {
                            if let Some(wv) = tab_views.get(&tab_id) {
                                capture_native_tab_preview(tab_id, wv, &proxy);
                            }
                        }
                        {
                            let trim_p = proxy.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(Duration::from_secs(4));
                                let _ = trim_p.send_event(AppEvent::SoftRamTrimAfterLoad);
                            });
                        }
                        if let Some(wv) = tab_views.get(&tab_id) {
                            if let Ok(sc_json) = serde_json::to_string(&storage.data.shortcuts) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_SHORTCUTS({sc_json});"));
                                if let Ok(tb_json) = serde_json::to_string(&theme_border_css(&storage)) {
                                    let _ = wv.evaluate_script(&format!("window.__ZEN_SET_THEME_BORDER && window.__ZEN_SET_THEME_BORDER({tb_json});"));
                                }
                            }
                            if let Ok(viv_json) = serde_json::to_string(&storage.data.vivaldi) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_VIVALDI && window.__ZEN_SET_VIVALDI({viv_json});"));
                            if let Ok(g_json) = serde_json::to_string(&storage.data.gestures) {
                                let _ = wv.evaluate_script(&format!("window.__STATRA_SET_GESTURES && window.__STATRA_SET_GESTURES({g_json});"));
                            }
                            if let Ok(ex_json) = serde_json::to_string(&storage.data.extensions) {
                                let _ = wv.evaluate_script(&format!("window.__STATRA_SET_INSTALLED_EXTS && window.__STATRA_SET_INSTALLED_EXTS({ex_json});"));
                            }
                                let (efps, _) = effective_frame_dt(cached_display_hz, storage.data.prefs.target_fps);
                                let show_hover_wc = !(storage.data.vivaldi.tab_position == "top" && !state.compact_mode);
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_SCROLL_FPS && window.__ZEN_SET_SCROLL_FPS({efps},{});window.__STATRA_SET_HOVER_WC && window.__STATRA_SET_HOVER_WC({show_hover_wc});", storage.data.prefs.smooth_scroll));
                            }
                            let ext_css = storage.combined_extensions_css(&host);
                            if let Ok(css_json) = serde_json::to_string(&ext_css) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_APPLY_EXT_CSS({css_json});"));
                            }
                            if let Some(ra_cfg) = ra_autonext_tabs.remove(&tab_id) {
                                if let Ok(escaped_cfg) = serde_json::to_string(&ra_cfg) {
                                    let _ = wv.evaluate_script(&format!(
                                        "setTimeout(function(){{if(window.__STATRA_READ_ALOUD_AUTOSTART)window.__STATRA_READ_ALOUD_AUTOSTART({escaped_cfg});}},650);"
                                    ));
                                }
                            }
                        }
                    }
                    AppEvent::DownloadStarted { tab_id, filename, url, path } => {
                        state.downloading_active = true;
                        let dl_info = serde_json::json!({ "state": "downloading", "filename": filename, "path": path });
                        if tab_id == 999_999 {
                            glance_view = None;
                            glance_url = None;
                            needs_layout = true;
                        }
                        let url_low = url.to_ascii_lowercase();
                        let is_blank_dl_tab = tab_id != 0
                            && tab_id != 999_999
                            && state.tabs.len() > 1
                            && (download_only_tabs.contains(&tab_id)
                                || state.tabs.iter().find(|t| t.id == tab_id).map(|t| {
                                    let tu = t.url.to_ascii_lowercase();
                                    let tt = t.title.trim().to_ascii_lowercase();
                                    let host = extract_host(&t.url).to_ascii_lowercase();
                                    t.loading
                                        || tt.is_empty()
                                        || tt == "new tab"
                                        || tt == "about:blank"
                                        || tt == "downloading..."
                                        || (!host.is_empty() && tt == host)
                                        || tu == "about:blank"
                                        || tu.contains("contribution.usercontent.google.com")
                                        || tu.contains("usercontent.google.com")
                                        || tu.contains("objects.githubusercontent.com")
                                        || tu.contains("release-assets.githubusercontent.com")
                                        || tu.contains("export=download")
                                        || tu.contains("download=1")
                                        || tu == url_low
                                        || tu.ends_with(".zip")
                                        || tu.ends_with(".7z")
                                        || tu.ends_with(".rar")
                                        || tu.ends_with(".exe")
                                        || tu.ends_with(".msi")
                                        || tu.ends_with(".dmg")
                                        || tu.ends_with(".appimage")
                                }).unwrap_or(false));
                        if is_blank_dl_tab {
                            pending_dl_close.insert(url.clone(), tab_id);
                            pending_dl_close_tabs.insert(tab_id);
                            if let Some(wv) = tab_views.get(&tab_id) {
                                let _ = wv.set_visible(false);
                            }
                            if state.active_tab == Some(tab_id) {
                                let prev_id = state
                                    .mru_order
                                    .iter()
                                    .copied()
                                    .find(|&id| id != tab_id && !download_only_tabs.contains(&id) && state.tabs.iter().any(|t| t.id == id))
                                    .or_else(|| state.workspace_tabs().iter().find(|t| t.id != tab_id && !download_only_tabs.contains(&t.id)).map(|t| t.id))
                                    .or_else(|| state.tabs.iter().find(|t| t.id != tab_id).map(|t| t.id));
                                if let Some(pid) = prev_id {
                                    state.active_tab = Some(pid);
                                    state.touch_mru(pid);
                                    if let Some(wv) = tab_views.get(&pid) {
                                        let _ = wv.focus();
                                    }
                                    needs_layout = true;
                                    needs_full_ui = true;
                                }
                            }
                        }
                        let method_str = if path.to_ascii_lowercase().ends_with(".crx")
                            || path.to_ascii_lowercase().ends_with(".xpi")
                            || path.to_ascii_lowercase().ends_with(".user.js")
                        {
                            "Extension Auto-Install".to_string()
                        } else {
                            "WebView2 Stream".to_string()
                        };
                        if let Some(old_flag) = dl_monitors.remove(&url) {
                            old_flag.store(true, Ordering::Relaxed);
                        }
                        let mon_stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
                        dl_monitors.insert(url.clone(), mon_stop.clone());
                        spawn_download_monitor(url.clone(), path.clone(), method_str.clone(), proxy.clone(), mon_stop);
                        storage.downloads.insert(0, DownloadItem {
                            filename,
                            url,
                            path,
                            status: "Downloading...".into(),
                            downloaded_bytes: 0,
                            total_bytes: 0,
                            speed_bps: 0,
                            eta_secs: 0,
                            method: method_str,
                        });
                        storage.save_downloads();
                        let _ = sidebar.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({dl_info});"));
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                let _ = wv.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({dl_info});"));
                            }
                        }
                    }
                    AppEvent::DownloadProgress { url, downloaded_bytes, total_bytes, speed_bps, eta_secs, method } => {
                        let mut live_payload: Option<serde_json::Value> = None;
                        if let Some(d) = storage.downloads.iter_mut().find(|d| d.url == url) {
                            if d.status.contains("Downloading") || d.status.contains("Retrying") {
                                d.downloaded_bytes = downloaded_bytes;
                                if total_bytes > 0 {
                                    d.total_bytes = total_bytes;
                                }
                                d.speed_bps = speed_bps;
                                d.eta_secs = eta_secs;
                                if !method.is_empty() {
                                    d.method = method.clone();
                                }
                                live_payload = Some(serde_json::json!({
                                    "state": "downloading",
                                    "url": d.url,
                                    "filename": d.filename,
                                    "status": d.status,
                                    "downloaded_bytes": d.downloaded_bytes,
                                    "total_bytes": d.total_bytes,
                                    "speed_bps": d.speed_bps,
                                    "eta_secs": d.eta_secs,
                                    "method": d.method,
                                }));
                            }
                        }
                        if let Some(payload) = live_payload {
                            let _ = sidebar.evaluate_script(&format!(
                                "window.__STATRA_DL_PROGRESS && window.__STATRA_DL_PROGRESS({payload});"
                            ));
                        }
                        needs_layout = false;
                        needs_full_ui = false;
                    }
                    AppEvent::DownloadCompleted { tab_id, url, success } => {
                        if let Some(flag) = dl_monitors.remove(&url) {
                            flag.store(true, Ordering::Relaxed);
                        }
                        let dl_tab_to_close = if tab_id != 0 && pending_dl_close_tabs.remove(&tab_id) {
                            pending_dl_close.remove(&url);
                            Some(tab_id)
                        } else if let Some(tid) = pending_dl_close.remove(&url) {
                            pending_dl_close_tabs.remove(&tid);
                            Some(tid)
                        } else if tab_id != 0 && download_only_tabs.contains(&tab_id) {
                            Some(tab_id)
                        } else {
                            None
                        };
                        if let Some(dl_tab_id) = dl_tab_to_close {
                            download_only_tabs.remove(&dl_tab_id);
                            if state.tabs.len() > 1 && state.tabs.iter().any(|t| t.id == dl_tab_id) {
                                state.tabs.retain(|t| t.id != dl_tab_id);
                                state.mru_order.retain(|&id| id != dl_tab_id);
                                tab_views.remove(&dl_tab_id);
                                if state.split_tab == Some(dl_tab_id) {
                                    state.split_tab = None;
                                }
                                if state.active_tab == Some(dl_tab_id) {
                                    let next_id = state
                                        .mru_order
                                        .iter()
                                        .copied()
                                        .find(|&id| state.tabs.iter().any(|t| t.id == id))
                                        .or_else(|| state.workspace_tabs().first().map(|t| t.id))
                                        .or_else(|| state.tabs.first().map(|t| t.id));
                                    state.active_tab = next_id;
                                    if let Some(nid) = next_id {
                                        if let Some(wv) = tab_views.get(&nid) {
                                            let _ = wv.focus();
                                        }
                                    }
                                }
                                needs_layout = true;
                                needs_full_ui = true;
                                save_session = true;
                            }
                        }
                        let mut auto_ext_path: Option<String> = None;
                        let mut fallback_job: Option<(String, String, bool)> = None;
                        let mut done_name = String::from("File");
                        if let Some(d) = storage.downloads.iter_mut().find(|d| d.url == url) {
                            done_name = d.filename.clone();
                            let low = d.path.to_ascii_lowercase();
                            let is_ext = low.ends_with(".crx") || low.ends_with(".xpi") || low.ends_with(".user.js");
                            if success {
                                d.status = "Completed".into();
                                if let Ok(meta) = std::fs::metadata(&d.path) {
                                    d.downloaded_bytes = meta.len();
                                    d.total_bytes = meta.len().max(d.total_bytes);
                                }
                                d.speed_bps = 0;
                                d.eta_secs = 0;
                                if is_ext {
                                    auto_ext_path = Some(d.path.clone());
                                }
                            } else if (url.starts_with("http://") || url.starts_with("https://")) && !d.status.contains("Fallback") {
                                d.status = "Retrying (Fallback)...".into();
                                fallback_job = Some((d.filename.clone(), d.path.clone(), is_ext));
                            } else {
                                d.status = "Failed".into();
                            }
                        }
                        if let Some((fname, fpath, is_ext)) = fallback_job {
                            let _ = proxy.send_event(AppEvent::RustFallbackDownload {
                                url,
                                filename: fname,
                                path: fpath,
                                auto_install: is_ext,
                            });
                        } else {
                            state.downloading_active = storage.downloads.iter().any(|d| d.status.contains("Downloading") || d.status.contains("Retrying"));
                        storage.save_downloads();
                            if let Some(aid) = state.active_tab {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let dl_path = storage.downloads.iter().find(|d| d.url == url).map(|d| d.path.clone()).unwrap_or_default();
                                    let info = serde_json::json!({
                                        "state": if success { "done" } else { "failed" },
                                        "filename": done_name,
                                        "path": dl_path
                                    });
                                    let _ = wv.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({info});"));
                                }
                            }
                            let sb_done = serde_json::json!({
                                "state": if success { "done" } else { "failed" },
                                "filename": done_name
                            });
                            let _ = sidebar.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({sb_done});"));
                            if let Some(ext_p) = auto_ext_path {
                                let _ = proxy.send_event(AppEvent::InstallExtension { path: ext_p });
                            }
                        }
                    }
                    AppEvent::PauseDownload { url } => {
                        if let Some(flag) = dl_monitors.remove(&url) {
                            flag.store(true, Ordering::Relaxed);
                        }
                        if let Some(d) = storage.downloads.iter_mut().find(|d| d.url == url) {
                            if d.status.contains("Downloading") || d.status.contains("Retrying") {
                                d.status = "Paused".into();
                                d.speed_bps = 0;
                                d.eta_secs = 0;
                            }
                        }
                        state.downloading_active = storage.downloads.iter().any(|d| d.status.contains("Downloading") || d.status.contains("Retrying"));
                        storage.save_downloads();
                        needs_layout = false;
                    }
                    AppEvent::ResumeDownload { url } => {
                        let mut resume_job: Option<(String, String, bool)> = None;
                        if let Some(d) = storage.downloads.iter_mut().find(|d| d.url == url) {
                            d.status = "Downloading...".into();
                            let low = d.path.to_ascii_lowercase();
                            let is_ext = low.ends_with(".crx") || low.ends_with(".xpi") || low.ends_with(".user.js");
                            resume_job = Some((d.filename.clone(), d.path.clone(), is_ext));
                        }
                        storage.save_downloads();
                        if let Some((fname, fpath, is_ext)) = resume_job {
                            if url.starts_with("http://") || url.starts_with("https://") {
                                let _ = proxy.send_event(AppEvent::RustFallbackDownload {
                                    url,
                                    filename: fname,
                                    path: fpath,
                                    auto_install: is_ext,
                                });
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::CancelDownload { url } => {
                        if let Some(flag) = dl_monitors.remove(&url) {
                            flag.store(true, Ordering::Relaxed);
                        }
                        let mut cancel_name = String::from("Download");
                        if let Some(d) = storage.downloads.iter_mut().find(|d| d.url == url) {
                            cancel_name = d.filename.clone();
                            d.status = "Canceled".into();
                            d.speed_bps = 0;
                            d.eta_secs = 0;
                        }
                        if let Some(dl_tab_id) = pending_dl_close.remove(&url) {
                            pending_dl_close_tabs.remove(&dl_tab_id);
                            download_only_tabs.remove(&dl_tab_id);
                            if state.tabs.len() > 1 && state.tabs.iter().any(|t| t.id == dl_tab_id) {
                                state.tabs.retain(|t| t.id != dl_tab_id);
                                state.mru_order.retain(|&id| id != dl_tab_id);
                                tab_views.remove(&dl_tab_id);
                                if state.split_tab == Some(dl_tab_id) {
                                    state.split_tab = None;
                                }
                                if state.active_tab == Some(dl_tab_id) {
                                    state.active_tab = state.mru_order.iter().copied()
                                        .find(|&id| state.tabs.iter().any(|t| t.id == id))
                                        .or_else(|| state.tabs.first().map(|t| t.id));
                                }
                                needs_layout = true;
                            }
                        }
                        state.downloading_active = storage.downloads.iter().any(|d| d.status.contains("Downloading") || d.status.contains("Retrying"));
                        storage.save_downloads();
                        let cancel_info = serde_json::json!({ "state": "failed", "filename": format!("Canceled: {cancel_name}") });
                        let _ = sidebar.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({cancel_info});"));
                    }
                    AppEvent::RustFallbackDownload { url, filename, path, auto_install } => {
                        state.downloading_active = true;
                        let fb_method = if auto_install {
                            "Extension Auto-Install".to_string()
                        } else {
                            "Rust Direct (curl)".to_string()
                        };
                        if let Some(old_flag) = dl_monitors.remove(&url) {
                            old_flag.store(true, Ordering::Relaxed);
                        }
                        let mon_stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
                        dl_monitors.insert(url.clone(), mon_stop.clone());
                        spawn_download_monitor(url.clone(), path.clone(), fb_method.clone(), proxy.clone(), mon_stop);
                        if let Some(d) = storage.downloads.iter_mut().find(|d| d.url == url) {
                            d.status = "Downloading (Fallback)...".into();
                            d.method = fb_method;
                        } else {
                            storage.downloads.insert(0, DownloadItem {
                                filename: filename.clone(),
                                url: url.clone(),
                                path: path.clone(),
                                status: "Downloading (Fallback)...".into(),
                                downloaded_bytes: 0,
                                total_bytes: 0,
                                speed_bps: 0,
                                eta_secs: 0,
                                method: fb_method,
                            });
                        }
                        let fb_info = serde_json::json!({ "state": "downloading", "filename": filename, "path": path });
                        let _ = sidebar.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({fb_info});"));
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                let _ = wv.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({fb_info});"));
                            }
                        }
                        let dl_proxy = proxy.clone();
                        std::thread::spawn(move || {
                            let out_p = std::path::PathBuf::from(&path);
                            let min_bytes = if auto_install || filename.to_ascii_lowercase().ends_with(".crx") {
                                100
                            } else {
                                1
                            };
                            let ok = if let Some(ext_id) = extract_chrome_ext_id(&url, &filename) {
                                let canonical_crx = build_crx_download_url(&ext_id);
                                download_url_robust(&canonical_crx, &out_p, 100)
                                    || download_url_robust(&url, &out_p, min_bytes)
                            } else {
                                download_url_robust(&url, &out_p, min_bytes)
                            };
                            let _ = dl_proxy.send_event(AppEvent::FallbackDownloadDone {
                                url,
                                path,
                                filename,
                                success: ok,
                                auto_install,
                            });
                        });
                        needs_layout = false;
                    }
                    AppEvent::FallbackDownloadDone { url, path, filename, success, auto_install } => {
                        if let Some(flag) = dl_monitors.remove(&url) {
                            flag.store(true, Ordering::Relaxed);
                        }
                        if let Some(d) = storage.downloads.iter_mut().find(|d| d.url == url) {
                            d.status = if success { "Completed".into() } else { "Failed".into() };
                            if success {
                                if let Ok(meta) = std::fs::metadata(&d.path) {
                                    d.downloaded_bytes = meta.len();
                                    d.total_bytes = meta.len().max(d.total_bytes);
                                }
                            }
                            d.speed_bps = 0;
                            d.eta_secs = 0;
                        }
                        state.downloading_active = storage.downloads.iter().any(|d| d.status.contains("Downloading") || d.status.contains("Retrying"));
                        storage.save_downloads();
                        if success {
                            if let Some(aid) = state.active_tab {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let info = serde_json::json!({ "state": if auto_install { "installed" } else { "done" }, "filename": filename, "path": path });
                                    let _ = wv.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({info});"));
                                }
                            }
                            let _ = sidebar.evaluate_script("window.__STATRA_DL_COMPLETE_ANIM && window.__STATRA_DL_COMPLETE_ANIM('download');");
                            if auto_install {
                                let _ = proxy.send_event(AppEvent::InstallExtension { path });
                            }
                        } else {
                            if let Some(aid) = state.active_tab {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let info = serde_json::json!({ "state": "failed", "filename": filename, "path": "" });
                                    let _ = wv.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({info});"));
                                }
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::ToggleAdblockGlobal => {
                        storage.data.adblock_paused_globally = !storage.data.adblock_paused_globally;
                        if let Some(ex) = storage.data.extensions.iter_mut().find(|e| e.id == "ext-statra-origin") {
                            ex.enabled = !storage.data.adblock_paused_globally;
                        }
                        storage.save();
                        let paused = storage.data.adblock_paused_globally;
                        let _ = proxy.send_event(AppEvent::ShowToast {
                            title: "Statra Origin Blocker".into(),
                            msg: if paused { "Paused everywhere until you resume".into() } else { "Active everywhere (ads & trackers blocked)".into() },
                        });
                        if let Some(aid) = state.active_tab {
                            if let Some(t) = state.tabs.iter().find(|t| t.id == aid).cloned() {
                                if t.url.starts_with("http://") || t.url.starts_with("https://") {
                                    let pkey = profile_key_for(&state, &t.workspace_id);
                                    let cfg = storage.shield_for(&extract_host(&t.url));
                                    if let Ok(wv) = spawn_tab_view(
                                        aid, &t.url, t.private, &pkey, &profiles_dir,
                                        &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                    ) {
                                        tab_views.insert(aid, wv);
                                    }
                                }
                            }
                        }
                        last_sidebar_json.clear();
                    }
                    AppEvent::SetBlockYtShorts { enabled } => {
                        storage.data.block_yt_shorts = enabled;
                        block_yt_shorts_flag.store(enabled, std::sync::atomic::Ordering::Relaxed);
                        storage.save();
                        let _ = proxy.send_event(AppEvent::ShowToast {
                            title: "YouTube Shorts Blocker".into(),
                            msg: if enabled { "YouTube Shorts / Reels hidden & blocked".into() } else { "YouTube Shorts allowed".into() },
                        });
                        if let Some(aid) = state.active_tab {
                            if let Some(t) = state.tabs.iter().find(|t| t.id == aid).cloned() {
                                if t.url.contains("youtube.com") || t.url.contains("youtu.be") {
                                    let pkey = profile_key_for(&state, &t.workspace_id);
                                    let cfg = storage.shield_for(&extract_host(&t.url));
                                    if let Ok(wv) = spawn_tab_view(
                                        aid, &t.url, t.private, &pkey, &profiles_dir,
                                        &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                    ) {
                                        tab_views.insert(aid, wv);
                                    }
                                }
                            }
                        }
                        last_sidebar_json.clear();
                    }
                    AppEvent::TabMetrics { tab_id, js_mb, dom_nodes } => {
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab_id) {
                            t.js_mb = (js_mb * 10.0).round() / 10.0;
                            t.dom_nodes = dom_nodes;
                            // Realistic per-tab total footprint estimate (base WebView2 share + JS heap + DOM)
                            let est = 32.0 + js_mb * 1.45 + (dom_nodes as f64) * 0.004;
                            t.est_ram_mb = (est * 10.0).round() / 10.0;
                        }
                        needs_layout = false;
                        needs_full_ui = false;
                    }
                    AppEvent::OpenTaskManager => {
                        let (total_mb, proc_count) = edge_ram::get_browser_ram_stats();
                        let live_count = state.tabs.iter().filter(|t| !t.unloaded).count().max(1);
                        let rows: Vec<serde_json::Value> = state.tabs.iter().map(|t| {
                            let ram = if t.unloaded {
                                0.0
                            } else if t.est_ram_mb > 1.0 {
                                t.est_ram_mb
                            } else if total_mb > 10.0 {
                                ((total_mb / (live_count as f64 + 1.0)) * 10.0).round() / 10.0
                            } else {
                                42.0
                            };
                            let ws_name = state.workspaces.iter().find(|w| w.id == t.workspace_id).map(|w| w.name.as_str()).unwrap_or("Personal");
                            serde_json::json!({
                                "id": t.id,
                                "title": t.title,
                                "url": t.url,
                                "workspace": ws_name,
                                "active": Some(t.id) == state.active_tab,
                                "unloaded": t.unloaded,
                                "playing_audio": t.playing_audio,
                                "ram_mb": ram,
                                "js_mb": t.js_mb,
                                "dom_nodes": t.dom_nodes,
                            })
                        }).collect();
                        let payload = serde_json::json!({
                            "total_ram_mb": (total_mb * 10.0).round() / 10.0,
                            "process_count": proc_count,
                            "tabs": rows,
                        });
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                let _ = wv.evaluate_script(&format!("window.__STATRA_OPEN_TASK_MANAGER && window.__STATRA_OPEN_TASK_MANAGER({payload});"));
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::TrimRamNow => {
                        edge_ram::trim_browser_tree_ram(false);
                        let _ = proxy.send_event(AppEvent::ShowToast {
                            title: "RAM Optimized".into(),
                            msg: "Trimmed unused working-set memory across Statra processes".into(),
                        });
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenExtPanel => {
                        let mut changed_ext = false;
                        for ex in storage.data.extensions.iter_mut() {
                            if !ex.install_dir.is_empty() && (ex.icon_data.is_empty() || ex.popup_file.is_empty()) {
                                let (ic, pop) = mods::resolve_extension_assets(&ex.install_dir);
                                if !ic.is_empty() && ex.icon_data.is_empty() { ex.icon_data = ic; changed_ext = true; }
                                if !pop.is_empty() && ex.popup_file.is_empty() { ex.popup_file = pop; changed_ext = true; }
                            }
                            if ex.source_id.is_empty() && !ex.install_dir.is_empty() {
                                if let Some(cid) = extract_chrome_ext_id("", &ex.install_dir) {
                                    ex.source_id = cid;
                                    changed_ext = true;
                                }
                            }
                        }
                        if changed_ext { storage.save(); }
                        if let Some(t) = state.active_tab_ref().cloned() {
                            let host = extract_host(&t.url);
                            let payload = serde_json::json!({
                                "host": host,
                                "secure": t.url.starts_with("https://") || (t.url.starts_with("statra://") || t.url.starts_with("zen://")),
                                "bookmarked": storage.is_bookmarked(&t.url),
                                "blocked": shields.count_for(t.id),
                                "shield": storage.shield_for(&host),
                                "permissions": storage.permissions_for(&host),
                                "extensions": storage.data.extensions,
                                "adblock_paused_globally": storage.data.adblock_paused_globally,
                                "block_yt_shorts": storage.data.block_yt_shorts,
                            });
                            if let Some(wv) = tab_views.get(&t.id) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_OPEN_EXT_PANEL({payload});"));
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ToggleExtension { id } => {
                        if id == "ext-statra-origin" {
                            let _ = proxy.send_event(AppEvent::ToggleAdblockGlobal);
                        } else {
                            let mut toggle_info: Option<(String, String, String, String, bool)> = None;
                            if let Some(ex) = storage.data.extensions.iter_mut().find(|e| e.id == id) {
                                ex.enabled = !ex.enabled;
                                toggle_info = Some((
                                    ex.native_id.clone(),
                                    ex.source_id.clone(),
                                    ex.name.clone(),
                                    ex.install_dir.clone(),
                                    ex.enabled,
                                ));
                            }
                            storage.save();
                            if let Some((nid, sid, nm, idir, en)) = toggle_info {
                                wv2_set_extension_enabled(&sidebar, &nid, &sid, &nm, en);
                                if en && !idir.is_empty() && nid.is_empty() {
                                    wv2_add_extension(&sidebar, &idir, &proxy);
                                }
                                if let Some(aid) = state.active_tab {
                                    if let Some(awv) = tab_views.get(&aid) {
                                        wv2_set_extension_enabled(awv, &nid, &sid, &nm, en);
                                    }
                                }
                            }
                            if let Some(t) = state.active_tab_ref() {
                                let host = extract_host(&t.url);
                                let css = storage.combined_extensions_css(&host);
                                if let (Some(wv), Ok(cj)) = (tab_views.get(&t.id), serde_json::to_string(&css)) {
                                    let _ = wv.evaluate_script(&format!("window.__ZEN_APPLY_EXT_CSS({cj});"));
                                }
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::AddExtension { name, icon, color, css } => {
                        let id = format!("ext-custom-{}", storage.data.extensions.len() + 1);
                        storage.data.extensions.push(ExtensionItem {
                            id, name, icon, color, enabled: true, badge: String::new(), css,
                            version: "1.0".into(), source: "Custom".into(), install_dir: String::new(),
                            icon_data: String::new(), popup_file: String::new(), source_id: String::new(),
                            native_id: String::new(),
                        });
                        storage.save();
                        needs_layout = false;
                    }
                    AppEvent::InstallExtension { path } => {
                        match mod_mgr.install_extension_from_path(&path) {
                            Ok((name, version, source, install_dir, css)) => {
                                let id = format!("ext-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
                                let (icon_data, popup_file) = mods::resolve_extension_assets(&install_dir);
                                let source_id = extract_chrome_ext_id("", &path)
                                    .or_else(|| std::path::Path::new(&path).file_stem().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()))
                                    .unwrap_or_default();
                                let install_dir_for_wv2 = install_dir.clone();
                                let initial_native_id = if is_chromium_ext_id(&source_id) {
                                    source_id.clone()
                                } else {
                                    String::new()
                                };
                                storage.data.extensions.push(ExtensionItem {
                                    id,
                                    name: name.clone(),
                                    icon: String::new(),
                                    color: "#9ca3af".into(),
                                    enabled: true,
                                    badge: String::new(),
                                    css,
                                    version: version.clone(),
                                    source: source.clone(),
                                    install_dir,
                                    icon_data,
                                    popup_file,
                                    source_id,
                                    native_id: initial_native_id,
                                });
                                storage.save();
                                wv2_add_extension(&sidebar, &install_dir_for_wv2, &proxy);
                                if let Ok(ex_json) = serde_json::to_string(&storage.data.extensions) {
                                    for wv in tab_views.values() {
                                        let _ = wv.evaluate_script(&format!("window.__STATRA_SET_INSTALLED_EXTS && window.__STATRA_SET_INSTALLED_EXTS({ex_json});"));
                                    }
                                }
                                if let Some(aid) = state.active_tab {
                                    if let Some(wv) = tab_views.get(&aid) {
                                        let info = serde_json::json!({ "state": "installed", "filename": name });
                                        let _ = wv.evaluate_script(&format!("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM({info});"));
                                    }
                                }
                                let _ = sidebar.evaluate_script("window.__STATRA_DL_COMPLETE_ANIM && window.__STATRA_DL_COMPLETE_ANIM('extension');");
                            }
                            Err(err) => {
                                if let Some(aid) = state.active_tab {
                                    if let Some(wv) = tab_views.get(&aid) {
                                        if let (Ok(t_js), Ok(m_js)) = (
                                            serde_json::to_string("Extension Install Failed"),
                                            serde_json::to_string(&err),
                                        ) {
                                            let _ = wv.evaluate_script(&format!("window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST({t_js},{m_js});"));
                                        }
                                    }
                                }
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::RemoveExtension { id } => {
                        if let Some(pos) = storage.data.extensions.iter().position(|e| e.id == id) {
                            let removed = storage.data.extensions.remove(pos);
                            wv2_remove_extension(&sidebar, &removed.native_id, &removed.source_id, &removed.name);
                            if let Some(aid) = state.active_tab {
                                if let Some(awv) = tab_views.get(&aid) {
                                    wv2_remove_extension(awv, &removed.native_id, &removed.source_id, &removed.name);
                                }
                            }
                            mod_mgr.remove_installed_extension(&removed.install_dir);
                            storage.save();
                            if let Ok(ex_json) = serde_json::to_string(&storage.data.extensions) {
                                for wv in tab_views.values() {
                                    let _ = wv.evaluate_script(&format!("window.__STATRA_SET_INSTALLED_EXTS && window.__STATRA_SET_INSTALLED_EXTS({ex_json});"));
                                }
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::ToggleSitePermission { host, field } => {
                        let mut perms = storage.permissions_for(&host);
                        match field.as_str() {
                            "microphone" => perms.microphone = !perms.microphone,
                            "notifications" => perms.notifications = !perms.notifications,
                            "camera" => perms.camera = !perms.camera,
                            "location" => perms.location = !perms.location,
                            "boost_enabled" => perms.boost_enabled = !perms.boost_enabled,
                            _ => {}
                        }
                        storage.set_permissions_for(host.clone(), perms);
                        if let Some(t) = state.active_tab_ref() {
                            let css = storage.combined_extensions_css(&host);
                            if let (Some(wv), Ok(cj)) = (tab_views.get(&t.id), serde_json::to_string(&css)) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_APPLY_EXT_CSS({cj});"));
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::UpdatePrefs { prefs } => {
                        allow_ext_incog_flag.store(prefs.allow_extensions_in_incognito, Ordering::Relaxed);
                        storage.data.prefs = prefs;
                        storage.save();
                        let sm = storage.data.prefs.smooth_scroll;
                        for wv in tab_views.values() {
                            let (efps, _) = effective_frame_dt(cached_display_hz, storage.data.prefs.target_fps);
                            let _ = wv.evaluate_script(&format!("window.__ZEN_SET_SCROLL_FPS && window.__ZEN_SET_SCROLL_FPS({efps},{sm});"));
                        }
                        needs_layout = false;
                    }
                    AppEvent::UpdateShortcut { id, keys } => {
                        if let Some(sc) = storage.data.shortcuts.iter_mut().find(|s| s.id == id) {
                            sc.keys = if keys.is_empty() { sc.default_keys.clone() } else { keys };
                        }
                        if let Ok(mut guard) = shared_shortcuts.lock() {
                            *guard = storage.data.shortcuts.clone();
                        }
                        storage.save();
                        if let Ok(sc_json) = serde_json::to_string(&storage.data.shortcuts) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_SHORTCUTS({sc_json});"));
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::ResetAllShortcuts => {
                        storage.data.shortcuts = default_shortcuts();
                        if let Ok(mut guard) = shared_shortcuts.lock() {
                            *guard = storage.data.shortcuts.clone();
                        }
                        storage.save();
                        if let Ok(sc_json) = serde_json::to_string(&storage.data.shortcuts) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_SHORTCUTS({sc_json});"));
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::ToggleFlag { id, enabled } => {
                        if let Some(fl) = storage.data.flags.iter_mut().find(|f| f.id == id) {
                            fl.enabled = enabled;
                        }
                        storage.save();
                        if let Some(t) = state.active_tab_ref() {
                            let host = extract_host(&t.url);
                            let css = storage.combined_extensions_css(&host);
                            if let (Some(wv), Ok(cj)) = (tab_views.get(&t.id), serde_json::to_string(&css)) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_APPLY_EXT_CSS({cj});"));
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::ResetAllFlags => {
                        storage.data.flags = default_flags();
                        storage.save();
                        needs_layout = false;
                    }
                    AppEvent::DownloadTtsVoice { voice_id } => {
                        state.voice_status = format!("Downloading {voice_id} inside Statra...");
                        let root = storage.root.clone();
                        let tx = proxy.clone();
                        let vid = voice_id.clone();
                        std::thread::spawn(move || {
                            match tts_ai_sync::download_single_voice(&root, &vid) {
                                Ok(msg) => { let _ = tx.send_event(AppEvent::VoiceDownloaded { voice_id: vid, msg }); }
                                Err(msg) => { let _ = tx.send_event(AppEvent::VoiceError { msg }); }
                            }
                        });
                        needs_layout = false;
                    }
                    AppEvent::VoiceDownloaded { voice_id, msg } => {
                        storage.data.tts.engine_installed = true;
                        if !storage.data.tts.installed_voices.contains(&voice_id) {
                            storage.data.tts.installed_voices.push(voice_id.clone());
                        }
                        storage.data.tts.edge_voice = voice_id;
                        storage.save();
                        state.voice_status = msg;
                        needs_layout = false;
                    }
                    AppEvent::VoiceError { msg } => {
                        state.voice_status = format!("Error: {msg}");
                        needs_layout = false;
                    }
                    AppEvent::SelectTtsVoice { voice_id } => {
                        storage.data.tts.edge_voice = voice_id.clone();
                        storage.save();
                        state.voice_status = format!("Active Read-Aloud voice set to {voice_id}.");
                        needs_layout = false;
                    }
                    AppEvent::RemoveTtsVoice { voice_id } => {
                        tts_ai_sync::remove_single_voice(&storage.root, &voice_id);
                        storage.data.tts.installed_voices.retain(|v| v != &voice_id);
                        storage.save();
                        state.voice_status = format!("Removed voice {voice_id}.");
                        needs_layout = false;
                    }
                    AppEvent::PreviewTtsVoice { voice_id, label } => {
                        let root = storage.root.clone();
                        let tx = proxy.clone();
                        let vid = voice_id.clone();
                        let lbl = label.clone();
                        std::thread::spawn(move || {
                            let data_url = tts_ai_sync::preview_voice_base64(&root, &vid, &lbl).ok();
                            let _ = tx.send_event(AppEvent::PreviewTtsAudio { data_url, voice_id: vid, label: lbl });
                        });
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::PreviewTtsAudio { data_url, voice_id, label } => {
                        let payload = serde_json::json!({
                            "data_url": data_url,
                            "voice_id": voice_id,
                            "label": label,
                        });
                        if let Ok(pj) = serde_json::to_string(&payload) {
                            let script = format!("if(window.__STATRA_PLAY_PREVIEW_AUDIO) window.__STATRA_PLAY_PREVIEW_AUDIO({pj});");
                            for t in &state.tabs {
                                if t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings") {
                                    if let Some(wv) = tab_views.get(&t.id) {
                                        let _ = wv.evaluate_script(&script);
                                    }
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::SynthesizeRaChunk { req_id, text, voice, rate } => {
                        let root = storage.root.clone();
                        let tx = proxy.clone();
                        let chosen_voice = if voice.trim().is_empty() {
                            storage.data.tts.edge_voice.clone()
                        } else {
                            voice
                        };
                        let chosen_rate = if rate.trim().is_empty() {
                            storage.data.tts.rate.clone()
                        } else {
                            rate
                        };
                        std::thread::spawn(move || {
                            let data_url = tts_ai_sync::synthesize_neural_base64(&root, &chosen_voice, &text, &chosen_rate).ok();
                            let _ = tx.send_event(AppEvent::RaChunkAudio { req_id, data_url });
                        });
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::RaChunkAudio { req_id, data_url } => {
                        if let Some(id) = state.active_tab {
                            if let Some(wv) = tab_views.get(&id) {
                                let djson = serde_json::to_string(&data_url).unwrap_or_else(|_| "null".into());
                                let _ = wv.evaluate_script(&format!(
                                    "if(window.__STATRA_RA_AUDIO_READY) window.__STATRA_RA_AUDIO_READY({req_id}, {djson});"
                                ));
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::PdfViewerReady => {
                        if let Some(tid) = state.active_tab {
                            let tab_url = state.tabs.iter().find(|t| t.id == tid).map(|t| t.url.clone()).unwrap_or_default();
                            let raw_src = tab_url.split('#').nth(1).unwrap_or("").trim().to_string();
                            let title = raw_src
                                .split('?').next().unwrap_or("")
                                .rsplit('/').next()
                                .filter(|s| !s.is_empty())
                                .unwrap_or("Document.pdf")
                                .replace("%20", " ");
                            if raw_src.is_empty() {
                                if let Some(wv) = tab_views.get(&tid) {
                                    let _ = wv.evaluate_script("if(window.__STATRA_LOAD_PDF) window.__STATRA_LOAD_PDF({});");
                                }
                            } else {
                                let tx = proxy.clone();
                                std::thread::spawn(move || {
                                    let mut data_b64: Option<String> = None;
                                    if raw_src.starts_with("file://") {
                                        let mut path_str = raw_src.trim_start_matches("file://").to_string();
                                        if cfg!(windows) && path_str.starts_with('/') && path_str.len() > 3 && path_str.as_bytes()[2] == b':' {
                                            path_str.remove(0);
                                        }
                                        path_str = path_str.replace("%20", " ");
                                        if let Ok(bytes) = std::fs::read(&path_str) {
                                            if !bytes.is_empty() && bytes.len() <= 80 * 1024 * 1024 {
                                                data_b64 = Some(tts_ai_sync::encode_base64(&bytes));
                                            }
                                        }
                                    } else if raw_src.starts_with("http://") || raw_src.starts_with("https://") {
                                        let mut cmd = std::process::Command::new("curl");
                                        #[cfg(target_os = "windows")]
                                        {
                                            use std::os::windows::process::CommandExt;
                                            cmd.creation_flags(0x08000000);
                                        }
                                        if let Ok(out) = cmd.args(["-sSL", "--max-filesize", "67108864", &raw_src]).output() {
                                            if out.status.success() && out.stdout.starts_with(b"%PDF") {
                                                data_b64 = Some(tts_ai_sync::encode_base64(&out.stdout));
                                            }
                                        }
                                    }
                                    let payload = serde_json::json!({
                                        "url": raw_src,
                                        "title": title,
                                        "data_base64": data_b64,
                                    });
                                    let payload_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
                                    let _ = tx.send_event(AppEvent::PdfDataReady { tab_id: tid, payload_json });
                                });
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::PdfDataReady { tab_id, payload_json } => {
                        if let Some(wv) = tab_views.get(&tab_id) {
                            let _ = wv.evaluate_script(&format!(
                                "if(window.__STATRA_LOAD_PDF) window.__STATRA_LOAD_PDF({payload_json});"
                            ));
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::TtsPause => {
                        let paused = tts_ctrl.toggle_pause();
                        let (chunks_len, idx, txt) = {
                            let c = tts_ctrl.chunks.lock().ok();
                            let i = tts_ctrl.index.lock().ok().map(|g| *g).unwrap_or(0);
                            let len = c.as_ref().map(|v| v.len()).unwrap_or(1);
                            let t = c.as_ref().and_then(|v| v.get(i).cloned()).unwrap_or_default();
                            (len, i, t)
                        };
                        let _ = proxy.send_event(AppEvent::TtsProgressUpdate {
                            progress: TtsProgress {
                                active: true, paused, index: idx, total: chunks_len,
                                text: txt, voice: storage.data.tts.edge_voice.clone(), using_fallback: false,
                            },
                        });
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::TtsStop => {
                        tts_ctrl.stop();
                        state.tts_playing = false;
                        let _ = proxy.send_event(AppEvent::TtsProgressUpdate {
                            progress: TtsProgress {
                                active: false, paused: false, index: 0, total: 0,
                                text: String::new(), voice: String::new(), using_fallback: false,
                            },
                        });
                        needs_layout = false;
                    }
                    AppEvent::TtsPrev | AppEvent::TtsNext => {
                        let step_back = matches!(ev, AppEvent::TtsPrev);
                        let chunks = tts_ctrl.chunks.lock().ok().map(|g| g.clone()).unwrap_or_default();
                        if !chunks.is_empty() {
                            let cur = tts_ctrl.index.lock().ok().map(|g| *g).unwrap_or(0);
                            let next_idx = if step_back { cur.saturating_sub(1) } else { (cur + 1).min(chunks.len() - 1) };
                            tts_ctrl.stop();
                            let gen = tts_ctrl.generation.fetch_add(1, Ordering::SeqCst) + 1;
                            let ctrl = tts_ctrl.clone();
                            let root = storage.root.clone();
                            let cfg = storage.data.tts.clone();
                            let tx = proxy.clone();
                            std::thread::spawn(move || {
                                let total = chunks.len();
                                let mut idx = next_idx;
                                while idx < total {
                                    if ctrl.generation.load(Ordering::SeqCst) != gen { return; }
                                    if let Ok(mut ii) = ctrl.index.lock() { *ii = idx; }
                                    let chunk_txt = chunks[idx].clone();
                                    let _ = tx.send_event(AppEvent::TtsProgressUpdate {
                                        progress: TtsProgress {
                                            active: true, paused: false, index: idx, total,
                                            text: chunk_txt.clone(), voice: cfg.edge_voice.clone(), using_fallback: false,
                                        },
                                    });
                                    match ctrl.play_chunk_edge(gen, &root, &chunk_txt, &cfg) {
                                        Ok(true) => { idx += 1; }
                                        _ => {
                                            let _ = tx.send_event(AppEvent::TtsFallbackChunks { chunks, index: idx });
                                            return;
                                        }
                                    }
                                }
                                if ctrl.generation.load(Ordering::SeqCst) == gen {
                                    let _ = tx.send_event(AppEvent::TtsProgressUpdate {
                                        progress: TtsProgress {
                                            active: false, paused: false, index: 0, total,
                                            text: String::new(), voice: cfg.edge_voice, using_fallback: false,
                                        },
                                    });
                                }
                            });
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::TtsProgressUpdate { progress } => {
                        state.tts_playing = progress.active;
                        if let Some(id) = state.active_tab {
                            if let (Some(wv), Ok(pj)) = (tab_views.get(&id), serde_json::to_string(&progress)) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_TTS_STATE({pj});"));
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::TtsFallbackChunks { chunks, index } => {
                        if let Some(id) = state.active_tab {
                            if let (Some(wv), Ok(cj)) = (tab_views.get(&id), serde_json::to_string(&chunks)) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_TTS_FALLBACK_START({cj},{index});"));
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::CloseActiveTab => {
                        if last_close_tab_at.elapsed() >= Duration::from_millis(320) {
                            last_close_tab_at = Instant::now();
                            if let Some(id) = state.active_tab {
                                let _ = proxy.send_event(AppEvent::CloseTab { id });
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::DuplicateActiveTab => {
                        if let Some(t) = state.active_tab_ref().cloned() {
                            let _ = proxy.send_event(AppEvent::NewTab { url: t.url, private: t.private });
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::TogglePinActive => {
                        if let Some(id) = state.active_tab {
                            let _ = proxy.send_event(AppEvent::TogglePin { id });
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ToggleUnloadActive => {
                        if let Some(id) = state.active_tab {
                            let _ = proxy.send_event(AppEvent::ToggleUnload { id });
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::SwitchWorkspaceIndex { index } => {
                        if let Some(ws) = state.workspaces.get(index).cloned() {
                            let _ = proxy.send_event(AppEvent::SwitchWorkspace { id: ws.id });
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::RequestQuit => {
                        tts_ctrl.stop();
                        sync_live_urls_into_state(&mut state, &tab_views);
                state.snapshot_to_storage(&mut storage);
                        storage.cleanup_incognito();
                        *control_flow = ControlFlow::Exit;
                    }
                    AppEvent::AddEssential { title, url } => {
                        if !state.incognito && state.essentials.len() < 12 && !url.trim().is_empty() {
                            let icon = title.chars().take(2).collect::<String>().to_uppercase();
                            state.essentials.push(Essential {
                                id: format!("ess-{}", chrono::Utc::now().timestamp_millis()),
                                title,
                                url,
                                icon,
                            });
                            save_session = true;
                        }
                        needs_layout = false;
                    }
                    AppEvent::RemoveEssential { id } => {
                        state.essentials.retain(|e| e.id != id);
                        let drop_ids: Vec<u64> = state.tabs.iter().filter(|t| t.essential_id.as_deref() == Some(id.as_str())).map(|t| t.id).collect();
                        for tid in drop_ids {
                            tab_views.remove(&tid);
                            state.tabs.retain(|t| t.id != tid);
                            state.mru_order.retain(|x| *x != tid);
                            if state.active_tab == Some(tid) {
                                state.active_tab = state.workspace_tabs().last().map(|t| t.id);
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::RenameFolder { id, name } => {
                        if let Some(f) = state.folders.iter_mut().find(|f| f.id == id) {
                            f.name = name;
                        }
                        save_session = true;
                        needs_layout = false;
                    }
                    AppEvent::DeleteFolder { id } => {
                        for t in state.tabs.iter_mut() {
                            if t.folder_id.as_deref() == Some(id.as_str()) {
                                t.folder_id = None;
                            }
                        }
                        state.folders.retain(|f| f.id != id);
                        save_session = true;
                        needs_layout = false;
                    }
                    AppEvent::TabPreview { tab_id, preview, preview_img, title, native } => {
                        let id = if tab_id == 0 { state.active_tab.unwrap_or(0) } else { tab_id };
                        if let Some(t) = state.tabs.iter_mut().find(|t| t.id == id) {
                            if !preview.is_empty() {
                                if native || t.preview.is_empty() {
                                    t.preview = preview;
                                }
                            }
                            if !preview_img.is_empty() {
                                t.preview_img = preview_img;
                            }
                            let clean_t = title.trim();
                            if !clean_t.is_empty() && !t.url.starts_with("statra://") && !t.url.starts_with("zen://") {
                                t.title = clean_t.chars().take(120).collect();
                            }
                        }
                        if native {
                            let keep_ids: std::collections::HashSet<u64> = state.mru_order.iter().copied().take(8).collect();
                            for tab in &mut state.tabs {
                                if tab.id != id && (tab.unloaded || !keep_ids.contains(&tab.id)) && !tab.preview.is_empty() {
                                    tab.preview.clear();
                                    tab.preview.shrink_to_fit();
                                }
                            }
                        }
                        if native && switcher_active {
                            let mru = state.mru_filtered_tabs(
                                storage.data.cycle_other_spaces,
                                storage.data.cycle_unloaded_tabs,
                            );
                            if let Some(aid) = state.active_tab {
                                if let Some(wv) = tab_views.get(&aid) {
                                    if let Ok(json) = serde_json::to_string(&mru) {
                                        let _ = wv.evaluate_script(&format!(
                                            "window.__ZEN_SHOW_SWITCHER({json},{switcher_index});"
                                        ));
                                    }
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::SetTabLayout { layout } => {
                        let clean = if layout == "horizontal" { "horizontal".to_string() } else { "vertical".to_string() };
                        storage.data.tab_layout = clean.clone();
                        if clean == "horizontal" {
                            if storage.data.vivaldi.tab_position != "top" && storage.data.vivaldi.tab_position != "bottom" {
                                storage.data.vivaldi.tab_position = "top".into();
                            }
                        } else {
                            if storage.data.vivaldi.tab_position != "left" && storage.data.vivaldi.tab_position != "right" {
                                storage.data.vivaldi.tab_position = "left".into();
                            }
                            storage.data.vivaldi.minimal_mode = false;
                        }
                        storage.save();
                        anim_start = None;
                        let expanded_sz = if clean == "horizontal" { horiz_bar_height(&storage.data.vivaldi) } else { effective_sidebar_width(&storage.data.vivaldi) };
                        current_sb_w = if state.compact_mode && !state.compact_peek { COMPACT_HANDLE_WIDTH } else { expanded_sz };
                        anim_from_w = current_sb_w;
                        anim_to_w = current_sb_w;
                        last_sidebar_json.clear();
                        if let Ok(viv_json) = serde_json::to_string(&storage.data.vivaldi) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_VIVALDI && window.__ZEN_SET_VIVALDI({viv_json});"));
                            }
                        }
                    }
                    AppEvent::UpdateVivaldi { mut vivaldi } => {
                        let prev = storage.data.vivaldi.clone();
                        vivaldi.sidebar_width = vivaldi.sidebar_width.clamp(196.0, 360.0);
                        vivaldi.corner_radius = vivaldi.corner_radius.min(18);
                        vivaldi.ui_scale = vivaldi.ui_scale.clamp(85, 125);
                        if vivaldi.tab_hibernate_mins > 0 && vivaldi.tab_hibernate_mins < 60 { vivaldi.tab_hibernate_mins = 60; }
                        let pos_changed_to_vert = vivaldi.tab_position != prev.tab_position
                            && (vivaldi.tab_position == "left" || vivaldi.tab_position == "right");
                        if pos_changed_to_vert {
                            vivaldi.minimal_mode = false;
                        } else if vivaldi.minimal_mode && vivaldi.tab_position != "top" && vivaldi.tab_position != "bottom" {
                            vivaldi.tab_position = "top".into();
                        }
                        if vivaldi.show_bookmarks && !prev.show_bookmarks && vivaldi.bookmarks_mode == "hidden" {
                            vivaldi.bookmarks_mode = "bar".into();
                        } else if vivaldi.bookmarks_mode == "hidden" {
                            vivaldi.show_bookmarks = false;
                        }
                        let is_h = vivaldi.tab_position == "top" || vivaldi.tab_position == "bottom";
                        storage.data.tab_layout = if is_h { "horizontal".into() } else { "vertical".into() };
                        if vivaldi.default_compact_mode != prev.default_compact_mode {
                            state.compact_mode = vivaldi.default_compact_mode;
                            state.compact_peek = false;
                        }
                        storage.data.vivaldi = vivaldi;
                        storage.save();
                        anim_start = None;
                        let expanded_sz = if is_h { horiz_bar_height(&storage.data.vivaldi) } else { effective_sidebar_width(&storage.data.vivaldi) };
                        current_sb_w = if state.compact_mode && !state.compact_peek { COMPACT_HANDLE_WIDTH } else { expanded_sz };
                        anim_from_w = current_sb_w;
                        anim_to_w = current_sb_w;
                        let fully_collapsed = state.compact_mode && !state.compact_peek;
                        sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
                        let _ = sidebar.evaluate_script(&format!("window.__ZEN_SET_COMPACT({},{},{});", state.compact_mode, state.compact_peek, fully_collapsed));
                        last_sidebar_json.clear();
                        if let Ok(viv_json) = serde_json::to_string(&storage.data.vivaldi) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_VIVALDI && window.__ZEN_SET_VIVALDI({viv_json});"));
                            }
                        }
                    }
                    AppEvent::ResetVivaldi => {
                        let def_pos = storage.data.vivaldi.default_tab_position.clone();
                        let def_cmp = storage.data.vivaldi.default_compact_mode;
                        let mut v = VivaldiConfig::default();
                        v.tab_position = def_pos.clone();
                        v.default_tab_position = def_pos.clone();
                        v.default_compact_mode = def_cmp;
                        let is_h = def_pos == "top" || def_pos == "bottom";
                        storage.data.vivaldi = v;
                        storage.data.tab_layout = if is_h { "horizontal".into() } else { "vertical".into() };
                        state.compact_mode = def_cmp;
                        state.compact_peek = false;
                        storage.save();
                        anim_start = None;
                        let exp_sz = if is_h { horiz_bar_height(&storage.data.vivaldi) } else { SIDEBAR_WIDTH };
                        current_sb_w = if state.compact_mode { COMPACT_HANDLE_WIDTH } else { exp_sz };
                        anim_from_w = current_sb_w;
                        anim_to_w = current_sb_w;
                        if let Ok(viv_json) = serde_json::to_string(&storage.data.vivaldi) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_VIVALDI && window.__ZEN_SET_VIVALDI({viv_json});"));
                            }
                        }
                    }
                    AppEvent::SetImageTheme { theme, custom_data } => {
                        storage.data.image_theme = theme;
                        if !custom_data.is_empty() {
                            storage.data.custom_image_theme = custom_data;
                        }
                        storage.save();
                        if let Ok(tb_json) = serde_json::to_string(&theme_border_css(&storage)) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_THEME_BORDER && window.__ZEN_SET_THEME_BORDER({tb_json});"));
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::UpdateToolbar { toolbar } => {
                        storage.data.toolbar = toolbar;
                        storage.save();
                        needs_layout = false;
                    }
                    AppEvent::OpenEssential { id } => {
                        if let Some(ess) = state.essentials.iter().find(|e| e.id == id).cloned() {
                            let active_ws = state.active_workspace.clone();
                            let existing_id = state
                                .tabs
                                .iter()
                                .find(|t| t.essential_id.as_deref() == Some(id.as_str()) && t.workspace_id == active_ws)
                                .or_else(|| state.tabs.iter().find(|t| t.essential_id.as_deref() == Some(id.as_str())))
                                .map(|t| t.id);
                            if let Some(existing_id) = existing_id {
                                let wake = if let Some(t) = state.tabs.iter_mut().find(|t| t.id == existing_id) {
                                    t.workspace_id = active_ws.clone();
                                    t.essential_id = Some(id.clone());
                                    t.folder_id = None;
                                    t.pinned = true;
                                    t.unloaded = false;
                                    Some((t.url.clone(), t.workspace_id.clone()))
                                } else { None };
                                state.active_tab = Some(existing_id);
                                state.touch_mru(existing_id);
                                if let Some((url, ws_id)) = wake {
                                    if !tab_views.contains_key(&existing_id) {
                                        let pkey = profile_key_for(&state, &ws_id);
                                        let cfg = storage.shield_for(&extract_host(&url));
                                        if let Ok(wv) = spawn_tab_view(
                                            existing_id, &url, false, &pkey, &profiles_dir,
                                            &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                        ) {
                                            tab_views.insert(existing_id, wv);
                                        }
                                    }
                                }
                                last_sidebar_json.clear();
                                save_session = true;
                            } else {
                                let clean = normalize_url(&ess.url, &storage.data.search_engine);
                                let host = extract_host(&clean);
                                let cfg = storage.shield_for(&host);
                                let (stripped_url, _) = shields.strip_tracking_params(&clean, &cfg);
                                let final_url = shields.maybe_upgrade_https(&stripped_url, &cfg);
                                let pkey = profile_key_for(&state, &active_ws);
                                let tab = state.alloc_tab(final_url.clone(), ess.title.clone(), false);
                                if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tab.id) {
                                    t.essential_id = Some(id.clone());
                                    t.folder_id = None;
                                    t.pinned = true;
                                    t.unloaded = false;
                                    if final_url.starts_with("http://") || final_url.starts_with("https://") {
                                        t.loading = true;
                                    }
                                }
                                state.active_tab = Some(tab.id);
                                state.touch_mru(tab.id);
                                if let Ok(wv) = spawn_tab_view(
                                    tab.id, &final_url, false, &pkey, &profiles_dir,
                                    &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                                ) {
                                    tab_views.insert(tab.id, wv);
                                }
                                last_sidebar_json.clear();
                                save_session = true;
                            }
                        }
                    }
                    AppEvent::OpenGlance { url } => {
                        let clean = normalize_url(&url, &storage.data.search_engine);
                        let is_ext_glance = clean.starts_with("chrome-extension://")
                            || clean.starts_with("edge-extension://")
                            || clean.contains("__statra_ext=");
                        let host = extract_host(&clean);
                        let cfg = storage.shield_for(&host);
                        let final_url = if is_ext_glance {
                            clean.clone()
                        } else {
                            let (stripped_url, _) = shields.strip_tracking_params(&clean, &cfg);
                            shields.maybe_upgrade_https(&stripped_url, &cfg)
                        };
                        let pkey = if is_ext_glance && !state.incognito && storage.data.prefs.share_extension_account_across_spaces {
                            "shared".to_string()
                        } else {
                            profile_key_for(&state, &state.active_workspace)
                        };
                        glance_view = None;
                        glance_url = Some(final_url.clone());
                        if let Ok(wv) = spawn_tab_view(
                            999_999, &final_url, state.incognito, &pkey, &profiles_dir,
                            &mut web_contexts, &storage.data.network, &cfg, &shields, &mod_mgr,
                        ) {
                            if is_ext_glance && synced_wv2_profiles.insert(pkey.clone()) {
                                wv2_sync_all_extensions(&wv, &storage.data.extensions, &proxy);
                            }
                            let _ = wv.evaluate_script("window.__ZEN_IS_GLANCE = true;");
                            glance_view = Some(wv);
                        }
                        if let Some(aid) = state.active_tab {
                            if let (Some(wv), Ok(uj)) = (tab_views.get(&aid), serde_json::to_string(&final_url)) {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_GLANCE_BACKDROP && window.__ZEN_GLANCE_BACKDROP(true, {uj});"));
                            }
                        }
                        needs_full_ui = false;
                    }
                    AppEvent::CloseGlance => {
                        glance_view = None;
                        glance_url = None;
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                let _ = wv.evaluate_script("window.__ZEN_GLANCE_BACKDROP && window.__ZEN_GLANCE_BACKDROP(false, '');");
                            }
                        }
                        needs_full_ui = false;
                    }
                    AppEvent::PromoteGlanceToTab => {
                        let url_opt = glance_url.take();
                        glance_view = None;
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                let _ = wv.evaluate_script("window.__ZEN_GLANCE_BACKDROP && window.__ZEN_GLANCE_BACKDROP(false, '');");
                            }
                        }
                        if let Some(u) = url_opt {
                            let _ = proxy.send_event(AppEvent::NewTab { url: u, private: state.incognito });
                        }
                        needs_full_ui = false;
                    }
                    AppEvent::OpenAppMenu => {
                        if let Some(t) = state.active_tab_ref() {
                            let payload = serde_json::json!({
                                "account_name": if storage.data.sync.account_name.is_empty() { "Statra Profile" } else { &storage.data.sync.account_name },
                                "zoom": t.zoom,
                            });
                            if let Some(wv) = tab_views.get(&t.id) {
                                let _ = wv.focus();
                                let _ = wv.evaluate_script(&format!(
                                    "if(window.__ZEN_OPEN_APP_MENU){{window.__ZEN_OPEN_APP_MENU({payload});}}else if(window.ipc){{window.ipc.postMessage(JSON.stringify({{cmd:'open_settings',section:'general'}}));}}"
                                ));
                            } else {
                                let _ = proxy.send_event(AppEvent::OpenSettings { section: "general".into() });
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::SetBookmarkFolder { url, folder } => {
                        storage.set_bookmark_folder(&url, folder);
                        needs_layout = false;
                    }
                    AppEvent::RemoveBookmark { url } => {
                        storage.remove_bookmark(&url);
                        needs_layout = false;
                    }
                    AppEvent::ShowBookmarkHover { open } => {
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                if open {
                                    if let Ok(bm_json) = serde_json::to_string(&storage.data.bookmarks) {
                                        let _ = wv.evaluate_script(&format!(
                                            "window.__ZEN_SHOW_BM_HOVER && window.__ZEN_SHOW_BM_HOVER(true, {bm_json});"
                                        ));
                                    }
                                } else {
                                    let _ = wv.evaluate_script("window.__ZEN_SHOW_BM_HOVER && window.__ZEN_SHOW_BM_HOVER(false, []);");
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ShowTabsHover { open } => {
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                if open && state.compact_mode {
                                    let ws_tabs: Vec<serde_json::Value> = state
                                        .workspace_tabs()
                                        .into_iter()
                                        .map(|t| {
                                            serde_json::json!({
                                                "id": t.id,
                                                "title": t.title,
                                                "url": t.url,
                                                "active": Some(t.id) == state.active_tab,
                                                "pinned": t.pinned,
                                                "unloaded": t.unloaded,
                                                "loading": t.loading,
                                                "playing_audio": t.playing_audio,
                                                "est_ram_mb": t.est_ram_mb
                                            })
                                        })
                                        .collect();
                                    if let Ok(tj) = serde_json::to_string(&ws_tabs) {
                                        let _ = wv.evaluate_script(&format!(
                                            "window.__STATRA_SHOW_TABS_HOVER && window.__STATRA_SHOW_TABS_HOVER(true, {tj});"
                                        ));
                                    }
                                } else {
                                    let _ = wv.evaluate_script("window.__STATRA_SHOW_TABS_HOVER && window.__STATRA_SHOW_TABS_HOVER(false, []);");
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ToggleBookmarksBar => {
                        storage.data.vivaldi.show_bookmarks = !storage.data.vivaldi.show_bookmarks;
                        if storage.data.vivaldi.show_bookmarks && storage.data.vivaldi.bookmarks_mode == "hidden" {
                            storage.data.vivaldi.bookmarks_mode = "bar".into();
                        }
                        storage.save();
                        let pos = storage.data.vivaldi.tab_position.as_str();
                        let is_h = pos == "top" || pos == "bottom";
                        if is_h && !(state.compact_mode && !state.compact_peek) {
                            current_sb_w = horiz_bar_height(&storage.data.vivaldi);
                            anim_from_w = current_sb_w;
                            anim_to_w = current_sb_w;
                            anim_start = None;
                        }
                    }
                    AppEvent::TriggerFindInPage => {
                        let mut opened = false;
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                let _ = wv.evaluate_script("window.__ZEN_OPEN_FIND_BAR && window.__ZEN_OPEN_FIND_BAR();");
                                opened = true;
                            }
                        }
                        if !opened {
                            let _ = sidebar.evaluate_script("toggleFind && toggleFind();");
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenDownloadsPanel => {
                        let mut combined: Vec<DownloadItem> = storage.downloads.clone();
                        let dl_dir = dirs::download_dir()
                            .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
                            .unwrap_or_else(|| std::path::PathBuf::from("."));
                        if let Ok(rd) = std::fs::read_dir(&dl_dir) {
                            let mut disk_files: Vec<(std::time::SystemTime, String, String)> = Vec::new();
                            for entry in rd.flatten() {
                                let p = entry.path();
                                if p.is_file() {
                                    let mtime = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                                    let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
                                    let fpath = p.to_string_lossy().to_string();
                                    if !fname.is_empty() && !fname.starts_with('.') {
                                        disk_files.push((mtime, fname, fpath));
                                    }
                                }
                            }
                            disk_files.sort_by(|a, b| b.0.cmp(&a.0));
                            for (_, fname, fpath) in disk_files.into_iter().take(15) {
                                if !combined.iter().any(|d| d.path.eq_ignore_ascii_case(&fpath) || d.filename.eq_ignore_ascii_case(&fname)) {
                                    let disk_sz = std::fs::metadata(&fpath).map(|m| m.len()).unwrap_or(0);
                                    combined.push(DownloadItem {
                                        filename: fname,
                                        url: String::new(),
                                        path: fpath,
                                        status: "In Downloads".into(),
                                        downloaded_bytes: disk_sz,
                                        total_bytes: disk_sz,
                                        speed_bps: 0,
                                        eta_secs: 0,
                                        method: "Local File".into(),
                                    });
                                }
                            }
                        }
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                if let Ok(dl_json) = serde_json::to_string(&combined) {
                                    let _ = wv.evaluate_script(&format!(
                                        "window.__ZEN_SHOW_DOWNLOADS && window.__ZEN_SHOW_DOWNLOADS({dl_json});"
                                    ));
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::NativeExtensionsSynced { entries } => {
                        let mut changed = false;
                        for (ext_id, ext_name) in entries {
                            let low_id = ext_id.to_ascii_lowercase();
                            let low_name = ext_name.to_ascii_lowercase();
                            if low_id.is_empty() { continue; }
                            loaded_native_ext_ids.insert(low_id.clone());
                            let target_idx = storage.data.extensions.iter().position(|e| {
                                e.id != "ext-statra-origin" && (
                                    e.native_id.eq_ignore_ascii_case(&low_id)
                                        || e.source_id.eq_ignore_ascii_case(&low_id)
                                        || resolve_extension_native_id(e).map(|nid| nid == low_id).unwrap_or(false)
                                        || (!low_name.is_empty() && e.name.eq_ignore_ascii_case(&ext_name))
                                )
                            }).or_else(|| {
                                if low_name.is_empty() { return None; }
                                storage.data.extensions.iter().position(|e| {
                                    e.id != "ext-statra-origin" && e.native_id.is_empty() && {
                                        let en = e.name.to_ascii_lowercase();
                                        !en.is_empty() && (en.contains(&low_name) || low_name.contains(&en))
                                    }
                                })
                            });
                            if let Some(idx) = target_idx {
                                if storage.data.extensions[idx].native_id != low_id {
                                    storage.data.extensions[idx].native_id = low_id;
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            storage.save();
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenExtensionPopup { id, open_in_tab } => {
                        if id == "ext-statra-origin" {
                            let _ = proxy.send_event(AppEvent::OpenSettings { section: "privacy".into() });
                        } else if let Some(ex) = storage.data.extensions.iter().find(|e| e.id == id).cloned() {
                            // Keep native WebView2 profile synced so newly added extensions are active immediately
                            if ex.native_id.is_empty() && !ex.install_dir.is_empty() {
                                wv2_sync_all_extensions(&sidebar, &storage.data.extensions, &proxy);
                            }
                            let manifest_val: Option<serde_json::Value> = if !ex.install_dir.is_empty() {
                                std::fs::read_to_string(std::path::Path::new(&ex.install_dir).join("manifest.json"))
                                    .ok()
                                    .and_then(|s| serde_json::from_str(&s).ok())
                            } else {
                                None
                            };
                            let homepage_url: Option<String> = manifest_val
                                .as_ref()
                                .and_then(|v| v.get("homepage_url").and_then(|h| h.as_str()))
                                .map(|s| s.trim().to_string())
                                .filter(|s| s.starts_with("http://") || s.starts_with("https://"));
                            let options_page: Option<String> = manifest_val.as_ref().and_then(|v| {
                                v.get("options_page")
                                    .and_then(|o| o.as_str())
                                    .or_else(|| v.get("options_ui").and_then(|u| u.get("page")).and_then(|p| p.as_str()))
                                    .and_then(|s| clean_and_verify_ext_rel_path(&ex.install_dir, s))
                            }).or_else(|| find_fallback_ext_html(&ex.install_dir, true));
                            let side_panel_page: Option<String> = manifest_val.as_ref().and_then(|v| {
                                v.get("side_panel")
                                    .and_then(|sp| sp.get("default_path"))
                                    .and_then(|p| p.as_str())
                                    .and_then(|s| clean_and_verify_ext_rel_path(&ex.install_dir, s))
                            });
                            let manifest_popup: Option<String> = manifest_val.as_ref().and_then(|v| {
                                v.get("action").and_then(|a| a.get("default_popup")).and_then(|p| p.as_str())
                                    .or_else(|| v.get("browser_action").and_then(|a| a.get("default_popup")).and_then(|p| p.as_str()))
                                    .or_else(|| v.get("page_action").and_then(|a| a.get("default_popup")).and_then(|p| p.as_str()))
                                    .and_then(|s| clean_and_verify_ext_rel_path(&ex.install_dir, s))
                            });
                            let native_id = resolve_extension_native_id(&ex);
                            let known_site = || -> Option<String> {
                                let ln = ex.name.to_ascii_lowercase();
                                if ln.contains("proton pass") { Some("https://pass.proton.me".into()) }
                                else if ln.contains("adguard") { Some("https://adguard.com".into()) }
                                else if ln.contains("sponsorblock") { Some("https://sponsor.ajay.app".into()) }
                                else if ln.contains("quillbot") { Some("https://quillbot.com".into()) }
                                else if ln.contains("ublock") { Some("https://ublockorigin.com".into()) }
                                else if ln.contains("dark reader") { Some("https://darkreader.org".into()) }
                                else if ln.contains("bitwarden") { Some("https://vault.bitwarden.com".into()) }
                                else { None }
                            };
                            let popup_page: Option<String> = manifest_popup
                                .or_else(|| clean_and_verify_ext_rel_path(&ex.install_dir, &ex.popup_file))
                                .or_else(|| {
                                    let resolved = mods::resolve_extension_assets(&ex.install_dir).1;
                                    clean_and_verify_ext_rel_path(&ex.install_dir, &resolved)
                                })
                                .or_else(|| side_panel_page.clone())
                                .or_else(|| find_fallback_ext_html(&ex.install_dir, false));

                            let build_native_ext_url = |rel_path: &str| -> Option<String> {
                                #[cfg(target_os = "windows")]
                                {
                                    let nid = native_id.as_ref()?;
                                    let clean_rel = rel_path.replace("\\", "/").trim_start_matches('/').to_string();
                                    if clean_rel.is_empty() { return None; }
                                    Some(format!("chrome-extension://{nid}/{clean_rel}"))
                                }
                                #[cfg(not(target_os = "windows"))]
                                {
                                    let _ = rel_path;
                                    None
                                }
                            };
                            let build_served_url = |rel_path: &str| -> Option<String> {
                                if ex.install_dir.is_empty() || rel_path.is_empty() { return None; }
                                let clean_rel = rel_path.replace("\\", "/").trim_start_matches('/').to_string();
                                let full = std::path::Path::new(&ex.install_dir).join(&clean_rel);
                                if !full.exists() { return None; }
                                let (tab_u, tab_t) = state
                                    .active_tab
                                    .and_then(|aid| state.tabs.iter().find(|t| t.id == aid))
                                    .map(|t| (t.url.clone(), t.title.clone()))
                                    .unwrap_or_default();
                                let pct_enc = |s: &str| -> String {
                                    let mut out = String::with_capacity(s.len());
                                    for b in s.bytes() {
                                        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                                            out.push(b as char);
                                        } else {
                                            out.push_str(&format!("%{:02X}", b));
                                        }
                                    }
                                    out
                                };
                                if let Some(port) = serve_extension_dir(std::path::Path::new(&ex.install_dir)) {
                                    Some(format!(
                                        "http://127.0.0.1:{port}/{clean_rel}?__statra_ext={}&__statra_tab_url={}&__statra_tab_title={}",
                                        pct_enc(&ex.id),
                                        pct_enc(&tab_u),
                                        pct_enc(&tab_t)
                                    ))
                                } else {
                                    let raw_p = full.to_string_lossy().replace("\\", "/");
                                    Some(if raw_p.starts_with('/') { format!("file://{raw_p}") } else { format!("file:///{raw_p}") })
                                }
                            };

                            let is_confirmed_loaded = native_id
                                .as_ref()
                                .map(|nid| loaded_native_ext_ids.contains(nid))
                                .unwrap_or(false);

                            if open_in_tab {
                                // ↗ / Options button: intentionally open extension website or full Options tab
                                let site_target = homepage_url.clone()
                                    .or_else(known_site)
                                    .or_else(|| native_id.as_ref().map(|cid| format!("https://chromewebstore.google.com/detail/{cid}")));
                                let fallback_opt = site_target.clone()
                                    .or_else(|| options_page.as_deref().and_then(&build_served_url))
                                    .or_else(|| popup_page.as_deref().and_then(&build_served_url));
                                if let Some(ref opt_rel) = options_page {
                                    if is_confirmed_loaded {
                                        if let Some(u) = build_native_ext_url(opt_rel) {
                                            let _ = proxy.send_event(AppEvent::NewTab { url: u, private: false });
                                        } else if let Some(fb) = fallback_opt {
                                            let _ = proxy.send_event(AppEvent::NewTab { url: fb, private: false });
                                        }
                                    } else if !ex.install_dir.is_empty() {
                                        let target_wv = state.active_tab.and_then(|aid| tab_views.get(&aid)).unwrap_or(&sidebar);
                                        wv2_add_extension_and_open(target_wv, &ex.install_dir, &ex.name, opt_rel, true, fallback_opt, &proxy);
                                    } else if let Some(fb) = fallback_opt {
                                        let _ = proxy.send_event(AppEvent::NewTab { url: fb, private: false });
                                    }
                                } else if let Some(fb) = fallback_opt {
                                    let _ = proxy.send_event(AppEvent::NewTab { url: fb, private: false });
                                } else {
                                    let _ = proxy.send_event(AppEvent::OpenSettings { section: "ai_ext".into() });
                                }
                            } else {
                                // Row click: open floating Zen/Chrome-style extension popup over the current website!
                                // Only falls back to extension website if the extension truly has no popup/options UI.
                                let preferred_rel = popup_page.clone().or_else(|| options_page.clone());
                                let fallback_pop = popup_page.as_deref().and_then(&build_served_url)
                                    .or_else(|| options_page.as_deref().and_then(&build_served_url))
                                    .or_else(|| homepage_url.clone())
                                    .or_else(known_site)
                                    .or_else(|| native_id.as_ref().map(|cid| format!("https://chromewebstore.google.com/detail/{cid}")));
                                if let Some(ref rel) = preferred_rel {
                                    if is_confirmed_loaded {
                                        if let Some(u) = build_native_ext_url(rel) {
                                            let _ = proxy.send_event(AppEvent::OpenGlance { url: u });
                                        } else if let Some(fb) = fallback_pop {
                                            let _ = proxy.send_event(AppEvent::OpenGlance { url: fb });
                                        }
                                    } else if !ex.install_dir.is_empty() {
                                        let target_wv = state.active_tab.and_then(|aid| tab_views.get(&aid)).unwrap_or(&sidebar);
                                        wv2_add_extension_and_open(target_wv, &ex.install_dir, &ex.name, rel, false, fallback_pop, &proxy);
                                    } else if let Some(fb) = fallback_pop {
                                        let _ = proxy.send_event(AppEvent::OpenGlance { url: fb });
                                    }
                                } else if let Some(fb) = fallback_pop {
                                    // No popup/options interface exists -> open extension's website in a tab
                                    let _ = proxy.send_event(AppEvent::NewTab { url: fb, private: false });
                                } else {
                                    let _ = proxy.send_event(AppEvent::OpenSettings { section: "ai_ext".into() });
                                }
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenDownloadFile { path } => {
                        let safe_path = !path.is_empty()
                            && !path.bytes().any(|b| b < 0x20 || b == 0x7f)
                            && std::path::Path::new(&path).exists();
                        if safe_path {
                            #[cfg(target_os = "windows")]
                            {
                                use std::os::windows::process::CommandExt;
                                let _ = std::process::Command::new("explorer.exe")
                                    .arg(&path)
                                    .creation_flags(0x08000000)
                                    .spawn();
                            }
                            #[cfg(target_os = "macos")]
                            {
                                let _ = std::process::Command::new("open").arg(&path).spawn();
                            }
                            #[cfg(target_os = "linux")]
                            {
                                let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::RevealDownloadFolder { path } => {
                        if !path.is_empty()
                            && !path.bytes().any(|b| b < 0x20 || b == 0x7f)
                            && std::path::Path::new(&path).exists()
                        {
                            #[cfg(target_os = "windows")]
                            {
                                use std::os::windows::process::CommandExt;
                                let _ = std::process::Command::new("explorer")
                                    .arg(format!("/select,{path}"))
                                    .creation_flags(0x08000000)
                                    .spawn();
                            }
                            #[cfg(target_os = "macos")]
                            {
                                let _ = std::process::Command::new("open").args(["-R", &path]).spawn();
                            }
                            #[cfg(target_os = "linux")]
                            {
                                let dir = std::path::Path::new(&path)
                                    .parent()
                                    .map(|p| p.to_string_lossy().to_string())
                                    .unwrap_or_else(|| path.clone());
                                let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenDownloadsDir => {
                        let dl_dir = dirs::download_dir()
                            .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
                            .unwrap_or_else(|| std::path::PathBuf::from("."));
                        let ds = dl_dir.to_string_lossy().to_string();
                        #[cfg(target_os = "windows")]
                        {
                            use std::os::windows::process::CommandExt;
                            let _ = std::process::Command::new("explorer")
                                .arg(&ds)
                                .creation_flags(0x08000000)
                                .spawn();
                        }
                        #[cfg(target_os = "macos")]
                        {
                            let _ = std::process::Command::new("open").arg(&ds).spawn();
                        }
                        #[cfg(target_os = "linux")]
                        {
                            let _ = std::process::Command::new("xdg-open").arg(&ds).spawn();
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::IdleCacheCleanupTick => {
                        let now_sec = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let active_id = state.active_tab;
                        let split_id = state.split_tab;
                        let trim_js = "(function(){try{if(window.caches&&caches.keys){caches.keys().then(function(ks){ks.forEach(function(k){caches.delete(k).catch(function(){});});}).catch(function(){});}}catch(e){}})();";
                        for t in state.tabs.iter() {
                            if Some(t.id) == active_id || Some(t.id) == split_id || t.unloaded || t.pinned || t.playing_audio {
                                continue;
                            }
                            if now_sec.saturating_sub(t.last_active_ts) >= 600 {
                                if let Some(wv) = tab_views.get(&t.id) {
                                    let _ = wv.evaluate_script(trim_js);
                                }
                            }
                        }
                        edge_ram::trim_browser_tree_ram(false);
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::SoftRamTrimAfterLoad => {
                        if last_soft_trim.elapsed() >= Duration::from_secs(45) {
                            last_soft_trim = Instant::now();
                            edge_ram::trim_browser_tree_ram(false);
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::UpdateGestures { gestures } => {
                        storage.data.gestures = gestures;
                        storage.save();
                        if let Ok(g_json) = serde_json::to_string(&storage.data.gestures) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__STATRA_SET_GESTURES && window.__STATRA_SET_GESTURES({g_json});"));
                            }
                        }
                        last_sidebar_json.clear();
                        needs_layout = false;
                    }
                    AppEvent::SaveQuickNotes { text } => {
                        storage.data.quick_notes = text;
                        storage.save();
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::OpenQuickNotes => {
                        if let Some(aid) = state.active_tab {
                            if let (Some(wv), Ok(nj)) = (tab_views.get(&aid), serde_json::to_string(&storage.data.quick_notes)) {
                                let _ = wv.evaluate_script(&format!("window.__STATRA_TOGGLE_NOTES && window.__STATRA_TOGGLE_NOTES({nj});"));
                            }
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ExportData { kind } => {
                        let dl_dir = dirs::download_dir()
                            .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
                            .unwrap_or_else(|| std::path::PathBuf::from("."));
                        let _ = std::fs::create_dir_all(&dl_dir);
                        let ts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let (fname, content) = match kind.as_str() {
                            "passwords" => {
                                let mut csv = String::from("name,url,username,password,note\n");
                                for pw in &storage.data.passwords {
                                    let esc = |v: &str| format!("\"{}\"", v.replace("\"", "\"\""));
                                    csv.push_str(&format!(
                                        "{},{},{},{},{}\n",
                                        esc(&pw.name),
                                        esc(&pw.url),
                                        esc(&pw.username),
                                        esc(&pw.password),
                                        esc("Statra"),
                                    ));
                                }
                                (format!("statra-passwords-{ts}.csv"), csv)
                            }
                            "history" => {
                                let body = serde_json::to_string_pretty(&storage.data.history).unwrap_or_else(|_| "[]".into());
                                (format!("statra-history-{ts}.json"), body)
                            }
                            "bookmarks" => {
                                let mut html = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Statra Bookmarks</TITLE>\n<H1>Statra Bookmarks</H1>\n<DL><p>\n");
                                for bm in &storage.data.bookmarks {
                                    let u = bm.url.replace("\"", "&quot;");
                                    let t = bm.title.replace("<", "&lt;").replace(">", "&gt;");
                                    html.push_str(&format!("    <DT><A HREF=\"{u}\">{t}</A>\n"));
                                }
                                html.push_str("</DL><p>\n");
                                (format!("statra-bookmarks-{ts}.html"), html)
                            }
                            _ => {
                                let (total_ram_mb, process_count) = edge_ram::get_browser_ram_stats();
                                let tab_mem: Vec<serde_json::Value> = state.tabs.iter().map(|t| {
                                    serde_json::json!({
                                        "id": t.id,
                                        "title": t.title,
                                        "url": t.url,
                                        "workspace_id": t.workspace_id,
                                        "unloaded": t.unloaded,
                                        "est_ram_mb": t.est_ram_mb,
                                        "js_mb": t.js_mb,
                                        "dom_nodes": t.dom_nodes,
                                    })
                                }).collect();
                                let bundle = serde_json::json!({
                                    "browser": "Statra",
                                    "version": env!("CARGO_PKG_VERSION"),
                                    "exported_at_unix": ts,
                                    "memory_snapshot": {
                                        "total_ram_mb": total_ram_mb,
                                        "process_count": process_count,
                                        "tabs": tab_mem,
                                    },
                                    "passwords": storage.data.passwords,
                                    "history": storage.data.history,
                                    "bookmarks": storage.data.bookmarks,
                                    "workspaces": state.workspaces,
                                    "quick_notes": storage.data.quick_notes,
                                    "gestures": storage.data.gestures,
                                    "shortcuts": storage.data.shortcuts,
                                    "vivaldi": storage.data.vivaldi,
                                    "prefs": storage.data.prefs,
                                });
                                let body = serde_json::to_string_pretty(&bundle).unwrap_or_else(|_| "{}".into());
                                (format!("statra-full-backup-{ts}.json"), body)
                            }
                        };
                        let out_path = dl_dir.join(&fname);
                        let ok = std::fs::write(&out_path, content).is_ok();
                        if ok {
                            let exp_sz = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
                            storage.downloads.insert(0, DownloadItem {
                                filename: fname.clone(),
                                url: format!("statra://export/{kind}"),
                                path: out_path.to_string_lossy().to_string(),
                                status: "Completed".into(),
                                downloaded_bytes: exp_sz,
                                total_bytes: exp_sz,
                                speed_bps: 0,
                                eta_secs: 0,
                                method: "Statra Export".into(),
                            });
                            let _ = sidebar.evaluate_script("window.__STATRA_DL_ANIM && window.__STATRA_DL_ANIM();");
                            if let Some(aid) = state.active_tab {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let msg = format!("Saved {} to Downloads", fname);
                                    if let (Ok(tj), Ok(mj)) = (serde_json::to_string("Export Complete"), serde_json::to_string(&msg)) {
                                        let _ = wv.evaluate_script(&format!("window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST({tj},{mj});"));
                                    }
                                }
                            }
                        }
                        needs_layout = false;
                    }
                    AppEvent::UnloadOtherSpaces { keep_id } => {
                        for t in state.tabs.iter_mut().filter(|t| {
                            t.workspace_id != keep_id
                                && !(t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings"))
                        }) {
                            t.unloaded = true;
                            t.est_ram_mb = 0.0;
                            t.js_mb = 0.0;
                            tab_views.remove(&t.id);
                        }
                        for ws in state.workspaces.iter_mut() {
                            if ws.id != keep_id {
                                ws.unloaded = true;
                            }
                        }
                        edge_ram::trim_browser_tree_ram(true);
                        if let Some(aid) = state.active_tab {
                            if let Some(wv) = tab_views.get(&aid) {
                                let _ = wv.evaluate_script("window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST('Other Spaces Unloaded','Background spaces unloaded and RAM trimmed.');");
                            }
                        }
                        save_session = true;
                    }
                    AppEvent::SetCustomGradient { css, colors, angle, accent } => {
                        let has_grad = !css.trim().is_empty();
                        let css_clone = css.clone();
                        storage.data.custom_gradient_css = css;
                        storage.data.custom_gradient_colors = colors;
                        storage.data.custom_gradient_angle = angle;
                        if !accent.trim().is_empty() {
                            if let Some(ws) = state.workspaces.iter_mut().find(|w| w.id == state.active_workspace) {
                                ws.accent = accent;
                            }
                        }
                        storage.save();
                        if let Ok(tb_json) = serde_json::to_string(&theme_border_css(&storage)) {
                            for wv in tab_views.values() {
                                let _ = wv.evaluate_script(&format!("window.__ZEN_SET_THEME_BORDER && window.__ZEN_SET_THEME_BORDER({tb_json});"));
                            }
                        }
                        if has_grad {
                            if let (Some(aid), Ok(css_json)) = (state.active_tab, serde_json::to_string(&css_clone)) {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let _ = wv.evaluate_script(&format!(
                                        "(function(bg){{var o=document.getElementById('__statra_theme_pulse');if(o)o.remove();o=document.createElement('div');o.id='__statra_theme_pulse';o.style.cssText='position:fixed;inset:0;pointer-events:none;z-index:2147483645;opacity:0.32;transition:opacity 0.55s ease,transform 0.55s ease;transform:scale(0.97);background:'+bg+';';(document.body||document.documentElement).appendChild(o);requestAnimationFrame(function(){{o.style.opacity='0';o.style.transform='scale(1.03)';}});setTimeout(function(){{if(o&&o.parentNode)o.remove();}},600);}})({css_json});"
                                    ));
                                }
                            }
                        }
                        last_sidebar_json.clear();
                        needs_layout = false;
                    }
                    AppEvent::StartUpdateNow => {
                        if state.update_status.state == "ready" {
                            let ver = state.update_status.latest_version.clone();
                            let msg = format!("Statra v{ver} is staged and ready — no restart forced; it will activate automatically next time you launch.");
                            if let Some(aid) = state.active_tab {
                                if let (Some(wv), Ok(tj), Ok(mj)) = (
                                    tab_views.get(&aid),
                                    serde_json::to_string("Update Started"),
                                    serde_json::to_string(&msg),
                                ) {
                                    let _ = wv.evaluate_script(&format!("window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST({tj},{mj});"));
                                }
                            }
                        } else {
                            let _ = proxy.send_event(AppEvent::CheckForUpdates);
                        }
                        needs_full_ui = false;
                        needs_layout = false;
                    }
                    AppEvent::ToggleFullscreen => {
                        if page_fullscreen {
                            page_fullscreen = false;
                            window_fullscreen = false;
                            if let Some(aid) = state.active_tab {
                                if let Some(wv) = tab_views.get(&aid) {
                                    let _ = wv.evaluate_script("if(document.fullscreenElement&&document.exitFullscreen){document.exitFullscreen();}else if(document.webkitFullscreenElement&&document.webkitExitFullscreen){document.webkitExitFullscreen();}");
                                }
                            }
                        } else {
                            window_fullscreen = !window_fullscreen;
                        }
                        let fs = if window_fullscreen {
                            Some(tao::window::Fullscreen::Borderless(None))
                        } else {
                            None
                        };
                        window.set_fullscreen(fs);
                        needs_full_ui = false;
                    }
                    AppEvent::SetPageFullscreen { active } => {
                        page_fullscreen = active;
                        let fs = if page_fullscreen || window_fullscreen {
                            Some(tao::window::Fullscreen::Borderless(None))
                        } else {
                            None
                        };
                        window.set_fullscreen(fs);
                        needs_full_ui = false;
                    }
                    AppEvent::Relayout => {
                        needs_full_ui = false;
                    }
                }

                if save_session {
                    sync_live_urls_into_state(&mut state, &tab_views);
                state.snapshot_to_storage(&mut storage);
                }
                if needs_layout {
                    let show_hover_wc = !(storage.data.vivaldi.tab_position == "top" && !state.compact_mode);
                    if let Some(aid) = state.active_tab {
                        if let Some(wv) = tab_views.get(&aid) {
                            let _ = wv.evaluate_script(&format!("window.__STATRA_SET_HOVER_WC && window.__STATRA_SET_HOVER_WC({show_hover_wc});"));
                        }
                    }
                    enforce_memory_budget(&mut state, &mut tab_views, &storage.data.vivaldi);
                    sync_layout_width(&window, &sidebar, sidebar_hwnd, &state, &tab_views, &glance_view, glance_url.as_deref().map(|u| u.starts_with("chrome-extension://") || u.starts_with("edge-extension://") || u.contains("__statra_ext=")).unwrap_or(false), current_sb_w, &storage.data.vivaldi, window_fullscreen || page_fullscreen);
                    if let Some(gv) = &glance_view {
                        let _ = gv.focus();
                    } else if let Some(aid) = state.active_tab {
                        if let Some(wv) = tab_views.get(&aid) {
                            let _ = wv.focus();
                        }
                    }
                }
                if needs_full_ui {
                    sync_chrome_ui(&sidebar, &state, &tab_views, &mod_mgr, &shields, &storage, &mut last_chrome_css, &mut last_sidebar_json, &detected_browsers);
                }
            }
            _ => {}
        }
    });
}

fn make_rect(x: f64, y: f64, w: f64, h: f64, scale: f64) -> Rect {
    #[cfg(target_os = "windows")]
    {
        Rect {
            position: PhysicalPosition::new((x * scale).round() as i32, (y * scale).round() as i32).into(),
            size: PhysicalSize::new((w * scale).round().max(1.0) as u32, (h * scale).round().max(1.0) as u32).into(),
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = scale;
        Rect {
            position: LogicalPosition::new(x, y).into(),
            size: LogicalSize::new(w.max(1.0), h.max(1.0)).into(),
        }
    }
}

fn position_glance(size: LogicalSize<f64>, scale: f64, content_x: f64, content_y: f64, content_w: f64, content_h: f64, glance_view: &Option<WebView>, is_ext_popup: bool) {
    if let Some(gv) = glance_view {
        let (gx, gy, gw, gh) = if is_ext_popup {
            let w = 390.0_f64.min((content_w - 24.0).max(320.0));
            let h = 580.0_f64.min((content_h - 60.0).max(340.0));
            let x = content_x + 12.0;
            let y = (content_y + 46.0).min((size.height - h - 12.0).max(12.0));
            (x, y, w, h)
        } else {
            let w = (content_w * 0.82).clamp(360.0, content_w - 32.0);
            let h = (content_h * 0.80).clamp(280.0, content_h - 68.0);
            let x = content_x + ((content_w - w) / 2.0).max(16.0);
            let y = content_y + ((content_h - h) / 2.0).max(52.0).min(size.height - h - 12.0);
            (x, y, w, h)
        };
        let _ = gv.set_visible(true);
        let _ = gv.set_bounds(make_rect(gx, gy, gw, gh, scale));
    }
}

fn set_tab_webview_visibility(wv: &WebView, visible: bool, rect: Option<Rect>) {
    if visible {
        if let Some(r) = rect {
            let _ = wv.set_bounds(r);
        }
        let _ = wv.set_visible(true);
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::WidgetExt;
            use wry::WebViewExtUnix;
            let webview = wv.webview();
            webview.set_child_visible(true);
            webview.show();
            if webview.has_window() {
                if let Some(gw) = webview.window() {
                    gw.show();
                    gw.raise();
                }
            }
            webview.queue_draw();
        }
    } else {
        let _ = wv.set_bounds(Rect {
            position: LogicalPosition::new(-10000.0, -10000.0).into(),
            size: LogicalSize::new(1.0, 1.0).into(),
        });
        let _ = wv.set_visible(false);
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::WidgetExt;
            use wry::WebViewExtUnix;
            let webview = wv.webview();
            webview.set_child_visible(false);
            webview.hide();
            if webview.has_window() {
                if let Some(gw) = webview.window() {
                    gw.lower();
                    gw.hide();
                }
            }
        }
    }
}

fn sync_floating_sidebar_only(
    window: &tao::window::Window,
    sidebar: &WebView,
    sidebar_hwnd: isize,
    sb_w: f64,
    vivaldi: &VivaldiConfig,
) {
    let scale = window.scale_factor();
    #[cfg(target_os = "linux")]
    let size = {
        use gtk::prelude::WidgetExt;
        use tao::platform::unix::WindowExtUnix;
        let gw = window.gtk_window();
        let aw = gw.allocated_width() as f64;
        let ah = gw.allocated_height() as f64;
        if aw > 100.0 && ah > 100.0 {
            LogicalSize::new(aw, ah)
        } else {
            window.inner_size().to_logical::<f64>(scale)
        }
    };
    #[cfg(not(target_os = "linux"))]
    let size = window.inner_size().to_logical::<f64>(scale);

    let pos = vivaldi.tab_position.as_str();
    if pos == "top" || pos == "bottom" {
        let bar_h = sb_w.clamp(COMPACT_HANDLE_WIDTH, horiz_bar_height(vivaldi));
        let bar_y = if pos == "bottom" { (size.height - bar_h).max(0.0) } else { 0.0 };
        set_tab_webview_visibility(sidebar, true, Some(make_rect(0.0, bar_y, size.width.max(100.0), bar_h, scale)));
    } else {
        let max_sb = effective_sidebar_width(vivaldi);
        let w = sb_w.clamp(COMPACT_HANDLE_WIDTH, max_sb);
        let bar_x = if pos == "right" { (size.width - w).max(0.0) } else { 0.0 };
        set_tab_webview_visibility(sidebar, true, Some(make_rect(bar_x, 0.0, w, size.height, scale)));
    }
    #[cfg(target_os = "windows")]
    {
        edge_ram::raise_child_hwnd(sidebar_hwnd);
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::WidgetExt;
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewExtUnix;
        if sidebar.webview().has_window() {
            if let Some(gw) = sidebar.webview().window() {
                gw.raise();
            }
        }
        window.gtk_window().queue_draw();
    }
}

fn sync_layout_width(
    window: &tao::window::Window,
    sidebar: &WebView,
    sidebar_hwnd: isize,
    state: &BrowserState,
    tab_views: &HashMap<u64, WebView>,
    glance_view: &Option<WebView>,
    glance_is_ext: bool,
    sb_w: f64,
    vivaldi: &VivaldiConfig,
    is_fullscreen: bool,
) {
    let scale = window.scale_factor();
    #[cfg(target_os = "linux")]
    let size = {
        use gtk::prelude::WidgetExt;
        use tao::platform::unix::WindowExtUnix;
        let gw = window.gtk_window();
        let aw = gw.allocated_width() as f64;
        let ah = gw.allocated_height() as f64;
        if aw > 100.0 && ah > 100.0 {
            LogicalSize::new(aw, ah)
        } else {
            window.inner_size().to_logical::<f64>(scale)
        }
    };
    #[cfg(not(target_os = "linux"))]
    let size = window.inner_size().to_logical::<f64>(scale);

    if is_fullscreen {
        set_tab_webview_visibility(sidebar, false, None);
        let content_w = size.width.max(100.0);
        let content_h = size.height.max(100.0);
        for (id, wv) in tab_views {
            if Some(*id) != state.active_tab && Some(*id) != state.split_tab {
                set_tab_webview_visibility(wv, false, None);
            }
        }
        if let Some(aid) = state.active_tab {
            if let Some(wv) = tab_views.get(&aid) {
                let w = if state.split_tab.is_some() { content_w / 2.0 } else { content_w };
                set_tab_webview_visibility(wv, true, Some(make_rect(0.0, 0.0, w, content_h, scale)));
            }
        }
        if let Some(sid) = state.split_tab {
            if let Some(wv) = tab_views.get(&sid) {
                let half = content_w / 2.0;
                set_tab_webview_visibility(wv, true, Some(make_rect(half, 0.0, half, content_h, scale)));
            }
        }
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::WidgetExt;
            use tao::platform::unix::WindowExtUnix;
            window.gtk_window().queue_draw();
        }
        position_glance(size, scale, 0.0, 0.0, content_w, content_h, glance_view, glance_is_ext);
        return;
    }

    let pos = vivaldi.tab_position.as_str();
    let float_zen = state.compact_mode && (vivaldi.zen_float_bar || vivaldi.zen_translucent_bar);

    if pos == "top" || pos == "bottom" {
        let bar_h = sb_w.clamp(COMPACT_HANDLE_WIDTH, horiz_bar_height(vivaldi));
        let content_w = size.width.max(100.0);
        let (bar_y, content_y, content_h) = if float_zen {
            let by = if pos == "bottom" { (size.height - bar_h).max(0.0) } else { 0.0 };
            let cy = if pos == "bottom" { 0.0 } else { COMPACT_HANDLE_WIDTH };
            (by, cy, (size.height - COMPACT_HANDLE_WIDTH).max(100.0))
        } else if pos == "bottom" {
            ((size.height - bar_h).max(0.0), 0.0, (size.height - bar_h).max(100.0))
        } else {
            (0.0, bar_h, (size.height - bar_h).max(100.0))
        };

        set_tab_webview_visibility(sidebar, true, Some(make_rect(0.0, bar_y, content_w, bar_h, scale)));

        for (id, wv) in tab_views {
            if Some(*id) != state.active_tab && Some(*id) != state.split_tab {
                set_tab_webview_visibility(wv, false, None);
            }
        }
        if let Some(aid) = state.active_tab {
            if let Some(wv) = tab_views.get(&aid) {
                let w = if state.split_tab.is_some() { content_w / 2.0 } else { content_w };
                set_tab_webview_visibility(wv, true, Some(make_rect(0.0, content_y, w, content_h, scale)));
            }
        }
        if let Some(sid) = state.split_tab {
            if let Some(wv) = tab_views.get(&sid) {
                let half = content_w / 2.0;
                set_tab_webview_visibility(wv, true, Some(make_rect(half, content_y, half, content_h, scale)));
            }
        }
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::WidgetExt;
            use tao::platform::unix::WindowExtUnix;
            use wry::WebViewExtUnix;
            if float_zen && state.compact_peek && sidebar.webview().has_window() {
                if let Some(gw) = sidebar.webview().window() {
                    gw.raise();
                }
            }
            window.gtk_window().queue_draw();
        }
        #[cfg(target_os = "windows")]
        if float_zen {
            edge_ram::raise_child_hwnd(sidebar_hwnd);
        }
        position_glance(size, scale, 0.0, content_y, content_w, content_h, glance_view, glance_is_ext);
        return;
    }

    let max_sb = effective_sidebar_width(vivaldi);
    let sb_w = sb_w.clamp(COMPACT_HANDLE_WIDTH, max_sb);
    let (bar_x, content_x, content_w) = if float_zen {
        let bx = if pos == "right" { (size.width - sb_w).max(0.0) } else { 0.0 };
        let cx = if pos == "right" { 0.0 } else { COMPACT_HANDLE_WIDTH };
        (bx, cx, (size.width - COMPACT_HANDLE_WIDTH).max(100.0))
    } else if pos == "right" {
        ((size.width - sb_w).max(0.0), 0.0, (size.width - sb_w).max(100.0))
    } else {
        (0.0, sb_w, (size.width - sb_w).max(100.0))
    };

    set_tab_webview_visibility(sidebar, true, Some(make_rect(bar_x, 0.0, sb_w, size.height, scale)));

    for (id, wv) in tab_views {
        if Some(*id) != state.active_tab && Some(*id) != state.split_tab {
            set_tab_webview_visibility(wv, false, None);
        }
    }
    if let Some(aid) = state.active_tab {
        if let Some(wv) = tab_views.get(&aid) {
            let w = if state.split_tab.is_some() { content_w / 2.0 } else { content_w };
            set_tab_webview_visibility(wv, true, Some(make_rect(content_x, 0.0, w, size.height, scale)));
        }
    }
    if let Some(sid) = state.split_tab {
        if let Some(wv) = tab_views.get(&sid) {
            let half = content_w / 2.0;
            set_tab_webview_visibility(wv, true, Some(make_rect(content_x + half, 0.0, half, size.height, scale)));
        }
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::WidgetExt;
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewExtUnix;
        if float_zen && state.compact_peek && sidebar.webview().has_window() {
            if let Some(gw) = sidebar.webview().window() {
                gw.raise();
            }
        }
        window.gtk_window().queue_draw();
    }
    #[cfg(target_os = "windows")]
    if float_zen {
        edge_ram::raise_child_hwnd(sidebar_hwnd);
    }
    position_glance(size, scale, content_x, 0.0, content_w, size.height, glance_view, glance_is_ext);
}



fn enforce_memory_budget(state: &mut BrowserState, tab_views: &mut HashMap<u64, WebView>, vivaldi: &VivaldiConfig) {
    let now = state::now_secs();
    let active = state.active_tab;
    let split = state.split_tab;
    let max_live = vivaldi.max_live_tabs;
    // Never hibernate any untouched tab in less than 1 hour (60 minutes)
    let eff_mins = if vivaldi.tab_hibernate_mins > 0 { vivaldi.tab_hibernate_mins.max(60) } else { 0 };
    let idle_secs = eff_mins.saturating_mul(60);

    let mut candidates: Vec<(u64, u64)> = state
        .tabs
        .iter()
        .filter(|t| {
            !t.unloaded
                && tab_views.contains_key(&t.id)
                && Some(t.id) != active
                && Some(t.id) != split
                && !t.pinned
                && !t.playing_audio
                && !(t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings"))
        })
        .map(|t| (t.id, t.last_active_ts))
        .collect();

    candidates.sort_by_key(|&(_, ts)| ts);

    let mut unloaded_any = false;
    for (tid, ts) in candidates {
        let idle_for = now.saturating_sub(ts);
        let over_cap = max_live > 0 && tab_views.len() > max_live && idle_for >= 3600;
        let idle_expired = idle_secs > 0 && idle_for >= idle_secs;
        if over_cap || idle_expired {
            tab_views.remove(&tid);
            if let Some(t) = state.tabs.iter_mut().find(|t| t.id == tid) {
                t.unloaded = true;
                t.playing_audio = false;
                t.preview.clear();
                t.preview_img.clear();
            }
            unloaded_any = true;
        }
    }
    if unloaded_any {
        edge_ram::trim_browser_tree_ram(false);
    }
}

fn sync_chrome_ui(
    sidebar: &WebView,
    state: &BrowserState,
    tab_views: &HashMap<u64, WebView>,
    mod_mgr: &ModManager,
    shields: &ShieldsEngine,
    storage: &Storage,
    last_chrome_css: &mut String,
    last_sidebar_json: &mut String,
    detected_browsers: &[importer::DetectedBrowser],
) {
    let active_url = state
        .active_tab_ref()
        .filter(|t| !(t.url.starts_with("statra://") || t.url.starts_with("zen://")))
        .map(|t| t.url.as_str())
        .or_else(|| {
            state
                .tabs
                .iter()
                .rev()
                .find(|t| t.workspace_id == state.active_workspace && !(t.url.starts_with("statra://") || t.url.starts_with("zen://")))
                .map(|t| t.url.as_str())
        })
        .unwrap_or("https://search.brave.com");
    let active_host = extract_host(active_url);
    let active_tab_id = state.active_tab.unwrap_or(0);

    let snapshot = UiSnapshot {
        version: env!("CARGO_PKG_VERSION").into(),
        incognito: state.incognito,
        workspaces: state.workspaces.clone(),
        active_workspace: state.active_workspace.clone(),
        essentials: state.essentials.clone(),
        folders: state.workspace_folders(),
        tabs: state.workspace_tabs().into_iter().map(|mut t| { t.preview.clear(); t.preview_img.clear(); t }).collect(),
        all_tabs: state.tabs.iter().map(|t| { let mut c = t.clone(); c.preview.clear(); c.preview_img.clear(); c }).collect(),
        mru_tabs: if state.ctrl_tab_open { state.mru_filtered_tabs(storage.data.cycle_other_spaces, storage.data.cycle_unloaded_tabs) } else { Vec::new() },
        active_tab: state.active_tab,
        split_tab: state.split_tab,
        compact_mode: state.compact_mode,
        compact_peek: state.compact_peek,
        mods: mod_mgr.mod_infos(),
        scripts_count: mod_mgr.userscripts.len(),
        extensions_count: storage.data.extensions.len(),
        extensions: storage.data.extensions.clone(),
        active_host: active_host.clone(),
        active_secure: active_url.starts_with("https://") || (active_url.starts_with("statra://") || active_url.starts_with("zen://")),
        active_shield: storage.shield_for(&active_host),
        active_permissions: storage.permissions_for(&active_host),
        active_blocked_count: shields.count_for(active_tab_id),
        active_bookmarked: storage.is_bookmarked(active_url),
        bookmarks: storage.data.bookmarks.clone(),
        passwords: storage.data.passwords.clone(),
        detected_browsers: detected_browsers.to_vec(),
        adblock_paused_globally: storage.data.adblock_paused_globally,
        block_yt_shorts: storage.data.block_yt_shorts,
        total_ram_mb: {
            let (mb, _) = edge_ram::get_browser_ram_stats();
            (mb * 10.0).round() / 10.0
        },
        process_count: edge_ram::get_browser_ram_stats().1,
        history: storage.data.history.clone(),
        downloads: storage.downloads.clone(),
        downloading_active: state.downloading_active,
        ui_font: storage.data.ui_font.clone(),
        search_engine: storage.data.search_engine.clone(),
        sidebar_anim_ms: storage.data.sidebar_anim_ms,
        restore_session: storage.data.restore_session,
        alt_tab_switcher_enabled: storage.data.alt_tab_switcher_enabled,
        cycle_other_spaces: storage.data.cycle_other_spaces,
        cycle_unloaded_tabs: storage.data.cycle_unloaded_tabs,
        theme_preset: storage.data.theme_preset.clone(),
        tab_layout: storage.data.tab_layout.clone(),
        image_theme: storage.data.image_theme.clone(),
        custom_image_theme: storage.data.custom_image_theme.clone(),
        toolbar: storage.data.toolbar.clone(),
        vivaldi: storage.data.vivaldi.clone(),
        network: storage.data.network.clone(),
        ai: storage.data.ai.clone(),
        tts: storage.data.tts.clone(),
        voice_catalog: tts_ai_sync::voice_catalog(),
        voice_status: state.voice_status.clone(),
        sync: storage.data.sync.clone(),
        sync_status: state.sync_status.clone(),
        update_status: state.update_status.clone(),
        prefs: storage.data.prefs.clone(),
        shortcuts: storage.data.shortcuts.clone(),
        flags: storage.data.flags.clone(),
        tts_playing: state.tts_playing,
        config_dir: storage.root.to_string_lossy().to_string(),
        ctrl_tab_open: state.ctrl_tab_open,
        max_workspaces: MAX_WORKSPACES,
        gestures: storage.data.gestures.clone(),
        quick_notes: storage.data.quick_notes.clone(),
        custom_gradient_css: storage.data.custom_gradient_css.clone(),
        custom_gradient_colors: storage.data.custom_gradient_colors.clone(),
        custom_gradient_angle: storage.data.custom_gradient_angle,
    };

    if let Ok(json) = serde_json::to_string(&snapshot) {
        if json != *last_sidebar_json {
            *last_sidebar_json = json.clone();
            let _ = sidebar.evaluate_script(&format!("window.__ZEN_RENDER({json});"));
        }
        for t in &state.tabs {
            if Some(t.id) != state.active_tab && Some(t.id) != state.split_tab {
                continue;
            }
            if t.url.starts_with("statra://settings") || t.url.starts_with("zen://settings") {
                if let Some(wv) = tab_views.get(&t.id) {
                    let _ = wv.evaluate_script(&format!("window.__ZEN_SETTINGS_RENDER({json});"));
                }
            } else if t.url.starts_with("statra://newtab") || t.url.starts_with("zen://newtab") {
                if let Some(wv) = tab_views.get(&t.id) {
                    let _ = wv.evaluate_script(&format!("window.__ZEN_NEWTAB_RENDER({json});"));
                }
            } else if t.url.starts_with("statra://welcome") {
                if let Some(wv) = tab_views.get(&t.id) {
                    let _ = wv.evaluate_script(&format!("window.__ZEN_WELCOME_RENDER({json});"));
                }
            }
        }
    }

    let css = mod_mgr.combined_chrome_css();
    if css != *last_chrome_css {
        *last_chrome_css = css.clone();
        if let Ok(css_json) = serde_json::to_string(&css) {
            let _ = sidebar.evaluate_script(&format!("window.__ZEN_APPLY_CSS({css_json});"));
        }
        let ov_css = mod_mgr.combined_overlay_css();
        if let Ok(ov_json) = serde_json::to_string(&ov_css) {
            let script = format!("if(window.__STATRA_SET_OVERLAY_MOD_CSS) window.__STATRA_SET_OVERLAY_MOD_CSS({ov_json});");
            for wv in tab_views.values() {
                let _ = wv.evaluate_script(&script);
            }
        }
    }
}
