use crate::storage::SiteShieldConfig;
use adblock::request::Request;
use adblock::Engine;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Comprehensive EasyList + EasyPrivacy + Brave + DDG anti-tracking & search-telemetry rules.
/// Carefully curated to block trackers, adtech, session replay, social pixels, data brokers,
/// fingerprinting scripts, and search-engine telemetry WITHOUT breaking logins, CAPTCHAs,
/// CDNs, fonts, payments, or YouTube playback.
const BUILTIN_RULES: &[&str] = &[
    // --- Search-Engine Telemetry (Google / Bing / DuckDuckGo / Yahoo / Yandex / Baidu) ---
    "||google.com/gen_204^",
    "||google.com/client_204^",
    "||google.com/async/bgasy^",
    "||google.com/complete/log^",
    "||play.google.com/log^",
    "||ogs.google.com/u/0/log^",
    "||fundingchoicesmessages.google.com^",
    "||bing.com/fd/ls/lsp.aspx^",
    "||bat.bing.com^",
    "||c.bing.com^",
    "||clarity.ms^",
    "||browser.events.data.msn.com^",
    "||vortex.data.microsoft.com^",
    "||telemetry.microsoft.com^",
    "||improving.duckduckgo.com^",
    "||geo.yahoo.com^",
    "||udc.yahoo.com^",
    "||mc.yandex.ru^",
    "||hm.baidu.com^",
    // --- YouTube Ads & Telemetry (video playback streams on googlevideo.com untouched) ---
    "||ads.youtube.com^",
    "||youtube.com/api/stats/ads^",
    "||youtube.com/pagead/^",
    "||youtube.com/pcs/activeview^",
    "||youtube.com/get_midroll_info^",
    // --- Major Ad Networks & RTB ---
    "||doubleclick.net^",
    "||googlesyndication.com^",
    "||googleadservices.com^",
    "||adservice.google.com^",
    "||pagead2.googlesyndication.com^",
    "||tpc.googlesyndication.com^",
    "||2mdn.net^",
    "||taboola.com^",
    "||outbrain.com^",
    "||criteo.com^",
    "||criteo.net^",
    "||adnxs.com^",
    "||pubmatic.com^",
    "||rubiconproject.com^",
    "||openx.net^",
    "||casalemedia.com^",
    "||indexww.com^",
    "||adsrvr.org^",
    "||amazon-adsystem.com^",
    "||media.net^",
    "||smartadserver.com^",
    "||bidswitch.net^",
    "||sharethrough.com^",
    "||triplelift.com^",
    "||33across.com^",
    "||sovrn.com^",
    "||lijit.com^",
    "||mgid.com^",
    "||revcontent.com^",
    "||popads.net^",
    "||propellerads.com^",
    "||teads.tv^",
    "||spotxchange.com^",
    "||yieldmo.com^",
    "||gumgum.com^",
    "||kargo.com^",
    "||zemanta.com^",
    "||adroll.com^",
    "||rlcdn.com^",
    // --- Analytics, Tag Managers & Data Brokers ---
    "||google-analytics.com^",
    "||analytics.google.com^",
    "||googletagmanager.com^",
    "||scorecardresearch.com^",
    "||quantserve.com^",
    "||comscore.com^",
    "||chartbeat.com^",
    "||chartbeat.net^",
    "||parsely.com^",
    "||bam.nr-data.net^",
    "||segment.io^",
    "||api.segment.io^",
    "||cdn.segment.com^",
    "||mixpanel.com^",
    "||amplitude.com^",
    "||heapanalytics.com^",
    "||posthog.com^",
    "||pendo.io^",
    "||snowplow.io^",
    "||kissmetrics.com^",
    "||omtrdc.net^",
    "||2o7.net^",
    "||demdex.net^",
    "||everesttech.net^",
    "||adobedtm.com^",
    "||tiqcdn.com^",
    "||tealiumiq.com^",
    "||ensighten.com^",
    "||braze.com^",
    "||appboycdn.com^",
    "||branch.io^",
    "||appsflyer.com^",
    "||adjust.com^",
    "||kochava.com^",
    "||singular.net^",
    "||onesignal.com^",
    "||clevertap.com^",
    "||moengage.com^",
    "||webengage.com^",
    "||js.hs-analytics.net^",
    "||js.hs-banner.com^",
    "||js.hscollectedforms.net^",
    "||track.hubspot.com^",
    "||pardot.com^",
    "||munchkin.marketo.net^",
    "||krxd.net^",
    "||bluekai.com^",
    "||bkrtx.com^",
    "||exelator.com^",
    "||eyeota.net^",
    "||agkn.com^",
    "||tapad.com^",
    "||lotame.com^",
    "||crwdcntrl.net^",
    "||id5-sync.com^",
    "||uidapi.com^",
    "||liveramp.com^",
    "||pippio.com^",
    "||liadm.com^",
    "||sentry.io^",
    // --- Session Replay & Heatmaps ---
    "||hotjar.com^",
    "||fullstory.com^",
    "||logrocket.com^",
    "||cdn.lr-ingest.io^",
    "||mouseflow.com^",
    "||crazyegg.com^",
    "||luckyorange.com^",
    "||inspectlet.com^",
    "||smartlook.com^",
    "||contentsquare.net^",
    "||quantummetric.com^",
    "||glassboxdigital.io^",
    // --- Social Tracking Pixels ---
    "||pixel.facebook.com^",
    "||connect.facebook.net/en_US/fbevents.js^",
    "||connect.facebook.net/signals/^",
    "||facebook.com/tr^",
    "||analytics.tiktok.com^",
    "||business-api.tiktok.com^",
    "||ads-twitter.com^",
    "||analytics.twitter.com^",
    "||t.co/i/adsct^",
    "||px.ads.linkedin.com^",
    "||snap.licdn.com^",
    "||tr.snapchat.com^",
    "||sc-static.net/scevent^",
    "||ct.pinterest.com^",
    "||ads.pinterest.com^",
    "||alb.reddit.com^",
    "||events.reddit.com^",
    "||pixel.reddit.com^",
    "||pixel.wp.com^",
    // --- Commercial Fingerprinting Scripts ---
    "||fpjs.io^",
    "||fpcdn.io^",
    "||fingerprintjs.com^",
    "||openfpcdn.io^",
    "||maxmind.com/js/device.js^",
    "||iovation.com^",
    "||h.online-metrix.net^",
];

/// Host / URL-substring patterns intercepted in JS (`fetch`, `XHR`, `sendBeacon`, `Image`, `<script>`).
const BLOCKED_HOSTS_JS: &[&str] = &[
    // Search-engine telemetry (With-AI & No-AI)
    "google.com/gen_204",
    "google.com/client_204",
    "google.com/async/bgasy",
    "google.com/complete/log",
    "play.google.com/log",
    "ogs.google.com/u/0/log",
    "fundingchoicesmessages.google.com",
    "bing.com/fd/ls/lsp.aspx",
    "bat.bing.com",
    "c.bing.com",
    "clarity.ms",
    "browser.events.data.msn.com",
    "vortex.data.microsoft.com",
    "telemetry.microsoft.com",
    "improving.duckduckgo.com",
    "geo.yahoo.com",
    "udc.yahoo.com",
    "mc.yandex.ru",
    "hm.baidu.com",
    // YouTube ads & telemetry
    "youtube.com/pagead/",
    "youtube.com/api/stats/ads",
    "youtube.com/pcs/activeview",
    "youtube.com/get_midroll_info",
    "ads.youtube.com",
    // Ad networks & RTB
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.",
    "2mdn.net",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "criteo.net",
    "adnxs.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "indexww.com",
    "adsrvr.org",
    "amazon-adsystem.com",
    "media.net",
    "smartadserver.com",
    "bidswitch.net",
    "sharethrough.com",
    "triplelift.com",
    "33across.com",
    "sovrn.com",
    "lijit.com",
    "mgid.com",
    "revcontent.com",
    "popads.net",
    "propellerads.com",
    "teads.tv",
    "spotxchange.com",
    "yieldmo.com",
    "gumgum.com",
    "kargo.com",
    "zemanta.com",
    "adroll.com",
    "rlcdn.com",
    // Analytics & data brokers
    "google-analytics.com",
    "analytics.google.com",
    "googletagmanager.com",
    "scorecardresearch.com",
    "quantserve.com",
    "comscore.com",
    "chartbeat.com",
    "chartbeat.net",
    "parsely.com",
    "bam.nr-data.net",
    "api.segment.io",
    "cdn.segment.com",
    "segment.io",
    "mixpanel.com",
    "amplitude.com",
    "heapanalytics.com",
    "posthog.com",
    "pendo.io",
    "snowplow.io",
    "kissmetrics.com",
    "omtrdc.net",
    "2o7.net",
    "demdex.net",
    "everesttech.net",
    "adobedtm.com",
    "tiqcdn.com",
    "tealiumiq.com",
    "ensighten.com",
    "braze.com",
    "appboycdn.com",
    "branch.io",
    "appsflyer.com",
    "adjust.com",
    "kochava.com",
    "singular.net",
    "onesignal.com",
    "clevertap.com",
    "moengage.com",
    "webengage.com",
    "js.hs-analytics.net",
    "js.hs-banner.com",
    "js.hscollectedforms.net",
    "track.hubspot.com",
    "pardot.com",
    "munchkin.marketo.net",
    "krxd.net",
    "bluekai.com",
    "bkrtx.com",
    "exelator.com",
    "eyeota.net",
    "agkn.com",
    "tapad.com",
    "lotame.com",
    "crwdcntrl.net",
    "id5-sync.com",
    "uidapi.com",
    "liveramp.com",
    "pippio.com",
    "liadm.com",
    // Session replay & heatmaps
    "hotjar.com",
    "fullstory.com",
    "logrocket.com",
    "cdn.lr-ingest.io",
    "mouseflow.com",
    "crazyegg.com",
    "luckyorange.com",
    "inspectlet.com",
    "smartlook.com",
    "contentsquare.net",
    "quantummetric.com",
    "glassboxdigital.io",
    // Social pixels
    "pixel.facebook.com",
    "connect.facebook.net/en_us/fbevents",
    "connect.facebook.net/signals/",
    "facebook.com/tr?",
    "analytics.tiktok.com",
    "business-api.tiktok.com",
    "ads-twitter.com",
    "analytics.twitter.com",
    "t.co/i/adsct",
    "px.ads.linkedin.com",
    "snap.licdn.com",
    "tr.snapchat.com",
    "sc-static.net/scevent",
    "ct.pinterest.com",
    "ads.pinterest.com",
    "alb.reddit.com",
    "events.reddit.com",
    "pixel.reddit.com",
    "pixel.wp.com",
    // Fingerprinting scripts
    "fpjs.io",
    "fpcdn.io",
    "fingerprintjs.com",
    "openfpcdn.io",
    "maxmind.com/js/device.js",
    "iovation.com",
    "h.online-metrix.net",
];

/// Critical infrastructure that must NEVER be blocked so logins, CAPTCHAs, CDNs,
/// fonts, payments, and video playback always stay 100% functional.
const SAFE_ALLOWLIST_JS: &[&str] = &[
    "accounts.google.com",
    "oauth2.googleapis.com",
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "challenges.cloudflare.com",
    "hcaptcha.com",
    "recaptcha.net",
    "google.com/recaptcha",
    "js.stripe.com",
    "checkout.stripe.com",
    "checkout.razorpay.com",
    "paypal.com/sdk",
    "cdn.jsdelivr.net",
    "cdnjs.cloudflare.com",
    "unpkg.com",
    "ajax.googleapis.com",
    "github.githubassets.com",
    "googlevideo.com",
    "ytimg.com",
    "ggpht.com",
];

/// Global ClearURLs / Brave query-string tracking parameters stripped on navigation.
const GLOBAL_TRACKING_PARAMS: &[&str] = &[
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content",
    "utm_id", "utm_cid", "utm_reader", "utm_name", "utm_social", "utm_social-type",
    "utm_brand", "utm_pubreferrer", "utm_swu",
    "fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "yclid",
    "ttclid", "twclid", "li_fat_id", "epik", "sccid", "sclid", "irclickid", "rdt_cid",
    "mc_cid", "mc_eid", "_hsenc", "_hsmi", "hsctatracking", "mkt_tok",
    "igshid", "igsh", "ref_src", "ref_url", "spm", "scm",
    "vero_id", "oly_enc_id", "oly_anon_id", "_openstat", "wickedid",
    "pk_campaign", "pk_kwd", "pk_source", "pk_medium", "pk_content",
    "mtm_campaign", "mtm_source", "mtm_medium", "mtm_kwd", "mtm_content",
    "__twitter_impression", "s_cid", "cmpid", "ncid", "sr_share", "wprov",
];

/// Search-engine specific tracking parameters (only stripped on Google / Bing hosts).
const GOOGLE_TRACKING_PARAMS: &[&str] = &[
    "ved", "ei", "gs_lcrp", "gs_lcp", "sclient", "sourceid", "aqs",
    "iflsig", "sca_esv", "uact", "sxsrf", "bih", "biw", "dpr", "rlz",
];

const BING_TRACKING_PARAMS: &[&str] = &[
    "cvid", "form", "pc", "qs", "sp", "pq", "sc", "sk", "ghsh", "ghacc", "ghpl",
];

const YOUTUBE_TRACKING_PARAMS: &[&str] = &[
    "si", "pp", "feature",
];

const COSMETIC_AD_CSS: &str = r#"
[id*="google_ads"], [class*="ad-container"], [class*="ad-banner"], [class*="sponsored-ad"],
.ytp-ad-overlay-container, .ytp-ad-message-container, ytd-ad-slot-renderer,
ytd-promoted-sparkles-web-renderer, #masthead-ad, ytd-banner-promo-renderer,
iframe[src*="doubleclick"], iframe[src*="googlesyndication"], ins.adsbygoogle {
  display: none !important;
}
"#;

const COOKIE_BANNER_CSS: &str = r#"
#onetrust-banner-sdk, .onetrust-pc-dark-filter, #CybotCookiebotDialog,
[class*="cookie-banner"], [id*="cookie-banner"], [class*="cookie-consent"],
[id*="cookie-consent"], .fc-consent-root, .qc-cmp2-container {
  display: none !important;
}
"#;

pub struct ShieldsEngine {
    engine: Engine,
    pub blocked_counts: HashMap<u64, u64>, // tab_id -> blocked count
}

fn percent_decode_url(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| input.to_string())
}

impl ShieldsEngine {
    pub fn new(config_root: &Path) -> Self {
        let mut rules: Vec<String> = BUILTIN_RULES.iter().map(|s| s.to_string()).collect();

        // Load any custom EasyList / EasyPrivacy filter lists dropped into filters/
        let filters_dir = config_root.join("filters");
        let _ = fs::create_dir_all(&filters_dir);
        if let Ok(entries) = fs::read_dir(&filters_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("txt") {
                    if let Ok(text) = fs::read_to_string(&p) {
                        for line in text.lines() {
                            let l = line.trim();
                            if !l.is_empty() && !l.starts_with('!') {
                                rules.push(l.to_string());
                            }
                        }
                    }
                }
            }
        }

        let engine = Engine::new_with_list_text(rules.join("\n"));
        Self {
            engine,
            blocked_counts: HashMap::new(),
        }
    }

    pub fn should_block_navigation(&self, url: &str, source_url: &str, cfg: &SiteShieldConfig) -> bool {
        if !cfg.enabled || !cfg.block_ads_trackers {
            return false;
        }
        let low = url.to_ascii_lowercase();
        if SAFE_ALLOWLIST_JS.iter().any(|ok| low.contains(ok)) {
            return false;
        }
        if let Ok(req) = Request::new(url, source_url, "document", "") {
            let res = self.engine.check_network_request(&req);
            return res.filter.is_some() && res.exception.is_none();
        }
        false
    }

    /// Unwraps known bounce/click-tracking redirectors (Google `/url?q=`, Facebook `l.php?u=`,
    /// Reddit `out.reddit.com/?url=`) and strips ClearURLs / Brave tracking query parameters.
    /// Returns `(cleaned_url, num_params_or_redirects_stripped)`.
    pub fn strip_tracking_params(&self, raw_url: &str, cfg: &SiteShieldConfig) -> (String, usize) {
        if !cfg.enabled || !cfg.block_ads_trackers {
            return (raw_url.to_string(), 0);
        }
        if !(raw_url.starts_with("http://") || raw_url.starts_with("https://")) {
            return (raw_url.to_string(), 0);
        }

        let mut current = raw_url.to_string();
        let mut stripped: usize = 0;

        // 1. Unwrap bounce redirectors (Google /url?q=, Facebook l.php?u=, Reddit out.reddit.com/?url=)
        let low_cur = current.to_ascii_lowercase();
        let bounce_param = if (low_cur.contains("://www.google.") || low_cur.contains("://google."))
            && low_cur.contains("/url?")
        {
            Some(&["q", "url"][..])
        } else if low_cur.contains("://l.facebook.com/l.php?") || low_cur.contains("://lm.facebook.com/l.php?") {
            Some(&["u"][..])
        } else if low_cur.contains("://out.reddit.com/") && low_cur.contains('?') {
            Some(&["url"][..])
        } else {
            None
        };

        if let Some(keys) = bounce_param {
            if let Some(q_idx) = current.find('?') {
                let q_part = current[q_idx + 1..].split('#').next().unwrap_or("");
                for pair in q_part.split('&') {
                    if let Some((k, v)) = pair.split_once('=') {
                        if keys.iter().any(|target| k.eq_ignore_ascii_case(target)) {
                            let decoded = percent_decode_url(v);
                            if decoded.starts_with("http://") || decoded.starts_with("https://") {
                                current = decoded;
                                stripped += 1;
                                break;
                            }
                        }
                    }
                }
            }
        }

        // 2. Strip tracking query parameters while preserving fragment and auth/app params
        let Some(q_pos) = current.find('?') else {
            return (current, stripped);
        };
        let host = extract_host(&current);
        // Never touch OAuth / login endpoints
        if host.starts_with("accounts.")
            || host.starts_with("login.")
            || host.starts_with("auth.")
            || current.to_ascii_lowercase().contains("/oauth")
        {
            return (current, stripped);
        }

        let base = &current[..q_pos];
        let rest = &current[q_pos + 1..];
        let (query_str, frag) = match rest.find('#') {
            Some(f) => (&rest[..f], &rest[f..]),
            None => (rest, ""),
        };

        let is_google = host == "google.com" || host.ends_with(".google.com") || host.contains(".google.");
        let is_bing = host == "bing.com" || host.ends_with(".bing.com");
        let is_youtube = host == "youtube.com" || host.ends_with(".youtube.com") || host == "youtu.be";

        let mut kept: Vec<&str> = Vec::new();
        for pair in query_str.split('&') {
            if pair.is_empty() {
                continue;
            }
            let key = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            let drop_global = GLOBAL_TRACKING_PARAMS.contains(&key.as_str()) || key.starts_with("utm_");
            let drop_host = (is_google && GOOGLE_TRACKING_PARAMS.contains(&key.as_str()))
                || (is_bing && BING_TRACKING_PARAMS.contains(&key.as_str()))
                || (is_youtube && YOUTUBE_TRACKING_PARAMS.contains(&key.as_str()));
            if drop_global || drop_host {
                stripped += 1;
            } else {
                kept.push(pair);
            }
        }

        if stripped == 0 {
            return (current, 0);
        }
        let cleaned = if kept.is_empty() {
            format!("{base}{frag}")
        } else {
            format!("{base}?{}{frag}", kept.join("&"))
        };
        (cleaned, stripped)
    }

    pub fn maybe_upgrade_https(&self, url: &str, cfg: &SiteShieldConfig) -> String {
        if cfg.enabled && cfg.upgrade_https && url.starts_with("http://") {
            let host = extract_host(url);
            if host != "localhost" && !host.starts_with("127.") && !host.starts_with("192.168.") {
                return url.replacen("http://", "https://", 1);
            }
        }
        url.to_string()
    }

    pub fn record_block(&mut self, tab_id: u64) {
        *self.blocked_counts.entry(tab_id).or_insert(0) += 1;
    }

    pub fn reset_tab(&mut self, tab_id: u64) {
        self.blocked_counts.insert(tab_id, 0);
    }

    pub fn count_for(&self, tab_id: u64) -> u64 {
        *self.blocked_counts.get(&tab_id).unwrap_or(&0)
    }

    /// Generates the uBlock Origin + Brave Shields + ClearURLs + Privacy Sandbox runtime script
    /// injected into every tab.
    pub fn build_shields_script(&self, cfg: &SiteShieldConfig, block_yt_shorts: bool) -> String {
        let mut shorts_js = String::new();
        if block_yt_shorts {
            shorts_js = r#"(function() {
  if (!/(^|\.)(youtube\.com|youtu\.be)$/i.test(location.hostname || '')) return;
  const shCss = `
    ytd-reel-shelf-renderer,
    ytd-rich-shelf-renderer[is-shorts],
    ytm-reel-shelf-renderer,
    grid-shelf-view-model:has(ytm-shorts-lockup-view-model),
    ytm-shorts-lockup-view-model,
    ytd-shorts,
    a[title="Shorts"],
    ytd-guide-entry-renderer:has(a[title="Shorts"]),
    ytd-mini-guide-entry-renderer:has(a[title="Shorts"]),
    yt-tab-shape[tab-title="Shorts"],
    ytd-video-renderer:has(a[href*="/shorts/"]),
    ytd-rich-item-renderer:has(a[href*="/shorts/"]) {
      display: none !important;
      visibility: hidden !important;
      height: 0 !important;
      max-height: 0 !important;
      overflow: hidden !important;
    }
  `;
  const injectShortsCss = () => {
    if (document.getElementById('__statra_no_shorts_css')) return;
    const root = document.head || document.documentElement;
    if (!root) return;
    const st = document.createElement('style');
    st.id = '__statra_no_shorts_css';
    st.textContent = shCss;
    root.appendChild(st);
  };
  const guardShortsUrl = () => {
    if (/^\/shorts(\/|$)/i.test(location.pathname || '')) {
      try {
        window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST('Shorts Blocked', 'YouTube Shorts / Reels are blocked by Statra Origin');
      } catch (_) {}
      location.replace('https://www.youtube.com/');
    }
  };
  injectShortsCss();
  guardShortsUrl();
  document.addEventListener('click', (e) => {
    const a = e.target && e.target.closest ? e.target.closest('a[href*="/shorts/"]') : null;
    if (a) {
      e.preventDefault();
      e.stopImmediatePropagation();
      try { window.__ZEN_SHOW_TOAST && window.__ZEN_SHOW_TOAST('Shorts Blocked', 'Opening YouTube Shorts is blocked'); } catch (_) {}
    }
  }, true);
  window.addEventListener('yt-navigate-start', guardShortsUrl, true);
  window.addEventListener('popstate', guardShortsUrl, true);
  setInterval(guardShortsUrl, 800);
})();"#.to_string();
        }
        if !cfg.enabled {
            return shorts_js;
        }
        let hosts_json = serde_json::to_string(BLOCKED_HOSTS_JS).unwrap_or_else(|_| "[]".into());
        let allow_json = serde_json::to_string(SAFE_ALLOWLIST_JS).unwrap_or_else(|_| "[]".into());
        let params_json = serde_json::to_string(GLOBAL_TRACKING_PARAMS).unwrap_or_else(|_| "[]".into());
        let ublock_css = format!(
            "{}\n{}",
            COSMETIC_AD_CSS,
            "ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer, \
             ytd-promoted-video-renderer, ytd-display-ad-renderer, ytd-action-companion-ad-renderer, \
             ytd-companion-slot-renderer, ytd-banner-promo-renderer, ytd-statement-banner-renderer, \
             ytd-search-pyv-renderer, ytd-mealbar-promo-renderer, ytd-merch-shelf-renderer, \
             ad-slot-renderer, ad-avatar-lockup-view-model, #masthead-ad, #player-ads, \
             .ytp-ad-module, .ytp-ad-overlay-container, .ytp-ad-text-overlay, .ytd-ad-slot-renderer, \
             ytd-rich-item-renderer:has(ytd-ad-slot-renderer), ytd-rich-section-renderer:has(ytd-statement-banner-renderer), \
             #tads, #tadsb, #bottomads, [data-text-ad], .commercial-unit-desktop-top, .commercial-unit-desktop-rhs, \
             shreddit-ad-post, [data-testid='placementTracking'], [aria-label='Sponsored'], \
             iframe[src*='doubleclick'], iframe[src*='googlesyndication'], iframe[id^='google_ads'] \
             { display: none !important; visibility: hidden !important; height: 0 !important; min-height: 0 !important; }"
        );
        let ad_css = serde_json::to_string(&ublock_css).unwrap_or_else(|_| String::from("\"\""));
        let cookie_css = serde_json::to_string(COOKIE_BANNER_CSS).unwrap_or_else(|_| String::from("\"\""));

        let mut js = format!(
            r#"(function() {{
  const BLOCKED_HOSTS = {hosts_json};
  const SAFE_ALLOW = {allow_json};
  const TRACK_PARAMS = new Set({params_json});
  const blockAds = {block_ads};
  const blockCookies = {block_cookies};
  const farble = {farble};
  const blockScripts = {block_scripts};

  // 1. Global Privacy Control (GPC) & Do Not Track (legally binding opt-out signals)
  try {{
    Object.defineProperty(navigator, 'globalPrivacyControl', {{ get: () => true, configurable: true }});
    Object.defineProperty(navigator, 'doNotTrack', {{ get: () => '1', configurable: true }});
  }} catch (_) {{}}

  // 2. Neutralize Google Privacy Sandbox / Topics / FLEDGE / Ad Auction APIs
  try {{
    if ('browsingTopics' in document) {{
      Object.defineProperty(document, 'browsingTopics', {{ value: () => Promise.resolve([]), configurable: true }});
    }}
    if ('joinAdInterestGroup' in navigator) {{
      Object.defineProperty(navigator, 'joinAdInterestGroup', {{ value: () => Promise.resolve(), configurable: true }});
    }}
    if ('leaveAdInterestGroup' in navigator) {{
      Object.defineProperty(navigator, 'leaveAdInterestGroup', {{ value: () => Promise.resolve(), configurable: true }});
    }}
    if ('runAdAuction' in navigator) {{
      Object.defineProperty(navigator, 'runAdAuction', {{ value: () => Promise.resolve(null), configurable: true }});
    }}
    if ('adAuctionComponents' in navigator) {{
      Object.defineProperty(navigator, 'adAuctionComponents', {{ value: () => Promise.resolve([]), configurable: true }});
    }}
  }} catch (_) {{}}

  function isBlockedUrl(u) {{
    if (!u || typeof u !== 'string') return false;
    const low = u.toLowerCase();
    for (let i = 0; i < SAFE_ALLOW.length; i++) {{
      if (low.includes(SAFE_ALLOW[i])) return false;
    }}
    for (let i = 0; i < BLOCKED_HOSTS.length; i++) {{
      if (low.includes(BLOCKED_HOSTS[i])) return true;
    }}
    return false;
  }}
  function notifyBlocked() {{
    try {{ window.ipc && window.ipc.postMessage(JSON.stringify({{ cmd: 'shield_blocked' }})); }} catch (_) {{}}
  }}
  function addCss(text) {{
    const root = document.head || document.documentElement;
    if (!root) return;
    const s = document.createElement('style');
    s.textContent = text;
    root.appendChild(s);
  }}

  // Clean tracking query parameters & unwrap Google/Facebook/Reddit bounce links in JS
  function cleanTrackingUrl(raw) {{
    try {{
      let u = new URL(raw, location.href);
      if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
      let changed = false;
      const host = u.hostname.toLowerCase();
      if ((host === 'www.google.com' || host.endsWith('.google.com')) && u.pathname === '/url') {{
        const target = u.searchParams.get('q') || u.searchParams.get('url');
        if (target && /^https?:\/\//i.test(target)) {{
          u = new URL(target);
          changed = true;
        }}
      }} else if ((host === 'l.facebook.com' || host === 'lm.facebook.com') && u.pathname === '/l.php') {{
        const target = u.searchParams.get('u');
        if (target && /^https?:\/\//i.test(target)) {{
          u = new URL(target);
          changed = true;
        }}
      }} else if (host === 'out.reddit.com') {{
        const target = u.searchParams.get('url');
        if (target && /^https?:\/\//i.test(target)) {{
          u = new URL(target);
          changed = true;
        }}
      }}
      const h2 = u.hostname.toLowerCase();
      if (!h2.startsWith('accounts.') && !h2.startsWith('login.') && !u.pathname.toLowerCase().includes('/oauth')) {{
        const isYt = h2 === 'youtube.com' || h2.endsWith('.youtube.com') || h2 === 'youtu.be';
        const toDel = [];
        u.searchParams.forEach((_, k) => {{
          const lk = k.toLowerCase();
          if (TRACK_PARAMS.has(lk) || lk.startsWith('utm_') || (isYt && (lk === 'si' || lk === 'pp'))) {{
            toDel.push(k);
          }}
        }});
        for (const k of toDel) {{ u.searchParams.delete(k); changed = true; }}
      }}
      return changed ? u.toString() : null;
    }} catch (_) {{ return null; }}
  }}

  // Strip ad objects recursively from YouTube API JSON responses (depth-capped for zero lag)
  function pruneYtAds(obj, depth) {{
    if (!obj || typeof obj !== 'object' || (depth || 0) > 10) return false;
    const nextD = (depth || 0) + 1;
    let removed = false;
    const adArrayKeys = ['adPlacements', 'playerAds', 'adSlots'];
    for (const k of adArrayKeys) {{
      if (k in obj && Array.isArray(obj[k]) && obj[k].length > 0) {{
        obj[k] = [];
        removed = true;
      }}
    }}
    if (Array.isArray(obj)) {{
      for (let i = obj.length - 1; i >= 0; i--) {{
        const item = obj[i];
        if (item && typeof item === 'object' && (
          'adSlotRenderer' in item ||
          'promotedSparklesWebRenderer' in item ||
          'inFeedAdLayoutRenderer' in item ||
          'promotedVideoRenderer' in item ||
          'searchPyvRenderer' in item
        )) {{
          obj.splice(i, 1);
          removed = true;
        }} else if (pruneYtAds(item, nextD)) {{
          removed = true;
        }}
      }}
    }} else {{
      for (const k of Object.keys(obj)) {{
        if (pruneYtAds(obj[k], nextD)) removed = true;
      }}
    }}
    return removed;
  }}

  if (blockAds) {{
    // Inject cosmetic rules immediately so ads never flash
    addCss({ad_css});

    // Clean current URL bar tracking params cleanly without reload
    try {{
      const cleanedHere = cleanTrackingUrl(location.href);
      if (cleanedHere && cleanedHere !== location.href && history && history.replaceState) {{
        history.replaceState(history.state, '', cleanedHere);
        notifyBlocked();
      }}
    }} catch (_) {{}}

    // Strip <a ping="...">, attributionsrc, and Google/FB click-tracking links on click
    document.addEventListener('click', (e) => {{
      try {{
        const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
        if (!a) return;
        if (a.hasAttribute('ping')) {{ a.removeAttribute('ping'); notifyBlocked(); }}
        if (a.hasAttribute('attributionsrc')) {{ a.removeAttribute('attributionsrc'); notifyBlocked(); }}
        const cleaned = cleanTrackingUrl(a.href);
        if (cleaned && cleaned !== a.href) {{
          a.href = cleaned;
          notifyBlocked();
        }}
      }} catch (_) {{}}
    }}, true);

    // Block 1x1 tracking pixel Image.src beacons before firing network requests
    try {{
      const imgDesc = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src');
      if (imgDesc && imgDesc.set) {{
        Object.defineProperty(HTMLImageElement.prototype, 'src', {{
          configurable: true,
          get: imgDesc.get,
          set: function(v) {{
            if (isBlockedUrl(String(v || ''))) {{
              notifyBlocked();
              return;
            }}
            return imgDesc.set.call(this, v);
          }}
        }});
      }}
    }} catch (_) {{}}

    // Block dynamic <script src="..."> to known tracker hosts even when strict script blocking is off
    try {{
      const scDesc = Object.getOwnPropertyDescriptor(HTMLScriptElement.prototype, 'src');
      if (scDesc && scDesc.set) {{
        Object.defineProperty(HTMLScriptElement.prototype, 'src', {{
          configurable: true,
          get: scDesc.get,
          set: function(v) {{
            if (isBlockedUrl(String(v || ''))) {{
              this.type = 'javascript/blocked';
              notifyBlocked();
              return;
            }}
            return scDesc.set.call(this, v);
          }}
        }});
      }}
    }} catch (_) {{}}

    // Zero-flash YouTube initial player response & JSON.parse ad pruner (uBlock Origin style)
    if (/(^|\.)youtube\.com$/i.test(location.hostname || '')) {{
      const trapYtProp = (prop) => {{
        let cur = window[prop];
        if (cur && typeof cur === 'object') {{
          if (pruneYtAds(cur, 0)) notifyBlocked();
        }}
        try {{
          Object.defineProperty(window, prop, {{
            configurable: true,
            get() {{ return cur; }},
            set(v) {{
              if (v && typeof v === 'object' && pruneYtAds(v, 0)) notifyBlocked();
              cur = v;
            }}
          }});
        }} catch (_) {{}}
      }};
      trapYtProp('ytInitialPlayerResponse');
      trapYtProp('ytInitialData');

      var origJsonParse = JSON.parse;
      JSON.parse = function(text, reviver) {{
        const res = origJsonParse.call(this, text, reviver);
        if (typeof text === 'string' && text.length > 64 &&
            (text.includes('adPlacements') || text.includes('playerAds') || text.includes('adSlots'))) {{
          if (res && typeof res === 'object' && pruneYtAds(res, 0)) notifyBlocked();
        }}
        return res;
      }};
    }}

    const origFetch = window.fetch;
    if (origFetch) {{
      window.fetch = function(input, init) {{
        const url = typeof input === 'string' ? input : (input && input.url) || '';
        if (isBlockedUrl(url)) {{
          notifyBlocked();
          return Promise.resolve(new Response('', {{ status: 204 }}));
        }}
        const p = origFetch.apply(this, arguments);
        if (url.includes('/youtubei/v1/player') || url.includes('/youtubei/v1/next')) {{
          return p.then(res => {{
            try {{
              const ct = res.headers.get('content-type') || '';
              if (!ct.includes('json')) return res;
              return res.clone().text().then(txt => {{
                if (!txt || (!txt.includes('adPlacements') && !txt.includes('playerAds') && !txt.includes('adSlotRenderer'))) {{
                  return res;
                }}
                const parseFn = (typeof origJsonParse === 'function') ? origJsonParse : JSON.parse;
                const data = parseFn(txt);
                if (pruneYtAds(data, 0)) {{
                  notifyBlocked();
                  const cleanHeaders = new Headers(res.headers);
                  cleanHeaders.delete('content-encoding');
                  cleanHeaders.delete('content-length');
                  return new Response(JSON.stringify(data), {{
                    status: res.status,
                    statusText: res.statusText,
                    headers: cleanHeaders
                  }});
                }}
                return res;
              }}).catch(() => res);
            }} catch (_) {{ return res; }}
          }});
        }}
        return p;
      }};
    }}

    if (navigator.sendBeacon) {{
      const origBeacon = navigator.sendBeacon.bind(navigator);
      navigator.sendBeacon = function(url, data) {{
        if (isBlockedUrl(String(url))) {{ notifyBlocked(); return true; }}
        return origBeacon(url, data);
      }};
    }}

    const origOpen = XMLHttpRequest.prototype.open;
    XMLHttpRequest.prototype.open = function(method, url) {{
      if (isBlockedUrl(String(url))) {{
        this.__zenBlocked = true;
        notifyBlocked();
      }}
      return origOpen.apply(this, arguments);
    }};
    const origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.send = function() {{
      if (this.__zenBlocked) return;
      return origSend.apply(this, arguments);
    }};

    // Continuous DOM Sponsored-card scrubber + YouTube video ad instant skipper
    function scrubSponsored() {{
      try {{
        const adSel = 'ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer, ytd-promoted-video-renderer, ytd-display-ad-renderer, ytd-search-pyv-renderer, ad-avatar-lockup-view-model, #tads, #bottomads, [data-text-ad], shreddit-ad-post';
        document.querySelectorAll(adSel).forEach(el => {{
          if (el.dataset.zenAdRemoved) return;
          el.dataset.zenAdRemoved = '1';
          const parentSlot = el.closest('ytd-rich-item-renderer, ytd-item-section-renderer') || el;
          if (parentSlot && parentSlot.tagName === 'YTD-RICH-ITEM-RENDERER') parentSlot.remove();
          else el.remove();
          notifyBlocked();
        }});

        const host = location.hostname || '';
        if (host.includes('youtube.com')) {{
          const cards = document.querySelectorAll('ytd-video-renderer:not([data-zen-checked]), ytd-rich-item-renderer:not([data-zen-checked]), ytd-compact-video-renderer:not([data-zen-checked]), yt-lockup-view-model:not([data-zen-checked])');
          for (let i = 0; i < cards.length; i++) {{
            const card = cards[i];
            card.dataset.zenChecked = '1';
            if (card.querySelector('ad-badge-view-model, .badge-style-type-ad, [aria-label*="Sponsored"], a[href*="googleadservices"], a[href*="/aclk"]')) {{
              const txt = (card.textContent || '').slice(0, 320);
              if (/\bSponsored\b/i.test(txt)) {{
                card.remove();
                notifyBlocked();
              }}
            }}
          }}

          const player = document.querySelector('#movie_player');
          if (player && (player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting'))) {{
            const vid = player.querySelector('video');
            if (vid && isFinite(vid.duration) && vid.duration > 0) {{
              vid.muted = true;
              vid.currentTime = vid.duration;
            }}
            const skip = document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern');
            if (skip) {{ skip.click(); notifyBlocked(); }}
          }}
        }}
      }} catch (_) {{}}
    }}

    window.addEventListener('DOMContentLoaded', () => {{
      addCss({ad_css});
      let scrubTimer = null;
      const runScrub = () => {{
        scrubTimer = null;
        if (!document.hidden) scrubSponsored();
      }};
      const scheduleScrub = () => {{
        if (document.hidden || scrubTimer) return;
        scrubTimer = setTimeout(runScrub, 180);
      }};
      if (!document.hidden) scrubSponsored();
      const adMo = new MutationObserver(scheduleScrub);
      adMo.observe(document.documentElement, {{ childList: true, subtree: true }});
      document.addEventListener('visibilitychange', () => {{ if (!document.hidden) scheduleScrub(); }});
      const isYt = /(^|\.)(youtube\.com|youtu\.be)$/i.test(location.hostname);
      setInterval(() => {{ if (!document.hidden) scrubSponsored(); }}, isYt ? 1200 : 2800);
    }});
  }}

  if (blockCookies) {{
    window.addEventListener('DOMContentLoaded', () => addCss({cookie_css}));
  }}

  if (blockScripts) {{
    const mo = new MutationObserver(muts => {{
      for (const m of muts) {{
        for (const n of m.addedNodes) {{
          if (n.tagName === 'SCRIPT' && n.src) {{ n.type = 'javascript/blocked'; n.remove(); notifyBlocked(); }}
        }}
      }}
    }});
    mo.observe(document.documentElement, {{ childList: true, subtree: true }});
  }}

  // Brave-style Fingerprint Farbling (Canvas + WebGL + AudioContext + Battery + Hardware)
  if (farble) {{
    const seed = (Math.random() * 2 - 1) * 0.0001;
    const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
    HTMLCanvasElement.prototype.toDataURL = function() {{
      try {{
        const ctx = this.getContext('2d');
        if (ctx && this.width > 0 && this.height > 0) {{
          ctx.fillStyle = `rgba(128,128,128,${{Math.abs(seed)}})`;
          ctx.fillRect(0, 0, 1, 1);
        }}
      }} catch (_) {{}}
      return origToDataURL.apply(this, arguments);
    }};
    const origToBlob = HTMLCanvasElement.prototype.toBlob;
    if (origToBlob) {{
      HTMLCanvasElement.prototype.toBlob = function() {{
        try {{
          const ctx = this.getContext('2d');
          if (ctx && this.width > 0 && this.height > 0) {{
            ctx.fillStyle = `rgba(128,128,128,${{Math.abs(seed)}})`;
            ctx.fillRect(0, 0, 1, 1);
          }}
        }} catch (_) {{}}
        return origToBlob.apply(this, arguments);
      }};
    }}
    // WebGL vendor/renderer normalization (defeats GPU fingerprinting without breaking WebGL)
    const patchWebGL = (proto) => {{
      if (!proto || !proto.getParameter) return;
      const origGet = proto.getParameter;
      proto.getParameter = function(p) {{
        if (p === 37445) return 'Google Inc.';
        if (p === 37446) return 'ANGLE (Generic GPU)';
        return origGet.call(this, p);
      }};
    }};
    try {{ patchWebGL(window.WebGLRenderingContext && WebGLRenderingContext.prototype); }} catch (_) {{}}
    try {{ patchWebGL(window.WebGL2RenderingContext && WebGL2RenderingContext.prototype); }} catch (_) {{}}
    // AudioBuffer subtle inaudible noise (1e-7) to defeat AudioContext fingerprinting
    try {{
      if (window.AudioBuffer && AudioBuffer.prototype.getChannelData) {{
        const origCh = AudioBuffer.prototype.getChannelData;
        AudioBuffer.prototype.getChannelData = function() {{
          const data = origCh.apply(this, arguments);
          if (data && data.length > 0 && !data.__statraFarbled) {{
            data[0] = data[0] + seed * 0.001;
            try {{ Object.defineProperty(data, '__statraFarbled', {{ value: true }}); }} catch (_) {{}}
          }}
          return data;
        }};
      }}
    }} catch (_) {{}}
    // Stub Battery Status API & normalize hardware concurrency / device memory
    try {{
      if ('getBattery' in navigator) {{
        Object.defineProperty(navigator, 'getBattery', {{
          value: () => Promise.resolve({{ charging: true, chargingTime: 0, dischargingTime: Infinity, level: 1.0, addEventListener() {{}}, removeEventListener() {{}} }}),
          configurable: true
        }});
      }}
      Object.defineProperty(navigator, 'hardwareConcurrency', {{ get: () => 4, configurable: true }});
      Object.defineProperty(navigator, 'deviceMemory', {{ get: () => 8, configurable: true }});
    }} catch (_) {{}}
  }}
}})();
"#,
            block_ads = cfg.block_ads_trackers,
            block_cookies = cfg.block_cookie_banners,
            farble = cfg.block_fingerprinting,
            block_scripts = cfg.block_scripts,
        );

        js.push_str(
            r#"(function() {
  let audioTimer = null;
  function checkAudio() {
    audioTimer = null;
    const media = document.querySelectorAll('audio, video');
    let playing = false;
    for (let i = 0; i < media.length; i++) {
      const m = media[i];
      if (!m.paused && !m.ended && !m.muted && m.readyState > 2) { playing = true; break; }
    }
    if (window.__zenLastAudio !== playing) {
      window.__zenLastAudio = playing;
      try { window.ipc && window.ipc.postMessage(JSON.stringify({ cmd: 'tab_audio', playing })); } catch (_) {}
    }
  }
  function scheduleAudio() {
    if (!audioTimer) audioTimer = setTimeout(checkAudio, 120);
  }
  document.addEventListener('play', scheduleAudio, true);
  document.addEventListener('pause', scheduleAudio, true);
  document.addEventListener('ended', scheduleAudio, true);
  document.addEventListener('volumechange', scheduleAudio, true);
})();
"#,
        );
        if !shorts_js.is_empty() { js.push('\n'); js.push_str(&shorts_js); }
        js
    }
}

pub fn extract_host(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("local")
        .split(':')
        .next()
        .unwrap_or("local")
        .to_lowercase()
}
