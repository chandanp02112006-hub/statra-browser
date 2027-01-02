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
    // --- Pop-under / Torrent / Casino / Push-Spam / VPN Affiliate Networks ---
    "||popads.net^",
    "||popcash.net^",
    "||propellerads.com^",
    "||propu.sh^",
    "||monetag.com^",
    "||adsterra.com^",
    "||highperformanceformat.com^",
    "||effectivegatecpm.com^",
    "||hilltopads.net^",
    "||exoclick.com^",
    "||exosrv.com^",
    "||realsrv.com^",
    "||juicyads.com^",
    "||trafficjunky.net^",
    "||trafficfactory.biz^",
    "||adcash.com^",
    "||acscdn.com^",
    "||onclickads.net^",
    "||onclickalgo.com^",
    "||onclickperformance.com^",
    "||pushame.com^",
    "||pushwelcome.com^",
    "||notix.io^",
    "||alwingulla.com^",
    "||esball.eu^",
    "||mgid.com^",
    "||revcontent.com^",
    "||adskeeper.com^",
    "||a-ads.com^",
    "||coinzilla.com^",
    "||bitmedia.io^",
    "||admaven.com^",
    "||ad-maven.com^",
    "||ero-advertising.com^",
    "||plugrush.com^",
    "||tsyndicate.com^",
    "||magsrv.com^",
    "||go.nordvpn.net^",
    "||go.surfshark.net^",
    "||go.expressvpn.com^",
    // --- Non-AI Search Engine Ads & Trackers ---
    "||googleadservices.com^",
    "||googlesyndication.com^",
    "||doubleclick.net^",
    "||adservice.google.com^",
    "||bing.com/aclick^",
    "||bing.com/fd/ls/GLinkPing.aspx^",
    "||r.bing.com^",
    "||improving.duckduckgo.com^",
    "||duckduckgo.com/t/^",
    "||geo.yahoo.com^",
    "||udc.yahoo.com^",
    "||mc.yandex.ru^",
    "||ads.brave.com^",
    // --- AI Search Engine Trackers & Telemetry ---
    "||r.perplexity.ai^",
    "||api.segment.io^",
    "||cdn.segment.com^",
    "||cdn.rudderlabs.com^",
    "||us.i.posthog.com^",
    "||eu.i.posthog.com^",
    "||app.posthog.com^",
    "||statsigapi.net^",
    "||featuregates.org^",
    "||browser-intake-datadoghq.com^",
    "||rum.browser-intake-datadoghq.com^",
    "||ab.chatgpt.com^",
    "||ingest.sentry.io^",
    "||browser.events.data.msn.com^",
    "||events.data.microsoft.com^",
    "||self.events.data.microsoft.com^",
    "||clarity.ms^",
    "||mixpanel.com^",
    "||amplitude.com^",
    "||heapanalytics.com^",
    "||fullstory.com^",
    "||logrocket.io^",
    "||telemetry.kagi.com^",
    "||analytics.you.com^",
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
    // Pop-under / Torrent / Casino / Push-Spam / VPN Affiliate Networks
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "propu.sh",
    "monetag.com",
    "adsterra.com",
    "highperformanceformat.com",
    "effectivegatecpm.com",
    "hilltopads.net",
    "exoclick.com",
    "exosrv.com",
    "realsrv.com",
    "juicyads.com",
    "trafficjunky.net",
    "trafficfactory.biz",
    "adcash.com",
    "acscdn.com",
    "onclickads.net",
    "onclickalgo.com",
    "onclickperformance.com",
    "pushame.com",
    "pushwelcome.com",
    "notix.io",
    "alwingulla.com",
    "esball.eu",
    "esball.",
    "1xbet.",
    "mostbet.",
    "melbet.",
    "betwinner.",
    "mgid.com",
    "revcontent.com",
    "adskeeper.com",
    "a-ads.com",
    "coinzilla.com",
    "bitmedia.io",
    "admaven.com",
    "ad-maven.com",
    "ero-advertising.com",
    "plugrush.com",
    "tsyndicate.com",
    "magsrv.com",
    "go.nordvpn.net",
    "go.surfshark.net",
    "go.expressvpn.com",
    "nordvpn.com/special",
    "privateinternetaccess.com/offer",
    "cyberghostvpn.com/offer",
    // Non-AI Search Engine Ads & Trackers
    "googleadservices.com",
    "googlesyndication.com",
    "doubleclick.net",
    "adservice.google.",
    "google.com/pagead/",
    "google.com/aclk",
    "google.com/csi",
    "bing.com/aclick",
    "bing.com/fd/ls/glinkping",
    "bing.com/th?id=oad",
    "r.bing.com",
    "improving.duckduckgo.com",
    "duckduckgo.com/t/",
    "yahoo.com/p.gif",
    "geo.yahoo.com",
    "udc.yahoo.com",
    "search.yahoo.com/yhs/",
    "yandex.ru/clck/",
    "mc.yandex.ru",
    "ads.brave.com",
    // AI Search Engine Trackers & Telemetry (Perplexity, ChatGPT, Copilot, You, Kagi, Phind)
    "r.perplexity.ai",
    "api.segment.io",
    "cdn.segment.com",
    "cdn.rudderlabs.com",
    "us.i.posthog.com",
    "eu.i.posthog.com",
    "app.posthog.com",
    "statsigapi.net",
    "featuregates.org",
    "browser-intake-datadoghq.com",
    "rum.browser-intake-datadoghq.com",
    "ab.chatgpt.com",
    "ingest.sentry.io",
    "browser.events.data.msn.com",
    "events.data.microsoft.com",
    "self.events.data.microsoft.com",
    "clarity.ms",
    "mixpanel.com",
    "amplitude.com",
    "heapanalytics.com",
    "fullstory.com",
    "logrocket.io",
    "telemetry.kagi.com",
    "analytics.you.com",
    "plausible.io/api/event",
    // Generic ad-serving / banner-image path signatures
    "/pagead/",
    "/adserver/",
    "/ads.js",
    "/popunder",
    "/728x90",
    "/160x600",
    "/468x60",
    "/300x250",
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
    "returnyoutubedislikeapi.com",
    "youtube.com/api/stats/atr",
    "youtube.com/api/stats/qoe",
    "youtube.com/ptracking",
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
    "srsltid", "copilot", "showconv", "ref_campaign", "ai_ref",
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
iframe[src*="doubleclick"], iframe[src*="googlesyndication"], ins.adsbygoogle,
iframe[src*="exoclick"], iframe[src*="exosrv"], iframe[src*="realsrv"],
iframe[src*="popads"], iframe[src*="adsterra"], iframe[src*="propeller"],
iframe[src*="trafficjunky"], iframe[src*="juicyads"], iframe[src*="mgid"],
iframe[src*="magsrv"], iframe[src*="a-ads"], iframe[src*="esball"],
#tads, #tadsb, #bottomads, #tvcap, [data-text-ad], .commercial-unit-desktop-top,
.commercial-unit-desktop-rhs, .cu-container, .pla-unit, #topstuff .ads-ad,
#b_results li.b_ad, .b_ad, .b_adTop, .b_adBottom, .b_adLastChild, .sb_add, .b_adSlug,
#b_notificationContainer, .b_bingAppPromo, .b_edgePromo, .b_prom,
.results--ads, #ads, [data-testid="ad"], .badge--ad,
.js-onboarding, .js-badge-link, .ddg-extension-hide, [class*="atb-banner"],
.dd.algo.Ad, .compTitle .ad-domain, [data-type="ad"],
[id*="push-toast"], [class*="push-toast"], [class*="notix-"], [id*="notix-"],
a[href*="esball"], a[href*="1xbet"], a[href*="go.nordvpn.net"], a[href*="go.surfshark.net"],
a[href*="go.expressvpn.com"], a[href*="privateinternetaccess.com/offer"],
#ad, .ad, #ads, .ads, .ad-top, .ad-left, .ad-right, .ad-side, .ad-slot, .ad-box, .ad-wrap,
#sky-right, #sky-left, .skyscraper, .ad728, .ad468, .ad160, .ad300,
iframe[width="728"][height="90"], iframe[width="468"][height="60"],
iframe[width="160"][height="600"], iframe[width="120"][height="600"],
iframe[width="300"][height="250"], iframe[width="300"][height="600"],
iframe[width="970"][height="90"], iframe[width="970"][height="250"],
iframe[src*="/ads/"], iframe[src*="/ad/"], iframe[src*="banner"], iframe[src*="vpn"] {
  display: none !important;
  visibility: hidden !important;
  pointer-events: none !important;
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
             iframe[src*='doubleclick'], iframe[src*='googlesyndication'], iframe[id^='google_ads'], \
             ytd-enforcement-message-view-model, tp-yt-paper-dialog:has(ytd-enforcement-message-view-model), \
             yt-mealbar-promo-renderer, #offer-module, .ytp-suggested-action \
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
  function addCss(text, id) {{
    const root = document.head || document.documentElement;
    if (!root) return;
    if (id && document.getElementById(id)) return;
    const s = document.createElement('style');
    if (id) s.id = id;
    s.textContent = text;
    root.appendChild(s);
  }}
  function onReady(fn) {{
    if (document.readyState === 'loading') {{
      window.addEventListener('DOMContentLoaded', fn, {{ once: true }});
    }} else {{
      fn();
    }}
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
    addCss({ad_css}, '__statra_ad_css');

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



    // Intercept <iframe> src, Element.setAttribute, window.open pop-unders, and fake Notification spam
    try {{
      const ifrDesc = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'src');
      if (ifrDesc && ifrDesc.set) {{
        Object.defineProperty(HTMLIFrameElement.prototype, 'src', {{
          set(v) {{
            if (isBlockedUrl(String(v))) {{ notifyBlocked(); return; }}
            return ifrDesc.set.call(this, v);
          }},
          get: ifrDesc.get,
          configurable: true
        }});
      }}
      const origSetAttr = Element.prototype.setAttribute;
      Element.prototype.setAttribute = function(name, value) {{
        const ln = String(name || '').toLowerCase();
        if ((ln === 'src' || ln === 'data-src') && (this.tagName === 'SCRIPT' || this.tagName === 'IFRAME' || this.tagName === 'IMG')) {{
          if (isBlockedUrl(String(value))) {{ notifyBlocked(); return; }}
        }}
        return origSetAttr.apply(this, arguments);
      }};
      const origOpenWin = window.open;
      window.open = function(url) {{
        const u = String(url || '');
        const lowU = u.toLowerCase();
        const isPopAd = isBlockedUrl(u)
          || /(esball|1xbet|mostbet|melbet|betwinner|popads|popcash|propeller|monetag|adsterra|exoclick|onclick|casino|free.?spins|welcome.?bonus|vpn.?offer)/i.test(lowU);
        const noUserAct = navigator.userActivation && !navigator.userActivation.isActive;
        if (isPopAd || (noUserAct && u && !lowU.startsWith('about:'))) {{
          notifyBlocked();
          return null;
        }}
        return origOpenWin.apply(this, arguments);
      }};
      if (typeof window.Notification !== 'undefined') {{
        try {{
          Object.defineProperty(Notification, 'permission', {{ get: () => 'denied', configurable: true }});
          Notification.requestPermission = () => Promise.resolve('denied');
        }} catch (_) {{}}
      }}
    }} catch (_) {{}}

    // Document-start node interceptor: kill blocked scripts/iframes/images before they execute
    try {{
      const preMo = new MutationObserver(muts => {{
        for (let i = 0; i < muts.length; i++) {{
          const added = muts[i].addedNodes;
          for (let j = 0; j < added.length; j++) {{
            const n = added[j];
            if (!n || n.nodeType !== 1) continue;
            const tag = n.tagName;
            if (tag === 'SCRIPT' || tag === 'IFRAME' || tag === 'IMG') {{
              const s = n.getAttribute && (n.getAttribute('src') || n.getAttribute('data-src')) || '';
              if (s && isBlockedUrl(s)) {{
                if (tag === 'SCRIPT') n.type = 'javascript/blocked';
                try {{ n.remove(); }} catch (_) {{}}
                notifyBlocked();
              }}
            }}
          }}
        }}
      }});
      preMo.observe(document.documentElement || document, {{ childList: true, subtree: true }});
    }} catch (_) {{}}

    const SEARCH_ENGINE_RE = /(^|\.)(google\.[a-z.]+|bing\.com|duckduckgo\.com|search\.yahoo\.com|yahoo\.com|search\.brave\.com|startpage\.com|ecosia\.org|yandex\.[a-z]+|perplexity\.ai|chatgpt\.com|copilot\.microsoft\.com|you\.com|phind\.com|kagi\.com)$/i;
    const BROWSER_UPSELL_RE = /(switch to chrome|try microsoft edge|download chrome|download edge|download brave|download opera|download firefox|download duckduckgo|make (google|bing|duckduckgo|yahoo|brave|ecosia|yandex) your default|set as (your )?default (browser|search)|add .+ to (chrome|edge)|install the .+ extension|get the (chrome|edge|bing|google|duckduckgo|perplexity|chatgpt) app|browse faster with|try the new .+ browser|try chrome|stay signed out|download desktop app)/i;
    const CASINO_PUSH_RE = /(welcome bonus|casino bonus|free 250|free spins|claim bonus|via web app|sign up and claim|esball|1xbet|bet now|claim your bonus|deposit bonus)/i;
    const VPN_BANNER_RE = /(get a vpn now|hide my ip|hide your ip|stop isps and hackers|torrenting without a vpn|torrent anonymously|your ip is exposed|download anonymously|hide your ip now|isps and hackers from tracking)/i;

    // Continuous DOM Sponsored-card + Search Upsell + Casino/Push-Toast + VPN Banner + Click-Trap Scrubber
    function scrubSponsored() {{
      try {{
        const adSel = 'ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer, ytd-promoted-video-renderer, ytd-display-ad-renderer, ytd-search-pyv-renderer, ad-avatar-lockup-view-model, #tads, #tadsb, #bottomads, #tvcap, [data-text-ad], .b_ad, .b_adTop, .b_adBottom, .results--ads, [data-testid="ad"], .dd.algo.Ad, shreddit-ad-post, ins.adsbygoogle';
        document.querySelectorAll(adSel).forEach(el => {{
          if (el.dataset.zenAdRemoved) return;
          el.dataset.zenAdRemoved = '1';
          const parentSlot = el.closest('ytd-rich-item-renderer, ytd-item-section-renderer') || el;
          if (parentSlot && parentSlot.tagName === 'YTD-RICH-ITEM-RENDERER') parentSlot.remove();
          else el.remove();
          notifyBlocked();
        }});

        const host = (location.hostname || '').toLowerCase();

        // 1. YouTube sponsored cards & video ad auto-skipper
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
          if (player) {{
            const vid = player.querySelector('video');
            const isAd = player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting');
            if (isAd) {{
              if (vid) {{
                if (player.dataset.statraAdActive !== '1') {{
                  player.dataset.statraAdActive = '1';
                  player.dataset.statraPrevMuted = vid.muted ? '1' : '0';
                }}
                vid.muted = true;
                try {{ vid.playbackRate = 16; }} catch (_) {{}}
                if (isFinite(vid.duration) && vid.duration > 0.2) {{
                  try {{ vid.currentTime = Math.max(0, vid.duration - 0.1); }} catch (_) {{}}
                }}
              }}
              const skip = document.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button-slot button');
              if (skip) {{ skip.click(); notifyBlocked(); }}
            }} else if (player.dataset.statraAdActive === '1') {{
              player.dataset.statraAdActive = '0';
              if (vid) {{
                vid.muted = player.dataset.statraPrevMuted === '1';
                if (vid.playbackRate > 4) {{ try {{ vid.playbackRate = 1; }} catch (_) {{}} }}
              }}
            }}
          }}
        }}

        // 2. Search-Engine Ads + Browser/Search Download Upsell Removal (AI & Non-AI Search Engines)
        if (SEARCH_ENGINE_RE.test(host)) {{
          const promoCandidates = document.querySelectorAll('div[role="dialog"], [role="banner"], [class*="promo"], [id*="promo"], [class*="upsell"], [class*="callout"], [class*="banner"], [class*="notification"], mobile-promo, g-snackbar, .b_pole, #b_notificationContainer, .js-onboarding');
          for (let i = 0; i < promoCandidates.length; i++) {{
            const el = promoCandidates[i];
            if (el.dataset.zenAdRemoved) continue;
            const txt = (el.textContent || '').trim();
            if (txt.length > 0 && txt.length < 420 && BROWSER_UPSELL_RE.test(txt)) {{
              el.dataset.zenAdRemoved = '1';
              el.remove();
              notifyBlocked();
            }}
          }}
          // Catch Google/Bing/DDG sponsored result blocks labeled "Sponsored" or "Ad"
          const badges = document.querySelectorAll('span, div');
          for (let i = 0; i < badges.length && i < 1200; i++) {{
            const b = badges[i];
            if (b.children.length > 0) continue;
            const t = (b.textContent || '').trim();
            if (t === 'Sponsored' || t === 'Ad' || t === 'Promoted') {{
              const box = b.closest('li.b_algo, li.b_ad, div[data-hveid], article[data-testid="result"], div.g, div.uEierd');
              if (box && !box.dataset.zenAdRemoved && (box.textContent || '').length < 1800) {{
                box.dataset.zenAdRemoved = '1';
                box.remove();
                notifyBlocked();
              }}
            }}
          }}
        }}

        // 3. Casino / Fake Web-App Push-Toast Killer + Invisible Full-Screen Click-Jacking Trap Killer
        const fixedEls = document.querySelectorAll('div, aside, section, a, iframe');
        const vw = window.innerWidth || 1280;
        const vh = window.innerHeight || 800;
        for (let i = 0; i < fixedEls.length && i < 900; i++) {{
          const el = fixedEls[i];
          if (el.dataset.zenAdRemoved) continue;
          if (el.id && (el.id === '__zen_overlay_host' || el.id.startsWith('__zen_') || el.id.startsWith('statra-') || el.id.startsWith('zen-'))) continue;
          if (el.shadowRoot) continue;
          const st = window.getComputedStyle(el);
          if (!st || (st.position !== 'fixed' && st.position !== 'sticky')) continue;
          const rect = el.getBoundingClientRect();
          if (rect.width < 40 || rect.height < 24) continue;
          const txt = (el.textContent || '').trim();
          // Fake casino / push-notification toast (e.g. "Welcome Bonus ₹200 + 30K Point ... via Web App")
          if (txt.length > 0 && txt.length < 360 && CASINO_PUSH_RE.test(txt)) {{
            el.dataset.zenAdRemoved = '1';
            el.remove();
            notifyBlocked();
            continue;
          }}
          // Invisible full-screen pop-under / click-jacking overlay trap
          const zi = parseInt(st.zIndex, 10) || 0;
          const op = parseFloat(st.opacity);
          const bg = st.backgroundColor || '';
          const isTransparent = op === 0 || bg === 'rgba(0, 0, 0, 0)' || bg === 'transparent';
          if (st.pointerEvents !== 'none' && zi >= 999 && rect.width >= vw * 0.65 && rect.height >= vh * 0.65 && isTransparent && txt.length === 0 && !el.querySelector('video, canvas, input, form')) {{
            el.dataset.zenAdRemoved = '1';
            el.remove();
            notifyBlocked();
          }}
        }}

        // 4. First-Party Torrent / VPN / Casino Promo Banners (top/mid/left/right-rail banners)
        const bannerEls = document.querySelectorAll('a, div, section, aside, iframe');
        for (let i = 0; i < bannerEls.length && i < 1200; i++) {{
          const el = bannerEls[i];
          if (el.dataset.zenAdRemoved || el.shadowRoot) continue;
          if (el.id && (el.id === '__zen_overlay_host' || el.id.startsWith('__zen_') || el.id.startsWith('statra-') || el.id.startsWith('zen-'))) continue;
          const tag = el.tagName;
          if (tag === 'A') {{
            const href = (el.getAttribute('href') || '').toLowerCase();
            if (href && (isBlockedUrl(href) || /(esball|1xbet|mostbet|melbet|nordvpn|surfshark|expressvpn|privateinternetaccess|cyberghost|vpn.*aff|aff.*vpn)/i.test(href))) {{
              if (!host.includes('vpn') && !host.includes('nord') && !host.includes('surfshark') && !host.includes('expressvpn')) {{
                const wrap = el.closest('div[class*="ad"], div[id*="ad"], aside, .banner, #banner') || el;
                if (wrap && (wrap.textContent || '').length < 300) {{
                  wrap.dataset.zenAdRemoved = '1';
                  wrap.remove();
                  notifyBlocked();
                  continue;
                }}
              }}
            }}
          }}
          if (el.children.length <= 6) {{
            const txt = (el.textContent || '').trim();
            if (txt.length >= 10 && txt.length <= 220 && (VPN_BANNER_RE.test(txt) || CASINO_PUSH_RE.test(txt))) {{
              if (!host.includes('vpn')) {{
                el.dataset.zenAdRemoved = '1';
                el.remove();
                notifyBlocked();
              }}
            }}
          }}
        }}

        // 5. Image-Only & Iframe-Only IAB Standard Ad/VPN Banner Blocker (catches pixel-baked banners with empty textContent!)
        const isIabAdSize = (w, h) => {{
          if (!w || !h) return false;
          const exact = [
            [728, 90], [468, 60], [970, 90], [970, 250], [320, 50], [320, 100],
            [160, 600], [120, 600], [300, 600], [300, 250], [336, 280], [250, 250],
            [600, 90], [728, 120], [160, 500], [180, 600], [200, 600]
          ];
          for (let k = 0; k < exact.length; k++) {{
            if (Math.abs(w - exact[k][0]) <= 18 && Math.abs(h - exact[k][1]) <= 18) return true;
          }}
          // Wide leaderboard banner (e.g. 460..980 x 55..135) or tall skyscraper (100..220 x 420..820)
          if (w >= 450 && w <= 990 && h >= 55 && h <= 135 && (w / h) >= 3.8) return true;
          if (w >= 100 && w <= 220 && h >= 420 && h <= 850 && (h / w) >= 2.4) return true;
          return false;
        }};
        const AD_ATTR_RE = /(\/ads?\/|\/banners?\/|banner|promo|sponsor|vpn|aff|click|redirect|728x90|468x60|160x600|120x600|300x250|300x600|skyscraper|leaderboard|popunder|esball|casino|hide.?ip|torrent.?vpn)/i;
        const SAFE_MEDIA_RE = /(youtube\.com|youtu\.be|vimeo\.com|twitch\.tv|dailymotion\.com|ytimg\.com|ggpht\.com|cloudflare\.com|hcaptcha\.com|recaptcha|github\.com|githubusercontent\.com)/i;

        // 5a. Ad iframes matching IAB sizes or ad attributes
        const iframes = document.querySelectorAll('iframe:not([data-zen-ad-removed])');
        for (let i = 0; i < iframes.length && i < 120; i++) {{
          const fr = iframes[i];
          if (fr.closest('#__zen_overlay_host')) continue;
          const src = (fr.getAttribute('src') || '').toLowerCase();
          if (src && SAFE_MEDIA_RE.test(src)) continue;
          const r = fr.getBoundingClientRect();
          const w = Math.round(r.width) || parseInt(fr.getAttribute('width'), 10) || 0;
          const h = Math.round(r.height) || parseInt(fr.getAttribute('height'), 10) || 0;
          const meta = src + ' ' + (fr.id || '') + ' ' + (fr.className || '') + ' ' + (fr.name || '');
          if (isBlockedUrl(src) || AD_ATTR_RE.test(meta) || isIabAdSize(w, h)) {{
            fr.dataset.zenAdRemoved = '1';
            fr.remove();
            notifyBlocked();
          }}
        }}

        // 5b. Linked banner images (<a href="..."><img ...></a>) — including first-party proxy/VPN image banners
        const linkedImgs = document.querySelectorAll('a img:not([data-zen-ad-removed])');
        for (let i = 0; i < linkedImgs.length && i < 300; i++) {{
          const img = linkedImgs[i];
          const a = img.closest('a');
          if (!a || a.dataset.zenAdRemoved || a.closest('#__zen_overlay_host')) continue;
          const imgSrc = (img.getAttribute('src') || '').toLowerCase();
          if (imgSrc && SAFE_MEDIA_RE.test(imgSrc)) continue;
          const href = (a.getAttribute('href') || '').trim();
          const r = img.getBoundingClientRect();
          const w = Math.round(r.width) || img.naturalWidth || parseInt(img.getAttribute('width'), 10) || 0;
          const h = Math.round(r.height) || img.naturalHeight || parseInt(img.getAttribute('height'), 10) || 0;
          if (w < 80 || h < 45) continue;
          let isExtLink = false;
          try {{
            if (href && /^https?:\/\//i.test(href)) {{
              const uh = new URL(href).hostname.toLowerCase().replace(/^www\./, '');
              const ch = host.replace(/^www\./, '');
              isExtLink = uh !== ch && !uh.endsWith('.' + ch);
            }}
          }} catch (_) {{}}
          const meta = href + ' ' + imgSrc + ' ' + (img.alt || '') + ' ' + (img.title || '') + ' ' + (a.className || '') + ' ' + (a.id || '');
          const isAdSized = isIabAdSize(w, h);
          const hasAdSig = AD_ATTR_RE.test(meta) || isBlockedUrl(href) || isBlockedUrl(imgSrc);
          const aTxtLen = (a.textContent || '').trim().length;
          if ((hasAdSig && (isAdSized || aTxtLen < 60)) || (isAdSized && (isExtLink || a.target === '_blank') && aTxtLen < 40)) {{
            a.dataset.zenAdRemoved = '1';
            img.dataset.zenAdRemoved = '1';
            const box = a.parentElement;
            a.remove();
            if (box && box.children.length === 0 && (box.textContent || '').trim().length === 0 && (box.tagName === 'DIV' || box.tagName === 'ASIDE' || box.tagName === 'SECTION')) {{
              box.remove();
            }}
            notifyBlocked();
          }}
        }}
      }} catch (_) {{}}
    }}

    onReady(() => {{
      addCss({ad_css}, '__statra_ad_css');
      let scrubTimer = null;
      const runScrub = () => {{
        scrubTimer = null;
        if (!document.hidden) scrubSponsored();
      }};
      const scheduleScrub = () => {{
        if (document.hidden || scrubTimer) return;
        scrubTimer = setTimeout(runScrub, 150);
      }};
      if (!document.hidden) scrubSponsored();
      const adMo = new MutationObserver(scheduleScrub);
      adMo.observe(document.documentElement || document, {{ childList: true, subtree: true }});
      document.addEventListener('load', (ev) => {{
        if (ev && ev.target && (ev.target.tagName === 'IMG' || ev.target.tagName === 'IFRAME')) scheduleScrub();
      }}, true);
      document.addEventListener('visibilitychange', () => {{ if (!document.hidden) scheduleScrub(); }});
      const isYt = /(^|\.)(youtube\.com|youtu\.be)$/i.test(location.hostname);
      setInterval(() => {{ if (!document.hidden) scrubSponsored(); }}, isYt ? 900 : 2000);
    }});
  }}

  if (blockCookies) {{
    onReady(() => addCss({cookie_css}, '__statra_cookie_css'));
  }}

  if (blockScripts) {{
    const mo = new MutationObserver(muts => {{
      for (const m of muts) {{
        for (const n of m.addedNodes) {{
          if (n.tagName === 'SCRIPT' && n.src) {{ n.type = 'javascript/blocked'; n.remove(); notifyBlocked(); }}
        }}
      }}
    }});
    mo.observe(document.documentElement || document, {{ childList: true, subtree: true }});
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
        js.push_str(
            r#"(function() {
  try {
    const h = (location.hostname || '').toLowerCase();
    const p = (location.pathname || '/').toLowerCase();
    const isGoogleSearch = /(^|\.)google\.[a-z.]+$/i.test(h) && (p === '/' || p.startsWith('/search') || p.startsWith('/webhp') || p.startsWith('/imghp'));
    const isPureSearch =
      h === 'bing.com' || h.endsWith('.bing.com') ||
      h === 'duckduckgo.com' || h.endsWith('.duckduckgo.com') ||
      h === 'search.brave.com' ||
      h === 'search.yahoo.com' || h.endsWith('.search.yahoo.com') ||
      h === 'ecosia.org' || h.endsWith('.ecosia.org') ||
      h === 'startpage.com' || h.endsWith('.startpage.com') ||
      h === 'qwant.com' || h.endsWith('.qwant.com') ||
      h === 'yandex.com' || h === 'yandex.ru' || h.endsWith('.yandex.com') || h.endsWith('.yandex.ru') ||
      h === 'baidu.com' || h.endsWith('.baidu.com') ||
      h === 'ask.com' || h.endsWith('.ask.com') ||
      h === 'search.aol.com';
    if (!isGoogleSearch && !isPureSearch) return;

    // 1. Block & wipe search-engine cookies (preserving Gmail/Drive/YouTube auth on Google!)
    const expireCookie = (name) => {
      const parts = h.split('.');
      const domains = ['', '; domain=' + h];
      if (parts.length >= 2) domains.push('; domain=.' + parts.slice(-2).join('.'));
      for (const d of domains) {
        try { document.cookie = name + '=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/' + d; } catch (_) {}
      }
    };
    const rawCookies = (document.cookie || '').split(';');
    if (isPureSearch) {
      for (const c of rawCookies) {
        const k = c.split('=')[0].trim();
        if (k) expireCookie(k);
      }
      try { localStorage.clear(); } catch (_) {}
      try { sessionStorage.clear(); } catch (_) {}
    } else if (isGoogleSearch) {
      const gTrack = new Set(['NID', 'AEC', 'SOCS', 'CONSENT', 'DV', 'OTZ', 'SEARCH_SAMESITE', '_ga', '_gid', '_gat', 'UULE']);
      for (const c of rawCookies) {
        const k = c.split('=')[0].trim();
        if (k && gTrack.has(k)) expireCookie(k);
      }
    }
    try {
      Object.defineProperty(document, 'cookie', {
        get: () => '',
        set: () => true,
        configurable: true,
      });
    } catch (_) {}
    try {
      if (window.cookieStore) {
        window.cookieStore.set = () => Promise.resolve();
        window.cookieStore.get = () => Promise.resolve(null);
        window.cookieStore.getAll = () => Promise.resolve([]);
      }
    } catch (_) {}

    // 2. Block search-engine telemetry beacons & tracking pings
    try {
      navigator.sendBeacon = () => true;
    } catch (_) {}

    // 3. Remove search-engine restrictions, consent walls, browser nudges, anti-extension gates & click-tracking redirects
    const cleanSearchPage = () => {
      try {
        // Strip click-tracking ping attributes & unwrap /url?q= redirects
        document.querySelectorAll('a[href]').forEach((a) => {
          if (a.hasAttribute('ping')) a.removeAttribute('ping');
          if (a.hasAttribute('data-ved')) a.removeAttribute('data-ved');
          const href = a.getAttribute('href') || '';
          if (href.startsWith('/url?') || href.includes('google.com/url?')) {
            try {
              const u = new URL(href, location.origin);
              const dest = u.searchParams.get('q') || u.searchParams.get('url');
              if (dest && (dest.startsWith('http://') || dest.startsWith('https://'))) {
                a.setAttribute('href', dest);
              }
            } catch (_) {}
          }
        });
        // Remove consent / sign-in / browser-download / anti-extension modal walls & restore scrolling
        const wallSels = [
          '#consent-bump', 'div[aria-label="Before you continue to Google"]',
          '.b_bingAppPromo', '.b_edgePromo', '#b_notificationContainer', '#bnp_container',
          '.js-badge-link', '.ddg-extension-hide', '#consent-page',
          '[id*="consent" i][role="dialog"]', '[class*="consent-wall" i]',
          '[class*="adblock-wall" i]', '[id*="adblock-modal" i]'
        ];
        for (const sel of wallSels) {
          document.querySelectorAll(sel).forEach((el) => { el.remove(); });
        }
        if (document.documentElement && getComputedStyle(document.documentElement).overflow === 'hidden') {
          document.documentElement.style.setProperty('overflow', 'auto', 'important');
        }
        if (document.body && getComputedStyle(document.body).overflow === 'hidden') {
          document.body.style.setProperty('overflow', 'auto', 'important');
        }
      } catch (_) {}
    };
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', cleanSearchPage, { once: true });
    } else {
      cleanSearchPage();
    }
    const mo = new MutationObserver(cleanSearchPage);
    mo.observe(document.documentElement || document, { childList: true, subtree: true });
    setTimeout(() => { try { mo.disconnect(); } catch (_) {} }, 12000);
  } catch (_) {}
})();
"#,
        );
        if !shorts_js.is_empty() { js.push('\n'); js.push_str(&shorts_js); }
        js
    }
}

/// Fast, lock-free URL check used by `with_navigation_handler` and `with_new_window_req_handler`
/// to kill ad/pop-under/casino/push-spam/tracker navigations before a single byte loads.
pub fn is_blocked_popup_or_ad_url(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        return false;
    }
    for safe in SAFE_ALLOWLIST_JS {
        if low.contains(safe) {
            return false;
        }
    }
    for host in BLOCKED_HOSTS_JS {
        if low.contains(host) {
            return true;
        }
    }
    false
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
