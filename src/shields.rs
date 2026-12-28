use crate::storage::SiteShieldConfig;
use adblock::request::Request;
use adblock::Engine;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const BUILTIN_RULES: &[&str] = &[
    "||doubleclick.net^",
    "||googlesyndication.com^",
    "||googleadservices.com^",
    "||google-analytics.com^",
    "||googletagmanager.com^",
    "||adservice.google.com^",
    "||pagead2.googlesyndication.com^",
    "||connect.facebook.net^",
    "||pixel.facebook.com^",
    "||analytics.tiktok.com^",
    "||taboola.com^",
    "||outbrain.com^",
    "||criteo.com^",
    "||adnxs.com^",
    "||pubmatic.com^",
    "||rubiconproject.com^",
    "||openx.net^",
    "||amazon-adsystem.com^",
    "||scorecardresearch.com^",
    "||quantserve.com^",
    "||hotjar.com^",
    "||mixpanel.com^",
    "||segment.io^",
    "||sentry.io^",
    "||ads.youtube.com^",
    "||youtube.com/api/stats/ads^",
    "||youtube.com/pagead/^",
    "||popads.net^",
    "||propellerads.com^",
];

const BLOCKED_HOSTS_JS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "adservice.google.com",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "adnxs.com",
    "amazon-adsystem.com",
    "scorecardresearch.com",
    "hotjar.com",
    "popads.net",
    "propellerads.com",
    "pixel.facebook.com",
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
        if let Ok(req) = Request::new(url, source_url, "document", "") {
            let res = self.engine.check_network_request(&req);
            return res.filter.is_some() && res.exception.is_none();
        }
        false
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

    /// Generates the uBlock Origin + Brave Shields runtime script injected into every tab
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
        let mut extra_hosts: Vec<&str> = BLOCKED_HOSTS_JS.to_vec();
        extra_hosts.extend_from_slice(&[
            "youtube.com/pagead/",
            "youtube.com/api/stats/ads",
            "youtube.com/ptracking",
            "youtube.com/get_midroll_info",
            "googleads.g.doubleclick.net",
            "adservice.google.",
            "pagead2.googlesyndication.com",
            "tpc.googlesyndication.com",
            "ads.youtube.com",
            "s0.2mdn.net",
            "static.doubleclick.net",
            "ad.doubleclick.net",
            "taboola.com",
            "outbrain.com",
            "criteo.com",
            "amazon-adsystem.com",
            "adnxs.com",
            "scorecardresearch.com",
            "hotjar.com",
            "connect.facebook.net/en_US/fbevents",
            "ads-twitter.com",
            "analytics.tiktok.com",
        ]);
        let hosts_json = serde_json::to_string(&extra_hosts).unwrap_or_else(|_| "[]".into());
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
  const blockAds = {block_ads};
  const blockCookies = {block_cookies};
  const farble = {farble};
  const blockScripts = {block_scripts};

  function isBlockedUrl(u) {{
    if (!u || typeof u !== 'string') return false;
    const low = u.toLowerCase();
    return BLOCKED_HOSTS.some(h => low.includes(h));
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

  // Strip ad objects recursively from YouTube API JSON responses (depth-capped for zero lag)
  function pruneYtAds(obj, depth) {{
    if (!obj || typeof obj !== 'object' || (depth || 0) > 10) return false;
    const nextD = (depth || 0) + 1;
    let removed = false;
    const adKeys = ['adPlacements', 'playerAds', 'adSlots', 'adBreakHeartbeatParams'];
    for (const k of adKeys) {{
      if (k in obj) {{
        delete obj[k];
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

      const origJsonParse = JSON.parse;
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
                const data = JSON.parse(txt);
                if (pruneYtAds(data, 0)) {{
                  notifyBlocked();
                  return new Response(JSON.stringify(data), {{
                    status: res.status,
                    statusText: res.statusText,
                    headers: res.headers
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
        // 1. Direct ad elements
        const adSel = 'ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer, ytd-promoted-video-renderer, ytd-display-ad-renderer, ytd-search-pyv-renderer, ad-avatar-lockup-view-model, #tads, #bottomads, [data-text-ad], shreddit-ad-post';
        document.querySelectorAll(adSel).forEach(el => {{
          if (el.dataset.zenAdRemoved) return;
          el.dataset.zenAdRemoved = '1';
          const parentSlot = el.closest('ytd-rich-item-renderer, ytd-item-section-renderer') || el;
          if (parentSlot && parentSlot.tagName === 'YTD-RICH-ITEM-RENDERER') parentSlot.remove();
          else el.remove();
          notifyBlocked();
        }});

        // 2. Catch YouTube/Google Sponsored text badges even when class names are obfuscated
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

          // 3. YouTube video pre-roll / mid-roll ad instant skipper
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

  // Brave-style Fingerprint Farbling (subtle per-session noise)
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
    try {{
      Object.defineProperty(navigator, 'hardwareConcurrency', {{ get: () => 4 }});
      Object.defineProperty(navigator, 'deviceMemory', {{ get: () => 8 }});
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
