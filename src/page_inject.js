(function () {
  if (window.__ZEN_INJECTED) return;
  window.__ZEN_INJECTED = true;

  function ipc(obj) {
    try {
      if (window.ipc) window.ipc.postMessage(JSON.stringify(obj));
    } catch (_) {}
  }

  let host = null;
  let shadow = null;
  function ensureShadow() {
    if (shadow && host && document.documentElement.contains(host)) return shadow;
    host = document.createElement('div');
    host.id = '__zen_overlay_host';
    host.style.cssText = 'position:fixed;inset:0;z-index:2147483647;pointer-events:none;';
    document.documentElement.appendChild(host);
    shadow = host.attachShadow({ mode: 'open' });
    const style = document.createElement('style');
    style.textContent = `
      * { box-sizing: border-box; font-family: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", sans-serif; }
      .backdrop { position:fixed; inset:0; background:rgba(6,8,12,0.58); backdrop-filter:blur(10px); display:flex; align-items:center; justify-content:center; pointer-events:auto; animation:fadeIn .14s ease; }
      @keyframes fadeIn { from{opacity:0} to{opacity:1} }
      .spot { width:min(640px,90vw); background:rgba(18,20,26,0.96); border:1px solid rgba(255,255,255,0.14); border-radius:16px; box-shadow:0 24px 80px rgba(0,0,0,0.75); overflow:hidden; color:#f3f4f6; }
      .spot-top { display:flex; align-items:center; gap:10px; padding:14px 16px; border-bottom:1px solid rgba(255,255,255,0.08); }
      .spot-in { flex:1; background:transparent; border:none; outline:none; color:#fff; font-size:15px; }
      .spot-list { max-height:340px; overflow-y:auto; padding:6px; }
      .spot-item { display:flex; align-items:center; gap:10px; padding:9px 12px; border-radius:10px; cursor:pointer; color:#d1d5db; font-size:13px; }
      .spot-item:hover, .spot-item.sel { background:rgba(255,255,255,0.09); color:#fff; }
      .spot-fav { width:18px; height:18px; border-radius:4px; object-fit:contain; flex-shrink:0; }
      .spot-title { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; max-width:260px; }
      .spot-url { color:#8b92a2; font-size:12px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; flex:1; }
      .spot-badge { font-size:11px; color:#c4b5fd; background:rgba(139,92,246,0.18); border:1px solid rgba(139,92,246,0.35); border-radius:6px; padding:2px 7px; white-space:nowrap; }

      .sw-bar { position:fixed; top:50%; left:50%; transform:translate(-50%,-50%); background:rgba(18,20,28,0.94); backdrop-filter:blur(26px) saturate(165%); -webkit-backdrop-filter:blur(26px) saturate(165%); border:1px solid rgba(255,255,255,0.14); border-radius:20px; padding:16px 18px; display:flex; gap:14px; box-shadow:0 28px 84px rgba(0,0,0,0.8), inset 0 1px 0 rgba(255,255,255,0.08); pointer-events:auto; max-width:92vw; overflow-x:auto; }
      .sw-card { width:224px; flex-shrink:0; display:flex; flex-direction:column; gap:8px; cursor:pointer; }
      .sw-thumb { height:126px; border-radius:12px; background:linear-gradient(145deg,#191d27,#0f1219); border:2px solid rgba(255,255,255,0.11); padding:0; display:flex; flex-direction:column; justify-content:center; align-items:center; position:relative; overflow:hidden; transition:transform .14s ease, border-color .14s ease, box-shadow .14s ease; }
      .sw-card:hover .sw-thumb { border-color:rgba(255,255,255,0.28); transform:translateY(-1px); }
      .sw-img-bg { position:absolute; inset:0; width:100%; height:100%; object-fit:cover; filter:blur(16px) brightness(0.76) saturate(1.18); transform:scale(1.14); pointer-events:none; }
      .sw-img-fg { position:relative; z-index:1; width:100%; height:100%; object-fit:contain; display:block; }
      .sw-img { position:relative; z-index:1; width:100%; height:100%; object-fit:cover; object-position:top center; display:block; }
      .sw-fallback { width:100%; height:100%; padding:12px 14px; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:8px; text-align:center; background:radial-gradient(circle at 50% 25%, rgba(56,189,248,0.14), rgba(16,18,26,0.96) 72%); box-sizing:border-box; }
      .sw-fb-ic { width:38px; height:38px; border-radius:11px; background:rgba(255,255,255,0.08); border:1px solid rgba(255,255,255,0.12); display:flex; align-items:center; justify-content:center; font-size:19px; font-weight:700; color:#e5e7eb; flex-shrink:0; overflow:hidden; }
      .sw-fb-ic img { width:24px; height:24px; object-fit:contain; border-radius:5px; }
      .sw-fb-badge { font-size:10px; color:#93c5fd; background:rgba(56,189,248,0.14); border:1px solid rgba(56,189,248,0.28); border-radius:99px; padding:1.5px 8px; max-width:92%; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
      
      .bm-hover-card { position:fixed; top:10px; right:14px; width:280px; max-height:380px; overflow-y:auto; background:rgba(20,19,24,0.97); backdrop-filter:blur(22px); border:1px solid rgba(255,255,255,0.13); border-radius:16px; padding:10px; box-shadow:0 24px 70px rgba(0,0,0,0.82); pointer-events:auto; color:#f3f4f6; animation:fadeIn .14s ease; }
      .bm-hc-head { display:flex; align-items:center; justify-content:space-between; padding:2px 6px 8px; border-bottom:1px solid rgba(255,255,255,0.08); margin-bottom:6px; font-size:12px; font-weight:600; color:#d1d5db; }
      .bm-hc-item { display:flex; align-items:center; gap:10px; padding:8px; border-radius:11px; cursor:pointer; transition:background .12s; }
      .bm-hc-item:hover { background:rgba(255,255,255,0.09); }
      .bm-hc-ic { width:34px; height:34px; border-radius:9px; background:rgba(255,255,255,0.08); display:flex; align-items:center; justify-content:center; flex-shrink:0; overflow:hidden; }
      .bm-hc-ic img { width:20px; height:20px; border-radius:4px; }
      .bm-hc-meta { flex:1; min-width:0; }
      .bm-hc-t { font-size:13px; font-weight:600; color:#f3f4f6; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
      .bm-hc-u { font-size:11px; color:#9ca3af; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; margin-top:2px; }
      .tabs-hover-card { position:fixed; top:8px; left:52px; width:min(340px,90vw); max-height:430px; overflow-y:auto; background:rgba(18,19,24,0.97); backdrop-filter:blur(22px); border:1px solid rgba(255,255,255,0.14); border-radius:14px; padding:8px; box-shadow:0 22px 64px rgba(0,0,0,0.82); pointer-events:auto; color:#f3f4f6; animation:fadeIn .13s ease; display:flex; flex-direction:column; gap:4px; }
      .thc-head { display:flex; align-items:center; justify-content:space-between; padding:3px 6px 7px; border-bottom:1px solid rgba(255,255,255,0.08); margin-bottom:2px; font-size:12px; font-weight:600; color:#e5e7eb; }
      .thc-new { background:rgba(255,255,255,0.08); border:none; color:#e5e7eb; border-radius:7px; padding:3px 8px; font-size:11px; cursor:pointer; }
      .thc-new:hover { background:rgba(56,189,248,0.22); color:#7dd3fc; }
      .thc-tab { display:flex; align-items:center; gap:8px; padding:7px 9px; border-radius:9px; background:rgba(255,255,255,0.04); border:1px solid transparent; cursor:pointer; transition:background .12s, border-color .12s; }
      .thc-tab:hover { background:rgba(255,255,255,0.11); color:#fff; }
      .thc-tab.active { background:rgba(56,189,248,0.16); border-color:rgba(56,189,248,0.55); color:#fff; }
      .thc-tab.unloaded { opacity:0.55; }
      .thc-fav { width:16px; height:16px; border-radius:4px; flex-shrink:0; object-fit:contain; }
      .thc-meta { flex:1; min-width:0; }
      .thc-title { font-size:12.5px; font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
      .thc-host { font-size:10.5px; color:#9ca3af; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
      .thc-x { background:transparent; border:none; color:#9ca3af; cursor:pointer; font-size:14px; width:22px; height:22px; border-radius:6px; flex-shrink:0; }
      .thc-x:hover { background:rgba(239,68,68,0.25); color:#fca5a5; }

      .ai-hub { position:fixed; top:16px; right:16px; width:min(420px,92vw); max-height:82vh; background:rgba(16,18,24,0.97); backdrop-filter:blur(22px); border:1px solid rgba(255,255,255,0.15); border-radius:16px; padding:14px; box-shadow:0 24px 72px rgba(0,0,0,0.82); pointer-events:auto; color:#f3f4f6; display:flex; flex-direction:column; gap:10px; animation:fadeIn .15s ease; }
      .ai-head { display:flex; align-items:center; justify-content:space-between; gap:8px; }
      .ai-title { font-size:14px; font-weight:700; display:flex; align-items:center; gap:7px; }
      .ai-badge { font-size:10.5px; font-weight:500; padding:2px 7px; border-radius:99px; background:rgba(56,189,248,0.18); color:#7dd3fc; border:1px solid rgba(56,189,248,0.35); }
      .ai-chips { display:flex; flex-wrap:wrap; gap:6px; }
      .ai-chip { padding:5px 10px; border-radius:99px; border:1px solid rgba(255,255,255,0.12); background:rgba(255,255,255,0.06); color:#e5e7eb; font-size:11.5px; cursor:pointer; transition:all .12s; }
      .ai-chip:hover { background:rgba(56,189,248,0.22); border-color:rgba(56,189,248,0.5); color:#fff; }
      .ai-ask-row { display:flex; gap:6px; }
      .ai-ask-in { flex:1; background:rgba(255,255,255,0.07); border:1px solid rgba(255,255,255,0.13); border-radius:10px; padding:8px 10px; color:#fff; font-size:12.5px; outline:none; }
      .ai-ask-in:focus { border-color:#38bdf8; }
      .ai-send { background:#38bdf8; color:#091018; border:none; border-radius:10px; padding:0 13px; font-weight:700; font-size:12.5px; cursor:pointer; }
      .ai-send:hover { background:#7dd3fc; }
      .ai-out { max-height:300px; overflow-y:auto; background:rgba(255,255,255,0.04); border:1px solid rgba(255,255,255,0.08); border-radius:11px; padding:10px 12px; font-size:12.5px; line-height:1.55; white-space:pre-wrap; color:#e5e7eb; }
      .ai-foot { display:flex; align-items:center; justify-content:space-between; gap:8px; }

      .app-menu { position:fixed; top:10px; left:10px; width:270px; background:rgba(24,25,29,0.98); backdrop-filter:blur(22px); border:1px solid rgba(255,255,255,0.13); border-radius:14px; padding:6px; box-shadow:0 24px 70px rgba(0,0,0,0.8); pointer-events:auto; color:#e5e7eb; font-size:13px; }
      .am-row { display:flex; align-items:center; justify-content:space-between; padding:7px 10px; border-radius:8px; cursor:pointer; }
      .am-row:hover { background:rgba(255,255,255,0.09); color:#fff; }
      .am-l { display:flex; align-items:center; gap:10px; }
      .am-k { font-size:11.5px; color:#8b92a2; }
      .am-sep { height:1px; background:rgba(255,255,255,0.09); margin:5px 4px; }
      .am-zoom { display:flex; align-items:center; justify-content:space-between; padding:6px 10px; }
      .am-zbtn { background:rgba(255,255,255,0.08); border:none; color:#fff; width:26px; height:24px; border-radius:6px; cursor:pointer; font-size:14px; }
      .am-zbtn:hover { background:rgba(255,255,255,0.16); }
      .sw-card.active .sw-thumb { border-color:#38bdf8; transform:scale(1.025); box-shadow:0 0 0 3px rgba(56,189,248,0.24), 0 10px 26px rgba(0,0,0,0.45); }
      .sw-card.unloaded .sw-thumb { opacity:0.62; filter:grayscale(0.55); }
      .sw-host { font-size:10.5px; color:#9ca3af; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; max-width:100%; }
      .sw-preview-txt { font-size:12px; font-weight:600; color:#f3f4f6; line-height:1.3; overflow:hidden; display:-webkit-box; -webkit-line-clamp:2; -webkit-box-orient:vertical; max-width:100%; }
      .sw-foot { display:flex; align-items:center; gap:8px; padding:0 2px; min-width:0; }
      .sw-foot-meta { display:flex; flex-direction:column; min-width:0; flex:1; gap:1px; }
      .sw-label { font-size:12.2px; font-weight:600; color:#f9fafb; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; line-height:1.25; }
      .sw-subhost { font-size:10.5px; color:#8b95a7; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; line-height:1.2; }
      .sw-icon { width:18px; height:18px; border-radius:5px; flex-shrink:0; object-fit:contain; }
      .sw-icon-txt { width:18px; height:18px; border-radius:5px; flex-shrink:0; background:rgba(255,255,255,0.1); display:flex; align-items:center; justify-content:center; font-size:11px; color:#e5e7eb; font-weight:700; }

      .ctx { position:fixed; min-width:236px; background:rgba(15,17,24,0.93); backdrop-filter:blur(26px) saturate(165%); -webkit-backdrop-filter:blur(26px) saturate(165%); border:1px solid rgba(255,255,255,0.13); border-radius:14px; padding:6px; box-shadow:0 24px 60px rgba(0,0,0,0.78), inset 0 1px 0 rgba(255,255,255,0.08); pointer-events:auto; color:#e5e7eb; font-size:12.8px; animation:ctxPop .13s cubic-bezier(0.22,1,0.36,1); }
      @keyframes ctxPop { from { opacity:0; transform:translateY(-4px) scale(0.97); } to { opacity:1; transform:translateY(0) scale(1); } }
      .ctx-item { display:flex; align-items:center; justify-content:space-between; gap:12px; padding:7.5px 11px; border-radius:9px; border:1px solid transparent; cursor:pointer; font-weight:500; transition:background .13s ease, border-color .13s ease, color .13s ease; }
      .ctx-item:hover { background:rgba(56,189,248,0.17); border-color:rgba(56,189,248,0.35); color:#fff; }
      .ctx-sep { height:1px; background:linear-gradient(90deg, transparent, rgba(255,255,255,0.12), transparent); margin:5px 6px; }

      .pop { position:fixed; max-width:390px; background:rgba(20,22,28,0.98); border:1px solid rgba(255,255,255,0.16); border-radius:14px; padding:14px 16px; color:#f3f4f6; box-shadow:0 20px 60px rgba(0,0,0,0.75); pointer-events:auto; font-size:13px; line-height:1.5; }
      .pop-head { display:flex; align-items:center; justify-content:space-between; margin-bottom:8px; }
      .pop-title { font-weight:700; font-size:14px; color:#fff; }
      .pop-close { background:transparent; border:none; color:#9ca3af; cursor:pointer; font-size:16px; }
      .pop-body { max-height:260px; overflow-y:auto; white-space:pre-wrap; color:#d1d5db; }

      /* Floating Read-Aloud Controller Bar (Full Controls + Highlight + Auto-Scroll + Auto-Next) */
      .tts-bar { position:fixed; bottom:18px; left:50%; transform:translateX(-50%); width:min(760px,95vw); background:rgba(16,18,24,0.96); backdrop-filter:blur(22px); border:1px solid rgba(255,255,255,0.15); border-radius:16px; padding:10px 14px; box-shadow:0 22px 60px rgba(0,0,0,0.78); pointer-events:auto; color:#f3f4f6; display:flex; flex-direction:column; gap:8px; animation:fadeIn .16s ease; }
      .tts-row { display:flex; align-items:center; gap:6px; flex-wrap:nowrap; }
      .tts-controls-row { display:flex; align-items:center; gap:6px; flex-wrap:wrap; padding-top:6px; border-top:1px solid rgba(255,255,255,0.08); }
      .tts-btn { min-width:30px; height:30px; padding:0 6px; border-radius:8px; border:1px solid rgba(255,255,255,0.1); background:rgba(255,255,255,0.06); color:#f3f4f6; cursor:pointer; font-size:13px; display:inline-flex; align-items:center; justify-content:center; flex-shrink:0; transition:background .12s, border-color .12s; }
      .tts-btn:hover { background:rgba(255,255,255,0.15); }
      .tts-btn.primary { background:#38bdf8; color:#091018; border-color:transparent; font-weight:700; min-width:34px; }
      .tts-btn.primary:hover { background:#7dd3fc; }
      .tts-btn.danger:hover { background:rgba(239,68,68,0.28); color:#fca5a5; }
      .tts-pill { height:26px; padding:0 9px; border-radius:99px; border:1px solid rgba(255,255,255,0.12); background:rgba(255,255,255,0.06); color:#d1d5db; cursor:pointer; font-size:11.5px; font-weight:500; display:inline-flex; align-items:center; gap:5px; white-space:nowrap; transition:all .12s; }
      .tts-pill:hover { background:rgba(255,255,255,0.13); color:#fff; }
      .tts-pill.on { background:rgba(56,189,248,0.2); border-color:rgba(56,189,248,0.55); color:#7dd3fc; }
      .tts-pill.warn { background:rgba(250,204,21,0.18); border-color:rgba(250,204,21,0.5); color:#fde047; }
      .tts-spd { display:inline-flex; align-items:center; gap:2px; background:rgba(255,255,255,0.06); border:1px solid rgba(255,255,255,0.1); border-radius:99px; padding:1px 4px; height:26px; }
      .tts-spd button { background:transparent; border:none; color:#e5e7eb; cursor:pointer; width:20px; height:20px; border-radius:50%; font-size:13px; display:flex; align-items:center; justify-content:center; }
      .tts-spd button:hover { background:rgba(255,255,255,0.14); }
      .tts-spd span { font-size:11.5px; font-weight:600; min-width:34px; text-align:center; color:#f9fafb; }
      .tts-sel { height:26px; max-width:175px; background:rgba(255,255,255,0.07); border:1px solid rgba(255,255,255,0.12); border-radius:8px; color:#f3f4f6; font-size:11.5px; padding:0 6px; outline:none; cursor:pointer; }
      .tts-sel option { background:#14161c; color:#f3f4f6; }
      .tts-vol { display:inline-flex; align-items:center; gap:4px; font-size:11.5px; color:#d1d5db; }
      .tts-vol input { width:58px; accent-color:#38bdf8; cursor:pointer; }
      .tts-meta { flex:1; min-width:0; }
      .tts-snippet { font-size:12px; color:#e5e7eb; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
      .tts-sub { font-size:10.5px; color:#9ca3af; display:flex; gap:8px; margin-top:2px; align-items:center; }
      .tts-prog-wrap { width:100%; height:5px; background:rgba(255,255,255,0.1); border-radius:99px; overflow:hidden; cursor:pointer; position:relative; }
      .tts-prog-fill { height:100%; background:linear-gradient(90deg,#38bdf8,#818cf8); border-radius:99px; transition:width .2s ease; }

      /* Zen/Arc Extensions & Site Control Popover (image_ff2b54.png) */
      .ext-wrap { position:fixed; top:12px; left:12px; width:284px; background:rgba(24,25,28,0.98); backdrop-filter:blur(22px); border:1px solid rgba(255,255,255,0.13); border-radius:16px; padding:12px; box-shadow:0 24px 70px rgba(0,0,0,0.78); pointer-events:auto; color:#f3f4f6; font-size:13px; }
      .ext-top4 { display:grid; grid-template-columns:repeat(4,1fr); gap:8px; margin-bottom:14px; }
      .ext-act { height:38px; border-radius:10px; border:none; background:rgba(255,255,255,0.07); color:#e5e7eb; cursor:pointer; font-size:16px; display:flex; align-items:center; justify-content:center; }
      .ext-act:hover { background:rgba(255,255,255,0.14); }
      .ext-act.on { background:rgba(56,189,248,0.22); color:#38bdf8; }
      .ext-h { font-size:12px; font-weight:600; color:#d1d5db; margin:10px 0 8px; }
      .ext-grid { display:grid; grid-template-columns:repeat(4,1fr); gap:8px; }
      .ext-tile { height:42px; border-radius:10px; border:1px solid rgba(255,255,255,0.06); background:rgba(255,255,255,0.06); cursor:pointer; display:flex; align-items:center; justify-content:center; position:relative; font-size:16px; transition:background .12s, border-color .12s; }
      .ext-tile:hover { background:rgba(255,255,255,0.12); }
      .ext-tile.on { border-color:rgba(255,255,255,0.22); background:rgba(255,255,255,0.11); }
      .ext-tile.off { opacity:0.45; }
      .ext-badge { position:absolute; top:3px; right:4px; background:#e5e7eb; color:#111; font-size:9px; font-weight:700; padding:0 4px; border-radius:4px; line-height:13px; }
      .ext-row { display:flex; align-items:center; gap:10px; padding:7px 6px; border-radius:10px; cursor:pointer; }
      .ext-row:hover { background:rgba(255,255,255,0.07); }
      .ext-circ { width:34px; height:34px; border-radius:50%; background:rgba(255,255,255,0.14); color:#111; display:flex; align-items:center; justify-content:center; font-size:15px; flex-shrink:0; }
      .ext-circ.active { background:#e5e7eb; color:#111; }
      .ext-rtxt { flex:1; min-width:0; }
      .ext-rname { font-size:12.5px; font-weight:500; color:#f3f4f6; }
      .ext-rsub { font-size:11px; color:#9ca3af; }
      .ext-foot { display:flex; align-items:center; justify-content:space-between; margin-top:10px; padding-top:10px; border-top:1px solid rgba(255,255,255,0.09); }
      .ext-sec { display:inline-flex; align-items:center; gap:6px; padding:6px 12px; border-radius:9px; background:rgba(255,255,255,0.08); font-size:12.5px; font-weight:600; color:#e5e7eb; border:none; cursor:pointer; }
      .ext-more { width:34px; height:32px; border-radius:9px; background:rgba(255,255,255,0.08); border:none; color:#e5e7eb; cursor:pointer; font-size:15px; }

      /* Inline Find Bar */
      .find-bar { position:fixed; top:14px; right:18px; background:rgba(20,22,28,0.96); border:1px solid rgba(255,255,255,0.16); border-radius:12px; padding:7px 10px; display:flex; align-items:center; gap:6px; box-shadow:0 12px 32px rgba(0,0,0,0.65); pointer-events:auto; color:#f3f4f6; }
      .find-in { background:transparent; border:none; outline:none; color:#fff; font-size:13px; width:190px; }
    `;
    shadow.appendChild(style);
    return shadow;
  }

  function clearOverlay(cls) {
    if (!shadow) return;
    shadow.querySelectorAll('.' + cls).forEach((el) => el.remove());
  }

  function favUrl(u) {
    try {
      const host = new URL(u).hostname;
      return 'https://www.google.com/s2/favicons?sz=64&domain=' + encodeURIComponent(host);
    } catch (_) {
      return '';
    }
  }

  // Extension / Boost CSS injection
  window.__ZEN_APPLY_EXT_CSS = function (css) {
    let st = document.getElementById('__zen_ext_css');
    if (!st) {
      st = document.createElement('style');
      st.id = '__zen_ext_css';
      (document.head || document.documentElement).appendChild(st);
    }
    st.textContent = css || '';
  };

  // 1. Floating Spotlight Search (Trusted-Types-safe DOM builder)
  window.__ZEN_OPEN_SPOTLIGHT = function (items, openInNewTab, currentUrl, searchMode, activeWsId) {
    const sh = ensureShadow();
    clearOverlay('backdrop');
    clearOverlay('ext-wrap');
    clearOverlay('app-menu');
    clearOverlay('app-menu-wrap');

    const bg = document.createElement('div');
    bg.className = 'backdrop';
    const spot = document.createElement('div');
    spot.className = 'spot';
    const top = document.createElement('div');
    top.className = 'spot-top';
    const ic = document.createElement('span');
    ic.style.opacity = '0.6';
    ic.textContent = '🔍';
    const input = document.createElement('input');
    input.className = 'spot-in';
    input.type = 'text';
    input.autocomplete = 'off';
    input.spellcheck = false;
    input.placeholder = 'Search, enter URL, statra://settings, or statra://flags...';
    const initUrl = (!openInNewTab && currentUrl) ? String(currentUrl) : '';
    input.value = initUrl;
    top.appendChild(ic);
    top.appendChild(input);
    const list = document.createElement('div');
    list.className = 'spot-list';
    spot.appendChild(top);

    // Search Interface chooser bar (shown prominently when Space search mode is "ask", or compact switcher anytime)
    const modeBar = document.createElement('div');
    const isAsk = (!searchMode || searchMode === 'ask');
    modeBar.style.cssText = 'display:flex;align-items:center;justify-content:space-between;gap:8px;padding:7px 14px;border-bottom:1px solid rgba(255,255,255,0.08);background:rgba(124,92,255,' + (isAsk ? '0.10' : '0.04') + ');font-size:11.5px;color:#cbd5e1;';
    const modeLeft = document.createElement('span');
    modeLeft.textContent = isAsk ? 'Choose search view for this Space:' : 'Search interface:';
    const modeBtns = document.createElement('div');
    modeBtns.style.cssText = 'display:flex;align-items:center;gap:6px;flex-wrap:wrap;';

    const mkModeBtn = (label, active, onClick) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = label;
      b.style.cssText = 'border:1px solid ' + (active ? 'rgba(139,92,246,0.75)' : 'rgba(255,255,255,0.14)') + ';background:' + (active ? 'rgba(139,92,246,0.28)' : 'rgba(255,255,255,0.05)') + ';color:#f8fafc;border-radius:7px;padding:3px 9px;font-size:11px;font-weight:600;cursor:pointer;';
      b.onmousedown = (e) => { e.preventDefault(); e.stopPropagation(); onClick(); };
      return b;
    };

    modeBtns.appendChild(mkModeBtn('Floating Spotlight', true, () => {
      if (isAsk) {
        ipc({ cmd: 'set_space_search_mode', id: activeWsId || '', mode: 'floating' });
        modeLeft.textContent = 'Saved: Floating Spotlight for this Space';
      }
      input.focus();
    }));
    modeBtns.appendChild(mkModeBtn('Full New-Tab Page ↗', false, () => {
      if (isAsk) {
        ipc({ cmd: 'set_space_search_mode', id: activeWsId || '', mode: 'newtab' });
      }
      bg.remove();
      ipc({ cmd: 'new_tab', url: 'statra://newtab', private: false });
    }));
    if (!isAsk) {
      modeBtns.appendChild(mkModeBtn('Ask Every Time', false, () => {
        ipc({ cmd: 'set_space_search_mode', id: activeWsId || '', mode: 'ask' });
        modeLeft.textContent = 'Saved: Ask every time in this Space';
      }));
    }
    modeBar.appendChild(modeLeft);
    modeBar.appendChild(modeBtns);
    spot.appendChild(modeBar);
    spot.appendChild(list);
    bg.appendChild(spot);

    let sel = 0;
    let userTyped = false;
    let userNavigated = false;
    let filtered = [];

    function looksLikeDomainOrUrl(raw) {
      const s = String(raw || '').trim();
      if (!s || /\s/.test(s)) return false;
      const low = s.toLowerCase();
      if (/^(https?:\/\/|statra:\/\/|zen:\/\/|file:\/\/|about:|chrome-extension:\/\/|edge-extension:\/\/)/.test(low)) return true;
      if (/^(localhost(:\d+)?(\/.*)?|127\.0\.0\.1(:\d+)?(\/.*)?)$/.test(low)) return true;
      return /^[a-z0-9-]+(\.[a-z0-9-]+)+(:\d+)?(\/.*)?$/i.test(s);
    }

    function toDirectUrl(raw) {
      const s = String(raw || '').trim();
      const low = s.toLowerCase();
      if (/^(https?:\/\/|statra:\/\/|zen:\/\/|file:\/\/|about:|chrome-extension:\/\/|edge-extension:\/\/)/.test(low)) return s;
      if (/^(localhost|127\.0\.0\.1)/.test(low)) return 'http://' + s;
      return 'https://' + s;
    }

    function hostLabel(u) {
      try { return new URL(u).hostname.replace(/^www\./, ''); } catch (_) { return String(u || '').replace(/^https?:\/\//, ''); }
    }

    function renderList() {
      const rawVal = input.value.trim();
      const q = userTyped ? rawVal.toLowerCase() : '';
      const matches = (items || []).filter(
        (it) => !q || (it.title || '').toLowerCase().includes(q) || (it.url || '').toLowerCase().includes(q)
      );
      if (q) {
        matches.sort((a, b) => {
          const ha = hostLabel(a.url).toLowerCase();
          const hb = hostLabel(b.url).toLowerCase();
          const sa = ha.startsWith(q) ? 0 : (ha.includes(q) ? 1 : 2);
          const sb = hb.startsWith(q) ? 0 : (hb.includes(q) ? 1 : 2);
          return sa - sb;
        });
      }
      filtered = [];
      if (userTyped && rawVal) {
        if (looksLikeDomainOrUrl(rawVal)) {
          const direct = toDirectUrl(rawVal);
          filtered.push({
            title: rawVal.replace(/^https?:\/\//i, ''),
            url: direct,
            directAction: 'visit',
            badge: 'Go to Site →',
          });
        } else {
          filtered.push({
            title: 'Search for "' + rawVal + '"',
            url: rawVal,
            directAction: 'search',
            badge: 'Search →',
          });
        }
      }
      for (const m of matches) {
        if (filtered.length >= 7) break;
        filtered.push(m);
      }
      if (sel >= filtered.length) sel = 0;
      list.textContent = '';
      filtered.forEach((it, idx) => {
        const row = document.createElement('div');
        row.className = 'spot-item' + (idx === sel ? ' sel' : '');
        const img = document.createElement('img');
        img.className = 'spot-fav';
        img.referrerPolicy = 'no-referrer';
        img.src = it.directAction === 'search' ? '' : favUrl(it.url);
        if (it.directAction === 'search') img.style.visibility = 'hidden';
        img.onerror = () => { img.style.visibility = 'hidden'; };
        const tSpan = document.createElement('span');
        tSpan.className = 'spot-title';
        tSpan.textContent = it.title || hostLabel(it.url) || '';
        const uSpan = document.createElement('span');
        uSpan.className = 'spot-url';
        uSpan.textContent = it.directAction === 'search' ? '' : (it.url || '').replace(/^https?:\/\//, '');
        row.appendChild(img);
        row.appendChild(tSpan);
        row.appendChild(uSpan);
        const badgeText = it.badge || (it.tab_id ? 'Switch to Tab →' : 'Visit →');
        const b = document.createElement('span');
        b.className = 'spot-badge';
        b.textContent = badgeText;
        row.appendChild(b);
        row.addEventListener('mousedown', (e) => {
          e.preventDefault();
          e.stopPropagation();
          pick(idx);
        });
        list.appendChild(row);
      });
    }

    function pick(idx) {
      const it = filtered[idx];
      bg.remove();
      if (!it) return;
      if (it.tab_id) ipc({ cmd: 'switch_tab', id: it.tab_id });
      else if (it.url) ipc({ cmd: openInNewTab ? 'new_tab' : 'navigate', url: it.url });
    }

    input.addEventListener('input', (e) => {
      e.stopPropagation();
      userTyped = true;
      userNavigated = false;
      sel = 0;
      renderList();
    });
    const stopBubble = (e) => { e.stopPropagation(); };
    input.addEventListener('keypress', stopBubble);
    input.addEventListener('keyup', stopBubble);
    input.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.key === 'Escape') {
        e.preventDefault();
        bg.remove();
      } else if (e.key === 'Tab') {
        e.preventDefault();
        const candidate = filtered[sel] && filtered[sel].directAction ? filtered[1] : filtered[sel];
        if (candidate && candidate.url) {
          input.value = candidate.url.replace(/^https?:\/\//, '');
          userTyped = true;
          userNavigated = false;
          sel = 0;
          renderList();
        }
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        userNavigated = true;
        sel = Math.min(sel + 1, Math.max(0, filtered.length - 1));
        renderList();
      } else if (e.key === 'ArrowUp') {
        e.preventDefault();
        userNavigated = true;
        sel = Math.max(sel - 1, 0);
        renderList();
      } else if (e.key === 'Enter') {
        e.preventDefault();
        const val = input.value.trim();
        if (userNavigated && filtered[sel]) {
          pick(sel);
        } else if (val) {
          const target = looksLikeDomainOrUrl(val) ? toDirectUrl(val) : val;
          bg.remove();
          ipc({ cmd: openInNewTab ? 'new_tab' : 'navigate', url: target });
        } else if (filtered[sel]) {
          pick(sel);
        } else {
          bg.remove();
        }
      }
    });
    bg.onclick = (e) => { if (e.target === bg) bg.remove(); };
    sh.appendChild(bg);
    renderList();
    const focusAndSelect = () => {
      try {
        input.focus();
        if (input.value) input.select();
      } catch (_) {}
    };
    focusAndSelect();
    setTimeout(focusAndSelect, 25);
  };

  let __statraOverlayModCss = '';
  function applyOverlayModCssToShadow(sh) {
    if (!sh) return;
    let st = sh.getElementById('statra-ov-mod-css');
    if (!st) {
      st = document.createElement('style');
      st.id = 'statra-ov-mod-css';
      sh.appendChild(st);
    }
    st.textContent = __statraOverlayModCss || '';
  }
  window.__STATRA_SET_OVERLAY_MOD_CSS = function (css) {
    __statraOverlayModCss = String(css || '');
    if (shadow) applyOverlayModCssToShadow(shadow);
  };

  // 2. Horizontal Alt+Tab / Ctrl+Tab Preview Strip (Trusted-Types-safe DOM builder)
  let switcherOpen = false;
  window.__ZEN_SHOW_SWITCHER = function (tabs, activeIdx) {
    const sh = ensureShadow();
    applyOverlayModCssToShadow(sh);
    clearOverlay('sw-bar');
    switcherOpen = true;
    const bar = document.createElement('div');
    bar.className = 'sw-bar';

    function internalMeta(u, title) {
      const low = String(u || '').toLowerCase();
      if (low.startsWith('statra://settings') || low.startsWith('zen://settings')) return { emoji: '⚙️', title: 'Statra Settings', badge: 'statra://settings' };
      if (low.startsWith('statra://history') || low.startsWith('zen://history')) return { emoji: '🕒', title: 'History', badge: 'statra://history' };
      if (low.startsWith('statra://downloads') || low.startsWith('zen://downloads')) return { emoji: '⬇️', title: 'Downloads', badge: 'statra://downloads' };
      if (low.startsWith('statra://bookmarks') || low.startsWith('zen://bookmarks')) return { emoji: '⭐', title: 'Bookmarks', badge: 'statra://bookmarks' };
      if (low.startsWith('statra://') || low.startsWith('zen://') || low === 'about:blank' || !low) return { emoji: '✨', title: title || 'New Tab', badge: 'statra://newtab' };
      return null;
    }

    function smartTitle(t, host) {
      const raw = String(t.title || '').trim();
      const bareHost = String(host || '').replace(/^www\./, '');
      const rawClean = raw.replace(/^www\./, '');
      if (raw && rawClean.toLowerCase() !== bareHost.toLowerCase() && raw.toLowerCase() !== 'about:blank') {
        return raw;
      }
      try {
        const u = new URL(t.url);
        const segs = u.pathname.split('/').filter(Boolean);
        if (segs.length >= 2) return decodeURIComponent(segs[0] + '/' + segs[1]);
        if (segs.length === 1) return decodeURIComponent(segs[0]);
      } catch (_) {}
      return raw || bareHost || 'Tab';
    }

    function buildFallback(thumb, opts) {
      while (thumb.firstChild) thumb.removeChild(thumb.firstChild);
      const fb = document.createElement('div');
      fb.className = 'sw-fallback';
      const icBox = document.createElement('div');
      icBox.className = 'sw-fb-ic';
      if (opts.emoji) {
        icBox.textContent = opts.emoji;
      } else if (opts.fav) {
        const fi = document.createElement('img');
        fi.referrerPolicy = 'no-referrer';
        fi.src = opts.fav;
        fi.onerror = () => {
          fi.remove();
          icBox.textContent = (opts.monogram || '🌐').toUpperCase();
        };
        icBox.appendChild(fi);
      } else {
        icBox.textContent = (opts.monogram || '🌐').toUpperCase();
      }
      const pt = document.createElement('div');
      pt.className = 'sw-preview-txt';
      pt.textContent = opts.title || 'Tab';
      const bd = document.createElement('div');
      bd.className = 'sw-fb-badge';
      bd.textContent = opts.badge || opts.host || 'statra';
      fb.appendChild(icBox);
      fb.appendChild(pt);
      fb.appendChild(bd);
      thumb.appendChild(fb);
    }

    (tabs || []).forEach((t, i) => {
      let host = '';
      try { host = new URL(t.url).hostname.replace(/^www\./, ''); } catch (_) {}
      const intMeta = internalMeta(t.url, t.title);
      const displayTitle = intMeta ? intMeta.title : smartTitle(t, host);
      const displaySub = intMeta ? intMeta.badge : (host + (t.unloaded ? ' · Unloaded' : ''));
      const fav = intMeta ? '' : favUrl(t.url);
      const monogram = (displayTitle || host || 'S').trim().charAt(0) || 'S';

      const card = document.createElement('div');
      card.className = 'sw-card' + (i === activeIdx ? ' active' : '') + (t.unloaded ? ' unloaded' : '');
      const thumb = document.createElement('div');
      thumb.className = 'sw-thumb';

      const fbOpts = {
        emoji: intMeta ? intMeta.emoji : '',
        fav,
        monogram,
        title: displayTitle,
        host,
        badge: intMeta ? intMeta.badge : (t.unloaded ? (host + ' · Unloaded') : host)
      };

      function showHeroOrFallback() {
        while (thumb.firstChild) thumb.removeChild(thumb.firstChild);
        if (t.preview_img && !intMeta) {
          const bg = document.createElement('img');
          bg.className = 'sw-img-bg';
          bg.referrerPolicy = 'no-referrer';
          bg.src = t.preview_img;
          bg.onerror = () => { bg.style.display = 'none'; };

          const fg = document.createElement('img');
          fg.className = 'sw-img-fg';
          fg.referrerPolicy = 'no-referrer';
          fg.src = t.preview_img;
          fg.onerror = () => buildFallback(thumb, fbOpts);

          thumb.appendChild(bg);
          thumb.appendChild(fg);
        } else {
          buildFallback(thumb, fbOpts);
        }
      }

      // Windows-style live page preview FIRST whenever a real captured screenshot exists
      if (t.preview && String(t.preview).startsWith('data:image/')) {
        const live = document.createElement('img');
        live.className = 'sw-img';
        live.src = t.preview;
        live.onerror = () => showHeroOrFallback();
        thumb.appendChild(live);
      } else {
        showHeroOrFallback();
      }

      const foot = document.createElement('div');
      foot.className = 'sw-foot';
      if (intMeta) {
        const icoTxt = document.createElement('span');
        icoTxt.className = 'sw-icon-txt';
        icoTxt.textContent = intMeta.emoji;
        foot.appendChild(icoTxt);
      } else if (fav) {
        const ico = document.createElement('img');
        ico.className = 'sw-icon';
        ico.referrerPolicy = 'no-referrer';
        ico.src = fav;
        ico.onerror = () => {
          const rep = document.createElement('span');
          rep.className = 'sw-icon-txt';
          rep.textContent = monogram.toUpperCase();
          ico.replaceWith(rep);
        };
        foot.appendChild(ico);
      } else {
        const icoTxt = document.createElement('span');
        icoTxt.className = 'sw-icon-txt';
        icoTxt.textContent = monogram.toUpperCase();
        foot.appendChild(icoTxt);
      }
      const meta = document.createElement('div');
      meta.className = 'sw-foot-meta';
      const lbl = document.createElement('span');
      lbl.className = 'sw-label';
      lbl.textContent = displayTitle;
      const sub = document.createElement('span');
      sub.className = 'sw-subhost';
      sub.textContent = displaySub;
      meta.appendChild(lbl);
      meta.appendChild(sub);
      foot.appendChild(meta);

      card.appendChild(thumb);
      card.appendChild(foot);
      card.onclick = () => {
        switcherOpen = false;
        bar.remove();
        ipc({ cmd: 'switch_tab', id: Number(t.id) });
      };
      bar.appendChild(card);
    });
    sh.appendChild(bar);
  };

  window.__ZEN_HIDE_SWITCHER = function () {
    switcherOpen = false;
    clearOverlay('sw-bar');
  };

  // 3. Toast / Inline Dictionary & AI Popup (Trusted-Types-safe DOM builder)
  window.__ZEN_SHOW_TOAST = function (title, body, x, y) {
    const sh = ensureShadow();
    clearOverlay('pop');
    const p = document.createElement('div');
    p.className = 'pop';
    const left = x ? Math.min(x, window.innerWidth - 400) : window.innerWidth - 410;
    const top = y ? Math.min(y, window.innerHeight - 260) : 20;
    p.style.left = Math.max(12, left) + 'px';
    p.style.top = Math.max(12, top) + 'px';
    const hd = document.createElement('div');
    hd.className = 'pop-head';
    const pt = document.createElement('span');
    pt.className = 'pop-title';
    pt.textContent = title || '';
    const pc = document.createElement('button');
    pc.className = 'pop-close';
    pc.textContent = '×';
    pc.onclick = () => p.remove();
    hd.appendChild(pt);
    hd.appendChild(pc);
    const pb = document.createElement('div');
    pb.className = 'pop-body';
    pb.textContent = body || '';
    p.appendChild(hd);
    p.appendChild(pb);
    sh.appendChild(p);
  };

  // 4. Statra Read Aloud Engine (Paragraph + Word-by-Word Highlight, Auto-Scroll, Auto-Next Page, Full Controls)
  let wsChunks = [];
  let wsIdx = 0;
  let wsPaused = false;
  let wsActive = false;

  const RA_PREFS_KEY = '__statra_ra_prefs_v1';
  const RA_AUTONEXT_KEY = '__statra_ra_autonext_v1';

  function loadRaPrefs() {
    const def = { mode: 'both', autoScroll: true, autoNext: true, rate: 1.0, volume: 1.0, voiceName: '', expanded: true };
    try {
      const raw = localStorage.getItem(RA_PREFS_KEY);
      if (raw) return Object.assign(def, JSON.parse(raw));
    } catch (_) {}
    return def;
  }

  function saveRaPrefs(p) {
    try { localStorage.setItem(RA_PREFS_KEY, JSON.stringify(p)); } catch (_) {}
  }

  const ra = {
    active: false,
    paused: false,
    blocks: [],
    blockIdx: 0,
    sentIdx: 0,
    prefs: loadRaPrefs(),
    wordTimer: null,
    nextTimer: null,
    nextCountdown: 0,
    currentWordMap: null,
    currentWordRange: null,
    currentSentOffset: 0,
    currentEl: null,
    utterance: null,
    gen: 0,
    boundarySeen: false,
    nextTarget: null,
    scrollBound: false,
  };

  function ensureRaDocStyle() {
    let st = document.getElementById('__statra_ra_style');
    if (!st) {
      st = document.createElement('style');
      st.id = '__statra_ra_style';
      st.textContent = `
        .statra-ra-para {
          background: rgba(56, 189, 248, 0.16) !important;
          box-shadow: inset 3px 0 0 #38bdf8, 0 0 0 2px rgba(56, 189, 248, 0.14) !important;
          border-radius: 6px !important;
          transition: background 0.2s ease, box-shadow 0.2s ease !important;
        }
        #__statra_ra_word_layer {
          position: fixed;
          inset: 0;
          pointer-events: none;
          z-index: 2147483645;
          overflow: hidden;
        }
        .statra-ra-word-box {
          position: fixed;
          background: rgba(250, 204, 21, 0.36);
          border-bottom: 2px solid #facc15;
          border-radius: 4px;
          pointer-events: none;
          transition: left 45ms linear, top 45ms linear, width 45ms linear, height 45ms linear;
        }
      `;
      (document.head || document.documentElement).appendChild(st);
    }
    let layer = document.getElementById('__statra_ra_word_layer');
    if (!layer) {
      layer = document.createElement('div');
      layer.id = '__statra_ra_word_layer';
      document.documentElement.appendChild(layer);
    }
    return layer;
  }

  function clearRaWordBox() {
    const layer = document.getElementById('__statra_ra_word_layer');
    if (layer) {
      while (layer.firstChild) layer.removeChild(layer.firstChild);
    }
    ra.currentWordRange = null;
  }

  function clearRaHighlights() {
    if (ra.currentEl) {
      try { ra.currentEl.classList.remove('statra-ra-para'); } catch (_) {}
      ra.currentEl = null;
    }
    document.querySelectorAll('.statra-ra-para').forEach((el) => el.classList.remove('statra-ra-para'));
    clearRaWordBox();
  }

  function renderWordBoxFromRange(range) {
    const layer = ensureRaDocStyle();
    while (layer.firstChild) layer.removeChild(layer.firstChild);
    if (!range || ra.prefs.mode === 'paragraph') return;
    try {
      const rects = range.getClientRects();
      let firstRect = null;
      for (let i = 0; i < rects.length; i++) {
        const r = rects[i];
        if (r.width < 1 || r.height < 1) continue;
        if (!firstRect) firstRect = r;
        const box = document.createElement('div');
        box.className = 'statra-ra-word-box';
        box.style.left = (r.left - 2) + 'px';
        box.style.top = (r.top - 1) + 'px';
        box.style.width = (r.width + 4) + 'px';
        box.style.height = (r.height + 2) + 'px';
        layer.appendChild(box);
      }
      if (firstRect && ra.prefs.autoScroll) {
        const vh = window.innerHeight || 800;
        if (firstRect.bottom > vh * 0.78 || firstRect.top < vh * 0.14) {
          window.scrollBy({ top: firstRect.top - vh * 0.42, behavior: 'smooth' });
        }
      }
    } catch (_) {}
  }

  function syncWordBoxPosition() {
    if (!ra.active || !ra.currentWordRange) return;
    renderWordBoxFromRange(ra.currentWordRange);
  }

  function bindRaScrollSync() {
    if (ra.scrollBound) return;
    ra.scrollBound = true;
    window.addEventListener('scroll', syncWordBoxPosition, { passive: true });
    window.addEventListener('resize', syncWordBoxPosition, { passive: true });
  }

  function splitIntoSentences(text) {
    const out = [];
    const re = /[^.!?\n]+(?:[.!?]+["')\]\s]*|\n+|$)/g;
    let m;
    while ((m = re.exec(text)) !== null) {
      const raw = m[0];
      const trimmed = raw.trim();
      if (trimmed.length > 0) {
        const lead = raw.indexOf(trimmed);
        out.push({ text: trimmed, offset: m.index + Math.max(0, lead) });
      }
      if (m.index === re.lastIndex) re.lastIndex++;
    }
    if (!out.length && text.trim()) {
      out.push({ text: text.trim(), offset: 0 });
    }
    return out;
  }

  function buildElementWordMap(el) {
    const segments = [];
    let fullText = '';
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        const p = node.parentElement;
        if (!p) return NodeFilter.FILTER_REJECT;
        if (p.closest('script,style,noscript,svg,code.hidden,[aria-hidden="true"]')) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      },
    });
    let n;
    while ((n = walker.nextNode())) {
      const val = n.nodeValue || '';
      if (!val.length) continue;
      segments.push({ node: n, start: fullText.length, end: fullText.length + val.length });
      fullText += val;
    }

    const words = [];
    const re = /\S+/g;
    let m;
    while ((m = re.exec(fullText)) !== null) {
      words.push({ start: m.index, end: m.index + m[0].length, text: m[0] });
    }

    function rangeForSpan(startIdx, endIdx) {
      if (!segments.length || endIdx <= startIdx) return null;
      let sNode = null, sOff = 0, eNode = null, eOff = 0;
      for (let i = 0; i < segments.length; i++) {
        const seg = segments[i];
        if (!sNode && startIdx >= seg.start && startIdx < seg.end) {
          sNode = seg.node;
          sOff = startIdx - seg.start;
        }
        if (endIdx > seg.start && endIdx <= seg.end) {
          eNode = seg.node;
          eOff = endIdx - seg.start;
          break;
        }
      }
      if (!sNode || !eNode) return null;
      try {
        const r = document.createRange();
        r.setStart(sNode, sOff);
        r.setEnd(eNode, eOff);
        return r;
      } catch (_) {
        return null;
      }
    }

    return { fullText, words, rangeForSpan };
  }

  function isElementVisible(el) {
    if (!el || el.nodeType !== 1) return false;
    if (el.closest('#__zen_overlay_host,nav,header,footer,aside,script,style,noscript,svg,button,input,textarea,select,[aria-hidden="true"]')) return false;
    const cs = window.getComputedStyle(el);
    if (!cs || cs.display === 'none' || cs.visibility === 'hidden' || parseFloat(cs.opacity) === 0) return false;
    const r = el.getBoundingClientRect();
    return r.width > 12 && r.height > 8;
  }

  function collectReadableBlocks() {
    const roots = [
      'article',
      'main',
      '[role="main"]',
      '#chapter-content',
      '.chapter-content',
      '.reading-content',
      '.entry-content',
      '.post-content',
      '.article-body',
      '.story-content',
    ];
    let root = null;
    for (const sel of roots) {
      const cand = document.querySelector(sel);
      if (cand && (cand.innerText || '').trim().length >= 120) {
        root = cand;
        break;
      }
    }
    if (!root) root = document.body;
    if (!root) return [];

    const selector = 'h1,h2,h3,h4,h5,h6,p,li,blockquote,pre,dt,dd,figcaption,td';
    const raw = Array.from(root.querySelectorAll(selector));
    const leafDivs = Array.from(root.querySelectorAll('div')).filter((d) => {
      if (!isElementVisible(d)) return false;
      if (d.querySelector('p,div,article,section,ul,ol,table,blockquote,h1,h2,h3')) return false;
      return ((d.textContent || '').trim().length >= 28);
    });
    const candidates = raw.concat(leafDivs);

    // Sort in document order and deduplicate nested containers
    const unique = Array.from(new Set(candidates)).filter((el) => {
      if (!isElementVisible(el)) return false;
      const txt = (el.textContent || '').replace(/\s+/g, ' ').trim();
      if (txt.length < 3) return false;
      return true;
    });
    unique.sort((a, b) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));

    const filtered = unique.filter((el, idx) => {
      for (let j = idx + 1; j < unique.length; j++) {
        if (el.contains(unique[j])) return false;
      }
      return true;
    });

    return filtered.map((el) => {
      const map = buildElementWordMap(el);
      const sentences = splitIntoSentences(map.fullText);
      return { el, text: map.fullText.replace(/\s+/g, ' ').trim(), map, sentences };
    }).filter((b) => b.sentences.length > 0 && b.text.length > 1);
  }

  function findNextPageTarget() {
    const linkRel = document.querySelector('link[rel="next"][href]');
    if (linkRel && linkRel.href) {
      return { type: 'href', href: linkRel.href, label: 'Next Page' };
    }
    const aRel = document.querySelector('a[rel="next"][href]');
    if (aRel && isElementVisible(aRel)) {
      return { type: 'click', el: aRel, href: aRel.href, label: (aRel.innerText || 'Next Page').trim().slice(0, 28) };
    }

    const negRe = /\b(prev|previous|back|older|comment|reply|share|login|sign\s*in|skip\s*to)\b/i;
    const posRe = /\b(next\s*chapter|next\s*page|next\s*episode|next\s*part|continue\s*reading|next)\b|^(›|»|→|>>|>)$/i;
    let best = null;
    let bestScore = 0;

    const nodes = document.querySelectorAll('a[href], button');
    for (let i = 0; i < nodes.length; i++) {
      const el = nodes[i];
      if (el.closest('#__zen_overlay_host')) continue;
      const cs = window.getComputedStyle(el);
      if (!cs || cs.display === 'none' || cs.visibility === 'hidden') continue;
      if (el.disabled || el.getAttribute('aria-disabled') === 'true') continue;
      const r = el.getBoundingClientRect();
      if (r.width < 8 || r.height < 8) continue;

      const text = (el.innerText || el.textContent || '').replace(/\s+/g, ' ').trim();
      const aria = (el.getAttribute('aria-label') || '') + ' ' + (el.getAttribute('title') || '');
      const idCls = (el.id || '') + ' ' + (typeof el.className === 'string' ? el.className : '');
      const href = el.tagName === 'A' ? (el.getAttribute('href') || '') : '';
      if (el.tagName === 'A' && (!href || href === '#' || href.startsWith('javascript:void'))) continue;
      if (negRe.test(text + ' ' + aria)) continue;

      let score = 0;
      if (/\bnext\s*(chapter|episode|part|page)\b/i.test(text + ' ' + aria)) score += 10;
      else if (/^next(\s*[›»→>])?$/i.test(text) || /\bnext\b/i.test(aria)) score += 8;
      else if (posRe.test(text)) score += 6;
      if (/\bnext[-_]?(page|chap|chapter|btn|link)?\b/i.test(idCls)) score += 4;
      if (el.closest('nav[aria-label*="pag" i], .pagination, .pager, .nav-links, .chapter-nav')) score += 3;
      if (score > bestScore && text.length <= 45) {
        bestScore = score;
        best = { type: 'click', el, href: el.href || '', label: (text || aria || 'Next Page').trim().slice(0, 28) };
      }
    }
    return bestScore >= 6 ? best : null;
  }

  function highlightWordAtOffset(block, absCharIdx) {
    if (!block || !block.map || ra.prefs.mode === 'paragraph') {
      clearRaWordBox();
      return;
    }
    const words = block.map.words;
    if (!words.length) return;
    let chosen = null;
    for (let i = 0; i < words.length; i++) {
      const w = words[i];
      if (absCharIdx >= w.start && absCharIdx <= w.end) {
        chosen = w;
        break;
      }
      if (w.start > absCharIdx) {
        chosen = words[Math.max(0, i - 1)];
        break;
      }
    }
    if (!chosen) chosen = words[words.length - 1];
    const range = block.map.rangeForSpan(chosen.start, chosen.end);
    ra.currentWordRange = range;
    if (range) renderWordBoxFromRange(range);
  }

  function stopRaTimers() {
    if (ra.wordTimer) { clearTimeout(ra.wordTimer); ra.wordTimer = null; }
    if (ra.nextTimer) { clearInterval(ra.nextTimer); ra.nextTimer = null; }
    ra.nextCountdown = 0;
  }

  function getVoicesList() {
    try { return (window.speechSynthesis && window.speechSynthesis.getVoices()) || []; } catch (_) { return []; }
  }

  function findAvaMultilingualVoice(voices) {
    return (
      voices.find((v) => /ava/i.test(v.name) && /multilingual/i.test(v.name)) ||
      voices.find((v) => /ava/i.test(v.name) && /online|natural/i.test(v.name)) ||
      voices.find((v) => /ava/i.test(v.name)) ||
      voices.find((v) => /multilingual/i.test(v.name)) ||
      null
    );
  }

  function pickVoice() {
    const voices = getVoicesList();
    if (!voices.length) return null;
    const target = (ra.prefs.voiceName || '').trim();
    if (!target || target === '__ava_multilingual__') {
      const ava = findAvaMultilingualVoice(voices);
      if (ava) return ava;
    }
    if (target && target !== '__ava_multilingual__') {
      const low = target.toLowerCase();
      const exact = voices.find((v) => v.name === target);
      if (exact) return exact;
      const partial = voices.find((v) => v.name.toLowerCase().includes(low));
      if (partial) return partial;

      // Parse catalog IDs like "en-US-AndrewMultilingualNeural" or "hi-IN-SwaraNeural"
      const m = /^([a-z]{2}-[A-Z]{2})-([A-Za-z0-9]+?)(?:Neural)?$/i.exec(target);
      if (m) {
        const loc = m[1].toLowerCase();
        const langPrefix = loc.split('-')[0];
        const core = m[2].toLowerCase();
        const base = core.replace(/multilingual$/i, '');
        const byCoreOnline = voices.find((v) => v.name.toLowerCase().includes(core) && /online|natural/i.test(v.name));
        if (byCoreOnline) return byCoreOnline;
        const byCore = voices.find((v) => v.name.toLowerCase().includes(core));
        if (byCore) return byCore;
        if (base && base !== core) {
          const byBaseLoc = voices.find((v) => v.name.toLowerCase().includes(base) && (v.lang || '').toLowerCase().startsWith(loc));
          if (byBaseLoc) return byBaseLoc;
          const byBase = voices.find((v) => v.name.toLowerCase().includes(base));
          if (byBase) return byBase;
        }
        const byLocOnline = voices.find((v) => (v.lang || '').toLowerCase() === loc && /online|natural/i.test(v.name));
        if (byLocOnline) return byLocOnline;
        const byLoc = voices.find((v) => (v.lang || '').toLowerCase().startsWith(loc));
        if (byLoc) return byLoc;
        const byLang = voices.find((v) => (v.lang || '').toLowerCase().startsWith(langPrefix));
        if (byLang) return byLang;
      }
    }
    if (target) {
      const wantFemale = /ava|emma|aria|jenny|sonia|neerja|natasha|swara|sapna|nanami|katja|denise|elvira/i.test(target);
      const wantMale = /andrew|guy|ryan|prabhat/i.test(target);
      if (wantFemale) {
        const fem = voices.find((v) => /zira|hazel|susan|samantha|ava|aria|jenny|female/i.test(v.name));
        if (fem) return fem;
      } else if (wantMale) {
        const mal = voices.find((v) => /david|mark|george|ryan|guy|andrew|male/i.test(v.name));
        if (mal) return mal;
      }
    }
    return voices.find((v) => v.default) || voices.find((v) => /^en/i.test(v.lang)) || voices[0];
  }

  function applyParagraphHighlight(block) {
    clearRaHighlights();
    if (!block || !block.el) return;
    ensureRaDocStyle();
    if (ra.prefs.mode === 'both' || ra.prefs.mode === 'paragraph') {
      block.el.classList.add('statra-ra-para');
      ra.currentEl = block.el;
    }
    if (ra.prefs.autoScroll) {
      try {
        const r = block.el.getBoundingClientRect();
        const vh = window.innerHeight || 800;
        if (r.top < vh * 0.14 || r.bottom > vh * 0.78 || r.top > vh * 0.65) {
          block.el.scrollIntoView({ behavior: 'smooth', block: 'center', inline: 'nearest' });
        }
      } catch (_) {}
    }
  }

  function triggerNextPageNavigation() {
    const target = ra.nextTarget || findNextPageTarget();
    if (!target) {
      stopReadAloud();
      return;
    }
    const payload = JSON.stringify({
      ts: Date.now(),
      prefs: ra.prefs,
      fromUrl: location.href,
    });
    try { sessionStorage.setItem(RA_AUTONEXT_KEY, payload); } catch (_) {}
    ipc({ cmd: 'ra_autonext_arm', config: payload });

    const prevUrl = location.href;
    stopRaTimers();
    try { speechSynthesis.cancel(); } catch (_) {}
    clearRaHighlights();

    if (target.type === 'click' && target.el) {
      try { target.el.click(); } catch (_) {
        if (target.href) location.href = target.href;
      }
    } else if (target.href) {
      location.href = target.href;
    }

    // SPA fallback: if clicking Next changes URL/content without a full page reload
    let checks = 0;
    const spaPoll = setInterval(() => {
      checks++;
      if (location.href !== prevUrl) {
        clearInterval(spaPoll);
        setTimeout(() => {
          if (window.__STATRA_READ_ALOUD_AUTOSTART) window.__STATRA_READ_ALOUD_AUTOSTART(payload);
        }, 700);
      } else if (checks >= 16) {
        clearInterval(spaPoll);
      }
    }, 250);
  }

  function startAutoNextCountdown() {
    ra.nextTarget = findNextPageTarget();
    if (!ra.prefs.autoNext || !ra.nextTarget) {
      stopReadAloud();
      return;
    }
    stopRaTimers();
    ra.nextCountdown = 3;
    renderRaBar();
    ra.nextTimer = setInterval(() => {
      ra.nextCountdown -= 1;
      if (ra.nextCountdown <= 0) {
        clearInterval(ra.nextTimer);
        ra.nextTimer = null;
        triggerNextPageNavigation();
      } else {
        renderRaBar();
      }
    }, 1000);
  }

  function scheduleWordFallback(block, sentObj, gen) {
    if (ra.prefs.mode === 'paragraph') return;
    const startOff = sentObj.offset;
    const endOff = startOff + sentObj.text.length;
    const sentWords = block.map.words.filter((w) => w.end > startOff && w.start < endOff);
    if (!sentWords.length) return;
    let wi = 0;
    const step = () => {
      if (!ra.active || ra.paused || ra.gen !== gen || ra.boundarySeen) return;
      if (wi >= sentWords.length) return;
      const w = sentWords[wi];
      highlightWordAtOffset(block, w.start);
      wi += 1;
      const ms = Math.max(120, Math.round((w.text.length * 52 + 120) / Math.max(0.5, ra.prefs.rate)));
      ra.wordTimer = setTimeout(step, ms);
    };
    ra.wordTimer = setTimeout(step, 80);
  }

  function speakCurrentSentence() {
    stopRaTimers();
    if (!ra.active) return;
    if (ra.blockIdx >= ra.blocks.length) {
      startAutoNextCountdown();
      return;
    }
    const block = ra.blocks[ra.blockIdx];
    if (!block || !block.sentences.length) {
      ra.blockIdx += 1;
      ra.sentIdx = 0;
      speakCurrentSentence();
      return;
    }
    if (ra.sentIdx >= block.sentences.length) {
      ra.blockIdx += 1;
      ra.sentIdx = 0;
      speakCurrentSentence();
      return;
    }

    const sentObj = block.sentences[ra.sentIdx];
    ra.currentSentOffset = sentObj.offset;
    ra.boundarySeen = false;
    ra.gen += 1;
    const myGen = ra.gen;

    applyParagraphHighlight(block);
    if (ra.prefs.mode !== 'paragraph') {
      highlightWordAtOffset(block, sentObj.offset);
    }

    try { speechSynthesis.cancel(); } catch (_) {}
    if (ra.audioEl) {
      try { ra.audioEl.pause(); ra.audioEl.src = ''; } catch (_) {}
      ra.audioEl = null;
    }
    ra.paused = false;

    const advanceNext = () => {
      if (!ra.active || ra.paused || ra.gen !== myGen) return;
      if (ra.wordTimer) { clearTimeout(ra.wordTimer); ra.wordTimer = null; }
      ra.sentIdx += 1;
      if (ra.sentIdx >= block.sentences.length) {
        ra.blockIdx += 1;
        ra.sentIdx = 0;
      }
      speakCurrentSentence();
    };

    const speakWebSpeechFallback = () => {
      if (!ra.active || ra.gen !== myGen) return;
      const u = new SpeechSynthesisUtterance(sentObj.text);
      const v = pickVoice();
      if (v) u.voice = v;
      u.rate = Math.max(0.5, Math.min(3.0, Number(ra.prefs.rate) || 1.0));
      u.volume = Math.max(0, Math.min(1, Number(ra.prefs.volume) ?? 1.0));
      ra.utterance = u;
      u.onboundary = (e) => {
        if (!ra.active || ra.gen !== myGen) return;
        if (e.name === 'word' || typeof e.charIndex === 'number') {
          ra.boundarySeen = true;
          if (ra.wordTimer) { clearTimeout(ra.wordTimer); ra.wordTimer = null; }
          highlightWordAtOffset(block, sentObj.offset + (e.charIndex || 0));
        }
      };
      u.onend = advanceNext;
      u.onerror = (e) => {
        if (!ra.active || ra.gen !== myGen) return;
        if (e && (e.error === 'interrupted' || e.error === 'canceled')) return;
        setTimeout(() => { if (ra.active && ra.gen === myGen) advanceNext(); }, 150);
      };
      try {
        speechSynthesis.speak(u);
        scheduleWordFallback(block, sentObj, myGen);
      } catch (_) {
        stopReadAloud();
      }
    };

    renderRaBar();

    // First try genuine downloaded Statra Neural voice via Rust edge-tts -> HTML5 Audio
    const rateNum = Math.max(0.5, Math.min(3.0, Number(ra.prefs.rate) || 1.0));
    const pct = Math.round((rateNum - 1.0) * 100);
    const rateStr = (pct >= 0 ? '+' : '') + pct + '%';
    const voiceReq = (ra.prefs.voiceName && ra.prefs.voiceName !== '__ava_multilingual__')
      ? ra.prefs.voiceName
      : 'en-US-AvaMultilingualNeural';

    ra.pendingNeural = {
      reqId: myGen,
      onReady: (dataUrl) => {
        if (!ra.active || ra.gen !== myGen) return;
        if (!dataUrl) {
          speakWebSpeechFallback();
          return;
        }
        try {
          const aud = new Audio(dataUrl);
          aud.volume = Math.max(0, Math.min(1, Number(ra.prefs.volume) ?? 1.0));
          ra.audioEl = aud;
          aud.onended = advanceNext;
          aud.onerror = () => speakWebSpeechFallback();
          aud.play().then(() => {
            scheduleWordFallback(block, sentObj, myGen);
          }).catch(() => speakWebSpeechFallback());
        } catch (_) {
          speakWebSpeechFallback();
        }
      },
    };
    ipc({ cmd: 'synthesize_ra_chunk', req_id: myGen, text: sentObj.text, voice: voiceReq, rate: rateStr });
  }

  window.__STATRA_RA_AUDIO_READY = function (reqId, dataUrl) {
    if (ra.pendingNeural && ra.pendingNeural.reqId === reqId) {
      const fn = ra.pendingNeural.onReady;
      ra.pendingNeural = null;
      fn(dataUrl);
    }
  };

  function stopReadAloud() {
    ra.active = false;
    ra.paused = false;
    ra.gen += 1;
    ra.pendingNeural = null;
    stopRaTimers();
    if (ra.audioEl) {
      try { ra.audioEl.pause(); ra.audioEl.src = ''; } catch (_) {}
      ra.audioEl = null;
    }
    try { speechSynthesis.cancel(); } catch (_) {}
    try { sessionStorage.removeItem(RA_AUTONEXT_KEY); } catch (_) {}
    ipc({ cmd: 'ra_autonext_arm', config: '' });
    ipc({ cmd: 'ra_state_changed', active: false });
    clearRaHighlights();
    clearOverlay('tts-bar');
  }

  function toggleRaPause() {
    if (!ra.active) return;
    if (ra.nextTimer) {
      stopRaTimers();
      ra.paused = true;
      renderRaBar();
      return;
    }
    if (ra.paused) {
      ra.paused = false;
      try {
        if (ra.audioEl && ra.audioEl.paused && ra.audioEl.src) {
          ra.audioEl.play().catch(() => speakCurrentSentence());
        } else if (speechSynthesis.paused) {
          speechSynthesis.resume();
        } else {
          speakCurrentSentence();
        }
      } catch (_) { speakCurrentSentence(); }
    } else {
      ra.paused = true;
      if (ra.wordTimer) { clearTimeout(ra.wordTimer); ra.wordTimer = null; }
      if (ra.audioEl) {
        try { ra.audioEl.pause(); } catch (_) {}
      }
      try { speechSynthesis.pause(); } catch (_) {}
    }
    renderRaBar();
  }

  function renderRaBar() {
    clearOverlay('tts-bar');
    if (!ra.active) return;
    const sh = ensureShadow();
    const bar = document.createElement('div');
    bar.className = 'tts-bar';

    const mkBtn = (cls, title, txt, fn) => {
      const b = document.createElement('button');
      b.className = cls;
      b.title = title;
      b.textContent = txt;
      b.onclick = fn;
      return b;
    };

    const block = ra.blocks[ra.blockIdx] || null;
    const sent = block && block.sentences[ra.sentIdx] ? block.sentences[ra.sentIdx].text : '';

    // Row 1: Primary Transport + Live Text + Expand/Stop
    const row1 = document.createElement('div');
    row1.className = 'tts-row';

    row1.appendChild(mkBtn('tts-btn', 'Previous Paragraph', '⏮', () => {
      ra.blockIdx = Math.max(0, ra.blockIdx - 1);
      ra.sentIdx = 0;
      speakCurrentSentence();
    }));
    row1.appendChild(mkBtn('tts-btn', 'Previous Sentence', '⏪', () => {
      if (ra.sentIdx > 0) ra.sentIdx -= 1;
      else if (ra.blockIdx > 0) {
        ra.blockIdx -= 1;
        ra.sentIdx = Math.max(0, (ra.blocks[ra.blockIdx]?.sentences.length || 1) - 1);
      }
      speakCurrentSentence();
    }));
    row1.appendChild(mkBtn('tts-btn primary', ra.paused ? 'Resume' : 'Pause', ra.paused ? '▶' : '⏸', toggleRaPause));
    row1.appendChild(mkBtn('tts-btn', 'Next Sentence', '⏩', () => {
      if (block && ra.sentIdx + 1 < block.sentences.length) ra.sentIdx += 1;
      else if (ra.blockIdx + 1 < ra.blocks.length) { ra.blockIdx += 1; ra.sentIdx = 0; }
      speakCurrentSentence();
    }));
    row1.appendChild(mkBtn('tts-btn', 'Next Paragraph', '⏭', () => {
      if (ra.blockIdx + 1 < ra.blocks.length) {
        ra.blockIdx += 1;
        ra.sentIdx = 0;
        speakCurrentSentence();
      } else if (ra.nextTarget) {
        triggerNextPageNavigation();
      }
    }));

    const meta = document.createElement('div');
    meta.className = 'tts-meta';
    const snip = document.createElement('div');
    snip.className = 'tts-snippet';
    snip.textContent = ra.nextCountdown > 0
      ? ('Auto-Next: opening "' + ((ra.nextTarget && ra.nextTarget.label) || 'Next Page') + '" in ' + ra.nextCountdown + 's...')
      : (sent || (block && block.text) || 'Ready to read');
    const sub = document.createElement('div');
    sub.className = 'tts-sub';
    const s1 = document.createElement('span');
    s1.textContent = 'Para ' + Math.min(ra.blockIdx + 1, ra.blocks.length) + ' / ' + Math.max(1, ra.blocks.length);
    const s2 = document.createElement('span');
    s2.textContent = ra.nextCountdown > 0 ? 'Auto-Next...' : (ra.paused ? 'Paused' : 'Reading');
    const s3 = document.createElement('span');
    s3.textContent = 'Ctrl+Shift+U';
    sub.appendChild(s1); sub.appendChild(s2); sub.appendChild(s3);
    meta.appendChild(snip); meta.appendChild(sub);
    row1.appendChild(meta);

    if (ra.nextCountdown > 0) {
      const cancelBtn = document.createElement('button');
      cancelBtn.className = 'tts-pill warn';
      cancelBtn.textContent = 'Cancel Next';
      cancelBtn.onclick = () => { stopRaTimers(); ra.paused = true; renderRaBar(); };
      row1.appendChild(cancelBtn);
    }

    row1.appendChild(mkBtn('tts-btn', ra.prefs.expanded ? 'Hide Controls' : 'Show All Controls', ra.prefs.expanded ? '▾' : '▴', () => {
      ra.prefs.expanded = !ra.prefs.expanded;
      saveRaPrefs(ra.prefs);
      renderRaBar();
    }));
    row1.appendChild(mkBtn('tts-btn danger', 'Stop & Close (Ctrl+Shift+U)', '✕', stopReadAloud));
    bar.appendChild(row1);

    // Clickable Progress Bar
    const progWrap = document.createElement('div');
    progWrap.className = 'tts-prog-wrap';
    progWrap.title = 'Click to jump to any paragraph';
    const progFill = document.createElement('div');
    progFill.className = 'tts-prog-fill';
    const pct = ra.blocks.length > 0 ? Math.min(100, Math.round(((ra.blockIdx + 1) / ra.blocks.length) * 100)) : 0;
    progFill.style.width = pct + '%';
    progWrap.appendChild(progFill);
    progWrap.onclick = (ev) => {
      const rect = progWrap.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (ev.clientX - rect.left) / Math.max(1, rect.width)));
      ra.blockIdx = Math.min(ra.blocks.length - 1, Math.floor(ratio * ra.blocks.length));
      ra.sentIdx = 0;
      speakCurrentSentence();
    };
    bar.appendChild(progWrap);

    // Row 2: All Controls (Highlight Mode, Auto-Scroll, Auto-Next, Speed, Voice, Volume)
    if (ra.prefs.expanded) {
      const row2 = document.createElement('div');
      row2.className = 'tts-controls-row';

      // Highlight mode cycle: both -> paragraph -> word
      const modeLabels = { both: '✨ Para + Word', paragraph: '¶ Paragraph', word: 'Aa Word' };
      const modeBtn = document.createElement('button');
      modeBtn.className = 'tts-pill on';
      modeBtn.title = 'Switch highlight mode: Paragraph + Word, Paragraph only, or Word-to-Word';
      modeBtn.textContent = modeLabels[ra.prefs.mode] || modeLabels.both;
      modeBtn.onclick = () => {
        const order = ['both', 'paragraph', 'word'];
        ra.prefs.mode = order[(order.indexOf(ra.prefs.mode) + 1) % order.length];
        saveRaPrefs(ra.prefs);
        if (ra.blocks[ra.blockIdx]) applyParagraphHighlight(ra.blocks[ra.blockIdx]);
        if (ra.prefs.mode === 'paragraph') clearRaWordBox();
        renderRaBar();
      };
      row2.appendChild(modeBtn);

      // Auto-Scroll toggle
      const scrollBtn = document.createElement('button');
      scrollBtn.className = 'tts-pill' + (ra.prefs.autoScroll ? ' on' : '');
      scrollBtn.title = 'Automatically scroll page as Read Aloud progresses';
      scrollBtn.textContent = ra.prefs.autoScroll ? '⇅ Auto-Scroll: ON' : '⇅ Auto-Scroll: OFF';
      scrollBtn.onclick = () => {
        ra.prefs.autoScroll = !ra.prefs.autoScroll;
        saveRaPrefs(ra.prefs);
        renderRaBar();
      };
      row2.appendChild(scrollBtn);

      // Auto-Next Page toggle
      const nextBtn = document.createElement('button');
      nextBtn.className = 'tts-pill' + (ra.prefs.autoNext ? ' on' : '');
      nextBtn.title = ra.nextTarget
        ? ('Auto-advance to "' + ra.nextTarget.label + '" when page ends')
        : 'Automatically go to next page/chapter if one exists';
      nextBtn.textContent = ra.prefs.autoNext ? '⏭ Auto-Next: ON' : '⏭ Auto-Next: OFF';
      nextBtn.onclick = () => {
        ra.prefs.autoNext = !ra.prefs.autoNext;
        saveRaPrefs(ra.prefs);
        renderRaBar();
      };
      row2.appendChild(nextBtn);

      if (ra.nextTarget) {
        const jumpNext = document.createElement('button');
        jumpNext.className = 'tts-pill';
        jumpNext.title = 'Jump to ' + ra.nextTarget.label + ' and keep reading';
        jumpNext.textContent = 'Next Page ➔';
        jumpNext.onclick = triggerNextPageNavigation;
        row2.appendChild(jumpNext);
      }

      // Speed control
      const spd = document.createElement('div');
      spd.className = 'tts-spd';
      const sm = document.createElement('button'); sm.textContent = '−'; sm.title = 'Slower';
      const sv = document.createElement('span'); sv.textContent = Number(ra.prefs.rate || 1).toFixed(2).replace(/\.00$/, '.0') + 'x';
      const sp = document.createElement('button'); sp.textContent = '+'; sp.title = 'Faster';
      const setRate = (delta) => {
        ra.prefs.rate = Math.round(Math.max(0.5, Math.min(3.0, (Number(ra.prefs.rate) || 1.0) + delta)) * 100) / 100;
        saveRaPrefs(ra.prefs);
        if (ra.active && !ra.paused) speakCurrentSentence();
        else renderRaBar();
      };
      sm.onclick = () => setRate(-0.15);
      sp.onclick = () => setRate(0.15);
      spd.appendChild(sm); spd.appendChild(sv); spd.appendChild(sp);
      row2.appendChild(spd);

      // Voice selector
      const sel = document.createElement('select');
      sel.className = 'tts-sel';
      sel.title = 'Select Read Aloud Voice';
      const voices = getVoicesList();
      const avaOpt = document.createElement('option');
      avaOpt.value = '__ava_multilingual__';
      avaOpt.textContent = '🌟 Ava Multilingual (Auto Multi-Lang)';
      if (!ra.prefs.voiceName || ra.prefs.voiceName === '__ava_multilingual__') avaOpt.selected = true;
      sel.appendChild(avaOpt);
      const sortedVoices = voices.slice().sort((a, b) => {
        const am = /ava|multilingual|natural|online/i.test(a.name) ? 0 : 1;
        const bm = /ava|multilingual|natural|online/i.test(b.name) ? 0 : 1;
        return am - bm;
      });
      sortedVoices.slice(0, 75).forEach((v) => {
        const o = document.createElement('option');
        o.value = v.name;
        o.textContent = v.name.replace(/Microsoft |Google /g, '') + ' (' + v.lang + ')';
        if (v.name === ra.prefs.voiceName) o.selected = true;
        sel.appendChild(o);
      });
      sel.onchange = () => {
        ra.prefs.voiceName = sel.value;
        saveRaPrefs(ra.prefs);
        if (ra.active && !ra.paused) speakCurrentSentence();
      };
      row2.appendChild(sel);

      // Volume slider
      const volWrap = document.createElement('label');
      volWrap.className = 'tts-vol';
      volWrap.title = 'Volume';
      const vIc = document.createElement('span'); vIc.textContent = '🔊';
      const vIn = document.createElement('input');
      vIn.type = 'range'; vIn.min = '0'; vIn.max = '1'; vIn.step = '0.05';
      vIn.value = String(ra.prefs.volume ?? 1);
      vIn.oninput = () => {
        ra.prefs.volume = parseFloat(vIn.value);
        saveRaPrefs(ra.prefs);
      };
      volWrap.appendChild(vIc); volWrap.appendChild(vIn);
      row2.appendChild(volWrap);

      bar.appendChild(row2);
    }

    sh.appendChild(bar);
  }

  function startReadAloud(opts) {
    bindRaScrollSync();
    if (opts && typeof opts.rate === 'number' && !localStorage.getItem(RA_PREFS_KEY)) {
      ra.prefs.rate = Math.max(0.5, Math.min(3.0, opts.rate));
    }
    if (opts && typeof opts.voice === 'string' && opts.voice.trim()) {
      ra.prefs.voiceName = opts.voice.trim();
    }
    if (opts && opts.prefs) {
      ra.prefs = Object.assign(ra.prefs, opts.prefs);
    }
    ra.blocks = collectReadableBlocks();
    if (!ra.blocks.length) {
      if (window.__ZEN_SHOW_TOAST) window.__ZEN_SHOW_TOAST('Read Aloud', 'No readable paragraphs found on this page.');
      return;
    }
    ra.nextTarget = findNextPageTarget();
    ra.blockIdx = 0;
    ra.sentIdx = 0;

    // If started from a specific element or current text selection, jump right to that paragraph
    const startEl = (opts && opts.startEl) || null;
    if (startEl) {
      const idx = ra.blocks.findIndex((b) => b.el === startEl || b.el.contains(startEl) || startEl.contains(b.el));
      if (idx >= 0) ra.blockIdx = idx;
    } else {
      try {
        const sel = window.getSelection();
        if (sel && sel.rangeCount > 0 && !sel.isCollapsed) {
          const anchor = sel.anchorNode && (sel.anchorNode.nodeType === 1 ? sel.anchorNode : sel.anchorNode.parentElement);
          if (anchor) {
            const idx = ra.blocks.findIndex((b) => b.el === anchor || b.el.contains(anchor));
            if (idx >= 0) ra.blockIdx = idx;
          }
        }
      } catch (_) {}
    }

    ra.active = true;
    ra.paused = false;
    ipc({ cmd: 'ra_state_changed', active: true });
    speakCurrentSentence();
  }

  window.__STATRA_READ_ALOUD_TOGGLE = function (opts) {
    if (ra.active) {
      stopReadAloud();
    } else {
      startReadAloud(opts || {});
    }
  };

  window.__STATRA_READ_ALOUD_AUTOSTART = function (rawCfg) {
    try {
      const data = typeof rawCfg === 'string' ? JSON.parse(rawCfg) : rawCfg;
      if (!data || (Date.now() - (data.ts || 0)) > 25000) return;
      try { sessionStorage.removeItem(RA_AUTONEXT_KEY); } catch (_) {}
      if (!ra.active) startReadAloud({ prefs: data.prefs || {} });
    } catch (_) {}
  };

  // Auto-resume on same-origin page load when Auto-Next was armed
  (function checkPendingAutoNext() {
    try {
      const raw = sessionStorage.getItem(RA_AUTONEXT_KEY);
      if (!raw) return;
      const data = JSON.parse(raw);
      if (!data || (Date.now() - (data.ts || 0)) > 25000) {
        sessionStorage.removeItem(RA_AUTONEXT_KEY);
        return;
      }
      if (data.fromUrl && data.fromUrl === location.href) return;
      sessionStorage.removeItem(RA_AUTONEXT_KEY);
      const go = () => setTimeout(() => { if (!ra.active) startReadAloud({ prefs: data.prefs || {} }); }, 650);
      if (document.readyState === 'complete' || document.readyState === 'interactive') go();
      else window.addEventListener('DOMContentLoaded', go, { once: true });
    } catch (_) {}
  })();

  if (window.speechSynthesis && typeof window.speechSynthesis.addEventListener === 'function') {
    window.speechSynthesis.addEventListener('voiceschanged', () => {
      if (ra.active) renderRaBar();
    });
  }

  // Legacy Edge TTS / fallback hooks kept compatible
  function renderTtsBar(st) {
    if (ra.active) return;
    clearOverlay('tts-bar');
    if (!st || !st.active) return;
    const sh = ensureShadow();
    const bar = document.createElement('div');
    bar.className = 'tts-bar';
    const row = document.createElement('div');
    row.className = 'tts-row';

    const mkBtn = (cls, title, txt, fn) => {
      const b = document.createElement('button');
      b.className = cls;
      b.title = title;
      b.textContent = txt;
      b.onclick = fn;
      return b;
    };

    row.appendChild(mkBtn('tts-btn', 'Previous sentence', '⏮', () => {
      if (wsActive) { wsIdx = Math.max(0, wsIdx - 1); wsSpeakCurrent(); }
      else ipc({ cmd: 'tts_prev' });
    }));
    row.appendChild(mkBtn('tts-btn primary', st.paused ? 'Resume' : 'Pause', st.paused ? '▶' : '⏸', () => {
      if (wsActive) {
        if (wsPaused) { wsPaused = false; speechSynthesis.resume(); }
        else { wsPaused = true; speechSynthesis.pause(); }
        renderTtsBar({ active: true, paused: wsPaused, index: wsIdx, total: wsChunks.length, text: wsChunks[wsIdx] || '', voice: 'Web Speech' });
      } else {
        ipc({ cmd: 'tts_pause' });
      }
    }));
    row.appendChild(mkBtn('tts-btn', 'Next sentence', '⏭', () => {
      if (wsActive) { wsIdx = Math.min(wsChunks.length - 1, wsIdx + 1); wsSpeakCurrent(); }
      else ipc({ cmd: 'tts_next' });
    }));

    const meta = document.createElement('div');
    meta.className = 'tts-meta';
    const snip = document.createElement('div');
    snip.className = 'tts-snippet';
    snip.textContent = st.text || '';
    const sub = document.createElement('div');
    sub.className = 'tts-sub';
    const s1 = document.createElement('span'); s1.textContent = '🔊 ' + (st.voice || 'Statra TTS');
    const s2 = document.createElement('span'); s2.textContent = 'Sentence ' + ((st.index || 0) + 1) + ' / ' + (st.total || 1);
    const s3 = document.createElement('span'); s3.textContent = st.paused ? 'Paused' : 'Reading...';
    sub.appendChild(s1); sub.appendChild(s2); sub.appendChild(s3);
    meta.appendChild(snip); meta.appendChild(sub);
    row.appendChild(meta);

    row.appendChild(mkBtn('tts-btn danger', 'Stop Read Aloud', '⏹', () => {
      if (wsActive) { wsActive = false; wsPaused = false; speechSynthesis.cancel(); clearOverlay('tts-bar'); }
      else ipc({ cmd: 'tts_stop' });
    }));

    bar.appendChild(row);
    sh.appendChild(bar);
  }

  function wsSpeakCurrent() {
    if (!wsActive || wsIdx >= wsChunks.length) {
      wsActive = false;
      clearOverlay('tts-bar');
      return;
    }
    try {
      speechSynthesis.cancel();
      wsPaused = false;
      const u = new SpeechSynthesisUtterance(wsChunks[wsIdx]);
      u.onend = () => {
        if (wsActive && !wsPaused) {
          wsIdx += 1;
          wsSpeakCurrent();
        }
      };
      renderTtsBar({
        active: true,
        paused: false,
        index: wsIdx,
        total: wsChunks.length,
        text: wsChunks[wsIdx],
        voice: 'Web Speech (Built-in)',
      });
      speechSynthesis.speak(u);
    } catch (_) {
      clearOverlay('tts-bar');
    }
  }

  window.__ZEN_TTS_STATE = function (st) {
    wsActive = false;
    try { speechSynthesis.cancel(); } catch (_) {}
    renderTtsBar(st);
  };

  window.__ZEN_SPEAK_FALLBACK = function (text) {
    try {
      if (!window.speechSynthesis || !text) return;
      window.speechSynthesis.cancel();
      const u = new SpeechSynthesisUtterance(String(text));
      window.speechSynthesis.speak(u);
    } catch (_) {}
  };
  window.__ZEN_TTS_FALLBACK_START = function (chunks, idx) {
    wsChunks = chunks || [];
    wsIdx = idx || 0;
    wsActive = wsChunks.length > 0;
    wsSpeakCurrent();
  };

  // 5. Minimalistic Extensions & Site Control Popover (Trusted-Types-safe DOM builder)
  window.__ZEN_OPEN_EXT_PANEL = function (data) {
    const sh = ensureShadow();
    if (sh.querySelector('.ext-wrap')) {
      clearOverlay('ext-wrap');
      return;
    }
    clearOverlay('ctx');
    clearOverlay('app-menu');
    const p = document.createElement('div');
    p.className = 'ext-wrap';
    p.style.cssText = 'position:fixed;top:12px;right:14px;width:264px;background:rgba(17,18,24,0.97);backdrop-filter:blur(18px);border:1px solid rgba(255,255,255,0.11);border-radius:14px;padding:12px;display:flex;flex-direction:column;gap:10px;pointer-events:auto;box-shadow:0 20px 56px rgba(0,0,0,0.72);color:#e5e7eb;font-size:12.5px;z-index:2147483647;';
    const exts = (data && data.extensions) || [];
    const perms = (data && data.permissions) || {};
    const shield = (data && data.shield) || {};
    const hostName = (data && data.host) || location.hostname || 'this page';

    const head = document.createElement('div');
    head.style.cssText = 'display:flex;align-items:center;justify-content:space-between;gap:8px;padding-bottom:8px;border-bottom:1px solid rgba(255,255,255,0.07);';
    const hName = document.createElement('span');
    hName.style.cssText = 'font-weight:600;color:#f9fafb;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:12.5px;';
    hName.textContent = hostName;
    const sec = document.createElement('span');
    sec.style.cssText = 'font-size:10.5px;padding:2px 7px;border-radius:99px;background:rgba(255,255,255,0.06);color:' + ((data && data.secure) ? '#86efac' : '#fca5a5') + ';flex-shrink:0;';
    sec.textContent = (data && data.secure) ? 'Secure' : 'Not Secure';
    head.appendChild(hName);
    head.appendChild(sec);
    p.appendChild(head);

    const extHead = document.createElement('div');
    extHead.style.cssText = 'display:flex;align-items:center;justify-content:space-between;';
    const extLbl = document.createElement('span');
    extLbl.style.cssText = 'font-size:11px;font-weight:600;letter-spacing:0.04em;text-transform:uppercase;color:#9ca3af;';
    extLbl.textContent = 'Extensions';
    p.style.width = '348px';
    p.style.maxHeight = '80vh';
    p.style.overflowY = 'auto';
    p.style.padding = '14px';
    p.style.borderRadius = '16px';
    p.style.background = 'linear-gradient(180deg, rgba(22,23,34,0.98) 0%, rgba(15,16,23,0.98) 100%)';
    p.style.border = '1px solid rgba(167,139,250,0.22)';
    p.style.boxShadow = '0 24px 64px rgba(0,0,0,0.78), 0 0 0 1px rgba(255,255,255,0.04) inset';
    p.style.gap = '10px';

    const mkSwitch = (checked, onToggle) => {
      let state = !!checked;
      const track = document.createElement('button');
      track.type = 'button';
      track.style.cssText = 'position:relative;width:36px;height:20px;border-radius:999px;border:none;cursor:pointer;flex-shrink:0;transition:background .18s ease;padding:0;';
      const knob = document.createElement('span');
      knob.style.cssText = 'position:absolute;top:2px;left:2px;width:16px;height:16px;border-radius:50%;background:#fff;box-shadow:0 1px 4px rgba(0,0,0,0.45);transition:transform .18s ease;';
      track.appendChild(knob);
      const paint = () => {
        track.style.background = state ? 'linear-gradient(135deg,#7c5cff,#34d399)' : 'rgba(255,255,255,0.14)';
        knob.style.transform = state ? 'translateX(16px)' : 'translateX(0)';
      };
      paint();
      track.onclick = (ev) => {
        ev.stopPropagation();
        state = !state;
        paint();
        onToggle(state);
      };
      return track;
    };

    const extAdd = document.createElement('button');
    extAdd.type = 'button';
    extAdd.style.cssText = 'background:rgba(124,92,255,0.16);border:1px solid rgba(167,139,250,0.32);color:#ddd6fe;font-size:11px;font-weight:600;cursor:pointer;padding:4px 9px;border-radius:999px;';
    extAdd.textContent = '+ Manage';
    extAdd.onclick = () => { ipc({ cmd: 'open_settings', section: 'ai_ext' }); p.remove(); };
    extHead.appendChild(extLbl);
    extHead.appendChild(extAdd);
    p.appendChild(extHead);

    const extBox = document.createElement('div');
    extBox.style.cssText = 'display:flex;flex-direction:column;gap:7px;';
    if (exts.length === 0) {
      const empty = document.createElement('button');
      empty.type = 'button';
      empty.style.cssText = 'width:100%;text-align:left;padding:11px 12px;border-radius:12px;border:1px dashed rgba(255,255,255,0.14);background:rgba(255,255,255,0.03);color:#9ca3af;font-size:12px;cursor:pointer;display:flex;align-items:center;justify-content:space-between;';
      const et = document.createElement('span'); et.textContent = 'No extensions installed yet';
      const ea = document.createElement('span'); ea.style.color = '#c4b5fd'; ea.style.fontWeight = '600'; ea.textContent = 'Browse Stores →';
      empty.appendChild(et); empty.appendChild(ea);
      empty.onclick = () => { ipc({ cmd: 'open_settings', section: 'ai_ext' }); p.remove(); };
      extBox.appendChild(empty);
    } else {
      exts.forEach((e) => {
        const card = document.createElement('div');
        card.style.cssText = 'display:flex;align-items:center;gap:10px;padding:9px 10px;border-radius:12px;background:rgba(255,255,255,0.045);border:1px solid rgba(255,255,255,0.07);transition:background .15s,border-color .15s;';
        card.onmouseenter = () => { card.style.background = 'rgba(255,255,255,0.08)'; card.style.borderColor = 'rgba(167,139,250,0.28)'; };
        card.onmouseleave = () => { card.style.background = 'rgba(255,255,255,0.045)'; card.style.borderColor = 'rgba(255,255,255,0.07)'; };

        const icWrap = document.createElement('div');
        icWrap.style.cssText = 'width:32px;height:32px;border-radius:9px;flex-shrink:0;display:flex;align-items:center;justify-content:center;overflow:hidden;background:linear-gradient(135deg,rgba(124,92,255,0.32),rgba(56,189,248,0.26));border:1px solid rgba(255,255,255,0.12);';
        if (e.icon_data && e.icon_data.startsWith('data:image')) {
          const img = document.createElement('img');
          img.src = e.icon_data;
          img.style.cssText = 'width:24px;height:24px;object-fit:contain;border-radius:5px;';
          icWrap.appendChild(img);
        } else if (e.id === 'ext-statra-origin') {
          icWrap.style.background = 'linear-gradient(135deg,#7c5cff,#38bdf8)';
          icWrap.textContent = '🛡';
          icWrap.style.fontSize = '16px';
        } else {
          const init = document.createElement('span');
          init.style.cssText = 'font-weight:700;font-size:13px;color:#fff;';
          init.textContent = ((e.name || 'E').trim()[0] || 'E').toUpperCase();
          icWrap.appendChild(init);
        }

        const mid = document.createElement('div');
        mid.style.cssText = 'flex:1;min-width:0;display:flex;flex-direction:column;gap:2px;cursor:pointer;';
        const nm = document.createElement('div');
        nm.style.cssText = 'font-weight:600;color:#f9fafb;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-size:12.5px;';
        nm.textContent = e.name || 'Extension';
        const meta = document.createElement('div');
        meta.style.cssText = 'font-size:10.5px;color:#9ca3af;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;';
        meta.textContent = (e.source || 'WebExtension') + (e.version ? ' · v' + e.version : '');
        mid.appendChild(nm); mid.appendChild(meta);
        mid.title = e.id === 'ext-statra-origin' ? 'Open Shields Settings' : 'Open Extension Tab';
        mid.onclick = () => { ipc({ cmd: 'open_extension_popup', id: e.id, open_in_tab: false }); p.remove(); };

        const acts = document.createElement('div');
        acts.style.cssText = 'display:flex;align-items:center;gap:5px;flex-shrink:0;';

        const openBtn = document.createElement('button');
        openBtn.type = 'button';
        openBtn.title = e.id === 'ext-statra-origin' ? 'Open Shields Settings' : 'Open Extension Options / Website';
        openBtn.style.cssText = 'width:24px;height:24px;border-radius:7px;border:1px solid rgba(255,255,255,0.1);background:rgba(255,255,255,0.06);color:#e5e7eb;font-size:12px;cursor:pointer;display:inline-flex;align-items:center;justify-content:center;';
        openBtn.textContent = '↗';
        openBtn.onclick = (ev) => { ev.stopPropagation(); ipc({ cmd: 'open_extension_popup', id: e.id, open_in_tab: true }); p.remove(); };
        acts.appendChild(openBtn);

        const sw = mkSwitch(e.enabled, (nextOn) => {
          ipc({ cmd: 'toggle_extension', id: e.id });
          card.style.opacity = nextOn ? '1' : '0.68';
        });
        card.style.opacity = e.enabled ? '1' : '0.68';
        acts.appendChild(sw);

        if (e.id !== 'ext-statra-origin') {
          const delBtn = document.createElement('button');
          delBtn.type = 'button';
          delBtn.title = 'Remove Extension';
          delBtn.style.cssText = 'width:24px;height:24px;border-radius:7px;border:1px solid rgba(248,113,113,0.22);background:rgba(248,113,113,0.1);color:#fca5a5;font-size:12px;cursor:pointer;display:inline-flex;align-items:center;justify-content:center;';
          delBtn.textContent = '×';
          delBtn.onclick = (ev) => {
            ev.stopPropagation();
            ipc({ cmd: 'remove_extension', id: e.id });
            card.remove();
          };
          acts.appendChild(delBtn);
        }

        card.appendChild(icWrap);
        card.appendChild(mid);
        card.appendChild(acts);
        extBox.appendChild(card);
      });
    }
    p.appendChild(extBox);

    const ctrlLbl = document.createElement('div');
    ctrlLbl.style.cssText = 'font-size:11px;font-weight:700;letter-spacing:0.06em;text-transform:uppercase;color:#9ca3af;padding-top:6px;border-top:1px solid rgba(255,255,255,0.08);';
    ctrlLbl.textContent = 'Site Controls';
    p.appendChild(ctrlLbl);

    let siteShieldOn = !!(shield.enabled && !(data && data.adblock_paused_globally));
    let globalPaused = Boolean(data && data.adblock_paused_globally);
    let ytShortsBlocked = data && typeof data.block_yt_shorts === 'boolean' ? data.block_yt_shorts : true;

    const mkCtrlRow = (labelText, subText, checked, onChange) => {
      const r = document.createElement('div');
      r.style.cssText = 'display:flex;align-items:center;justify-content:space-between;gap:8px;padding:8px 10px;border-radius:10px;background:rgba(255,255,255,0.04);border:1px solid rgba(255,255,255,0.05);';
      const l = document.createElement('div');
      l.style.cssText = 'min-width:0;display:flex;flex-direction:column;gap:1px;';
      const t1 = document.createElement('span');
      t1.style.cssText = 'font-size:12px;font-weight:500;color:#f3f4f6;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;';
      t1.textContent = labelText;
      l.appendChild(t1);
      if (subText) {
        const t2 = document.createElement('span');
        t2.style.cssText = 'font-size:10.5px;color:#9ca3af;';
        t2.textContent = subText;
        l.appendChild(t2);
      }
      r.appendChild(l);
      r.appendChild(mkSwitch(checked, onChange));
      return r;
    };

    p.appendChild(mkCtrlRow(
      'Shields on ' + hostName.slice(0, 22),
      ((data && data.blocked) || 0) + ' ads & trackers blocked',
      siteShieldOn,
      (nextOn) => {
        siteShieldOn = nextOn;
        const next = Object.assign({}, shield, { enabled: nextOn });
        ipc({ cmd: 'update_shield', host: hostName, config: next });
      }
    ));

    p.appendChild(mkCtrlRow(
      'Global Ad Blocker',
      globalPaused ? 'Paused across all sites' : 'Active everywhere',
      !globalPaused,
      () => {
        globalPaused = !globalPaused;
        ipc({ cmd: 'toggle_adblock_global' });
      }
    ));

    p.appendChild(mkCtrlRow(
      'Block YouTube Shorts / Reels',
      'Hide Shorts shelves & redirect /shorts',
      ytShortsBlocked,
      (nextOn) => {
        ytShortsBlocked = nextOn;
        ipc({ cmd: 'set_block_yt_shorts', enabled: nextOn });
      }
    ));

    const tmRow = document.createElement('button');
    tmRow.type = 'button';
    tmRow.style.cssText = 'width:100%;display:flex;align-items:center;justify-content:space-between;padding:8px 10px;border-radius:10px;background:rgba(124,92,255,0.16);border:1px solid rgba(167,139,250,0.32);cursor:pointer;';
    const tmL = document.createElement('span');
    tmL.style.cssText = 'font-size:12px;color:#ede9fe;font-weight:600;';
    tmL.textContent = 'Tab Task Manager (RAM)';
    const tmR = document.createElement('span');
    tmR.style.cssText = 'font-size:10.5px;color:#c4b5fd;padding:2px 6px;border-radius:6px;background:rgba(255,255,255,0.08);';
    tmR.textContent = 'Shift+Esc';
    tmRow.appendChild(tmL); tmRow.appendChild(tmR);
    tmRow.onclick = () => { p.remove(); ipc({ cmd: 'open_task_manager' }); };
    p.appendChild(tmRow);

    const permRow = document.createElement('div');
    permRow.style.cssText = 'display:flex;gap:6px;';
    const mkPerm = (lbl, on, field) => {
      let cur = !!on;
      const b = document.createElement('button');
      b.type = 'button';
      const paint = () => {
        b.style.cssText = 'flex:1;padding:6px 8px;border-radius:9px;border:1px solid ' + (cur ? 'rgba(52,211,153,0.3)' : 'rgba(255,255,255,0.08)') + ';background:' + (cur ? 'rgba(52,211,153,0.14)' : 'rgba(255,255,255,0.04)') + ';color:' + (cur ? '#86efac' : '#9ca3af') + ';font-size:11.5px;font-weight:500;cursor:pointer;';
        b.textContent = lbl + ': ' + (cur ? 'Allow' : 'Block');
      };
      paint();
      b.onclick = () => { cur = !cur; paint(); ipc({ cmd: 'toggle_site_permission', host: hostName, field }); };
      return b;
    };
    permRow.appendChild(mkPerm('Mic', !!perms.microphone, 'microphone'));
    permRow.appendChild(mkPerm('Alerts', !!perms.notifications, 'notifications'));
    p.appendChild(permRow);

    const foot = document.createElement('div');
    foot.style.cssText = 'display:flex;gap:6px;padding-top:6px;border-top:1px solid rgba(255,255,255,0.08);';
    const mkFoot = (lbl, fn) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.style.cssText = 'flex:1;padding:7px 6px;border-radius:9px;border:1px solid rgba(255,255,255,0.07);background:rgba(255,255,255,0.05);color:#e5e7eb;font-size:11.5px;font-weight:500;cursor:pointer;';
      b.textContent = lbl;
      b.onclick = () => { fn(); p.remove(); };
      return b;
    };
    foot.appendChild(mkFoot((data && data.bookmarked) ? '★ Saved' : '☆ Save', () => ipc({ cmd: 'toggle_bookmark' })));
    foot.appendChild(mkFoot('Copy URL', () => {
      try { navigator.clipboard.writeText(location.href); } catch (_) {}
      window.__ZEN_SHOW_TOAST('Copied', location.href);
    }));
    foot.appendChild(mkFoot('Settings', () => ipc({ cmd: 'open_settings', section: 'privacy' })));
    p.appendChild(foot);

    sh.appendChild(p);
    setTimeout(() => {
      const dismiss = (e) => { const path = e.composedPath ? e.composedPath() : []; if (!path.includes(p) && !p.contains(e.target)) { p.remove(); window.removeEventListener('mousedown', dismiss, true); } };
      window.addEventListener('mousedown', dismiss, true);
    }, 10);
  };

  // Inline Find-in-Page Bar
  function openFindBar() {
    const sh = ensureShadow();
    clearOverlay('find-bar');
      clearOverlay('app-menu');
    const fb = document.createElement('div');
    fb.className = 'find-bar';
    const _fi = document.createElement('input'); _fi.className = 'find-in'; _fi.placeholder = 'Find in page...';
    const _fn = document.createElement('button'); _fn.className = 'tts-btn'; _fn.id = 'f-next'; _fn.style.cssText = 'width:26px;height:26px'; _fn.textContent = '↓';
    const _fc = document.createElement('button'); _fc.className = 'tts-btn'; _fc.id = 'f-close'; _fc.style.cssText = 'width:26px;height:26px'; _fc.textContent = '×';
    fb.appendChild(_fi); fb.appendChild(_fn); fb.appendChild(_fc);
    const inp = fb.querySelector('.find-in');
    inp.onkeydown = (e) => {
      if (e.key === 'Enter') { e.preventDefault(); window.find(inp.value); }
      else if (e.key === 'Escape') fb.remove();
    };
    fb.querySelector('#f-next').onclick = () => window.find(inp.value);
    fb.querySelector('#f-close').onclick = () => fb.remove();
    sh.appendChild(fb);
    setTimeout(() => inp.focus(), 10);
  }
  window.__ZEN_OPEN_FIND_BAR = openFindBar;

  // 6. Custom Webpage Right-Click Context Menu
  document.addEventListener('contextmenu', function (e) {
    if (location.protocol === 'about:' || location.href === 'about:blank') return;
    e.preventDefault();
    const sh = ensureShadow();
    clearOverlay('ctx');
    clearOverlay('ext-wrap');
    const sel = (window.getSelection ? window.getSelection().toString() : '').trim();
    const menu = document.createElement('div');
    menu.className = 'ctx';
    menu.style.left = Math.min(e.clientX, window.innerWidth - 240) + 'px';
    menu.style.top = Math.min(e.clientY, window.innerHeight - 280) + 'px';

    const rows = [];
    if (sel) {
      const shortSel = sel.length > 26 ? sel.slice(0, 26) + '…' : sel;
      rows.push({ label: `🔍 Search "${shortSel}"`, fn: () => ipc({ cmd: 'new_tab', url: sel }) });
      rows.push({
        label: `📖 Meaning of "${shortSel}"`,
        fn: () => {
          const word = sel.split(/\s+/)[0].replace(/[^a-zA-Z-]/g, '');
          window.__ZEN_SHOW_TOAST(`Meaning: ${word}`, 'Looking up definition...', e.clientX, e.clientY);
          fetch('https://api.dictionaryapi.dev/api/v2/entries/en/' + encodeURIComponent(word))
            .then((r) => r.json())
            .then((d) => {
              if (Array.isArray(d) && d[0] && d[0].meanings) {
                const lines = d[0].meanings.slice(0, 3).map((m) => {
                  const def = m.definitions && m.definitions[0] ? m.definitions[0].definition : '';
                  return `• (${m.partOfSpeech}) ${def}`;
                });
                window.__ZEN_SHOW_TOAST(`Meaning: ${d[0].word}`, lines.join('\n\n'), e.clientX, e.clientY);
              } else {
                window.__ZEN_SHOW_TOAST(`Meaning: ${word}`, 'No dictionary entry found. Try Ask AI for an explanation.', e.clientX, e.clientY);
              }
            })
            .catch(() => window.__ZEN_SHOW_TOAST(`Meaning: ${word}`, 'Offline or dictionary unavailable.', e.clientX, e.clientY));
        },
      });
      rows.push({ label: '🔊 Read Selection Aloud', fn: () => ipc({ cmd: 'read_aloud', text: sel }) });
      rows.push({ label: '✨ AI Explain Selection', fn: () => { if (window.__STATRA_OPEN_AI_HUB) window.__STATRA_OPEN_AI_HUB({ autoPrompt: 'Explain this clearly and simply:\n\n' + sel.slice(0, 3000), autoLabel: 'Explaining selection...' }); else ipc({ cmd: 'ask_ai', prompt: 'Explain this clearly:\n\n' + sel.slice(0, 3000) }); } });
      rows.push({ label: '🌐 AI Translate Selection', fn: () => { if (window.__STATRA_OPEN_AI_HUB) window.__STATRA_OPEN_AI_HUB({ autoPrompt: 'Translate this into clear, natural English (or explain if already English):\n\n' + sel.slice(0, 3000), autoLabel: 'Translating selection...' }); else ipc({ cmd: 'ask_ai', prompt: 'Translate to English:\n\n' + sel.slice(0, 3000) }); } });
      rows.push({ label: '✍️ AI Rewrite & Polish', fn: () => { if (window.__STATRA_OPEN_AI_HUB) window.__STATRA_OPEN_AI_HUB({ autoPrompt: 'Rewrite and polish this text for clarity and grammar without changing its meaning:\n\n' + sel.slice(0, 3000), autoLabel: 'Polishing selection...' }); else ipc({ cmd: 'ask_ai', prompt: 'Rewrite clearly:\n\n' + sel.slice(0, 3000) }); } });
      rows.push({ label: '🔊 Read Aloud From Here (Ctrl+Shift+U)', fn: () => startReadAloud({ startEl: e.target }) });
      rows.push({
        label: '✨ Ask AI to Explain',
        fn: () => {
          window.__ZEN_SHOW_TOAST('Statra AI', 'Thinking...', e.clientX, e.clientY);
          ipc({ cmd: 'ask_ai', prompt: 'Explain this clearly and concisely:\n\n' + sel });
        },
      });
      rows.push({ label: '📋 Copy Text', fn: () => navigator.clipboard && navigator.clipboard.writeText(sel) });
      rows.push({ sep: true });
    }
    rows.push({ label: '← Back', fn: () => history.back() });
    rows.push({ label: '→ Forward', fn: () => history.forward() });
    rows.push({ label: '↻ Reload', fn: () => location.reload() });
    rows.push({ sep: true });
    rows.push({ label: '🔊 Read Full Page (Statra TTS)', fn: () => ipc({ cmd: 'read_active_page' }) });
    rows.push({ label: '✨ AI Summarize Page', fn: () => ipc({ cmd: 'summarize_active_page' }) });
    rows.push({ label: '🔍 Spotlight Search', fn: () => ipc({ cmd: 'open_spotlight' }) });

    rows.forEach((r) => {
      if (r.sep) {
        const s = document.createElement('div');
        s.className = 'ctx-sep';
        menu.appendChild(s);
      } else {
        const it = document.createElement('div');
        it.className = 'ctx-item';
        it.textContent = r.label;
        it.onclick = () => { menu.remove(); r.fn(); };
        menu.appendChild(it);
      }
    });
    sh.appendChild(menu);
  });

  document.addEventListener('click', (e) => {
    if (!host || e.target !== host) {
      clearOverlay('ctx');
      clearOverlay('ext-wrap');
      clearOverlay('app-menu');
    }
  });

  // 7. Dynamic Global Keyboard Shortcuts (Customizable in Zen Settings -> Shortcuts)
  let customShortcuts = [
    { id: 'new_tab', keys: 'Ctrl+T' },
    { id: 'close_tab', keys: 'Ctrl+W' },
    { id: 'reopen_tab', keys: 'Ctrl+Shift+T' },
    { id: 'duplicate_tab', keys: 'Ctrl+Shift+D' },
    { id: 'pin_tab', keys: 'Alt+P' },
    { id: 'unload_tab', keys: 'Alt+U' },
    { id: 'spotlight', keys: 'Ctrl+L' },
    { id: 'reload', keys: 'Ctrl+R' },
    { id: 'back', keys: 'Alt+ArrowLeft' },
    { id: 'forward', keys: 'Alt+ArrowRight' },
    { id: 'find_in_page', keys: 'Ctrl+F' },
    { id: 'bookmark', keys: 'Ctrl+D' },
    { id: 'toggle_bookmarks_bar', keys: 'Ctrl+Shift+B' },
    { id: 'zoom_in', keys: 'Ctrl+=' },
    { id: 'zoom_out', keys: 'Ctrl+-' },
    { id: 'zoom_reset', keys: 'Ctrl+0' },
    { id: 'toggle_compact', keys: 'Ctrl+Alt+C' },
    { id: 'toggle_split', keys: 'Ctrl+Alt+S' },
    { id: 'new_incognito', keys: 'Ctrl+Shift+N' },
    { id: 'open_settings', keys: 'Ctrl+,' },
    { id: 'read_aloud', keys: 'Ctrl+Shift+U' },
    { id: 'ai_summarize', keys: 'Ctrl+Shift+A' },
    { id: 'quit_browser', keys: 'Ctrl+Q' },
  ];

  window.__ZEN_SET_SHORTCUTS = function (list) {
    if (Array.isArray(list) && list.length) customShortcuts = list;
  };

  function comboFromEvent(e) {
    const parts = [];
    if (e.ctrlKey || e.metaKey) parts.push('Ctrl');
    if (e.altKey) parts.push('Alt');
    if (e.shiftKey) parts.push('Shift');
    let k = e.key;
    if (k === ' ') k = 'Space';
    else if (k === '+') k = '=';
    else if (k.length === 1) k = k.toUpperCase();
    if (!['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) parts.push(k);
    return parts.join('+');
  }

  window.addEventListener('keydown', function (e) {
    // Alt+Tab or Ctrl+Tab switcher
    if ((e.altKey || e.ctrlKey) && e.key === 'Tab') {
      e.preventDefault();
      ipc({ cmd: 'cycle_switcher' });
      return;
    }
    if (e.key === 'Escape') {
      clearOverlay('backdrop');
      clearOverlay('ctx');
      clearOverlay('ext-wrap');
      clearOverlay('find-bar');
      if (switcherOpen) {
        switcherOpen = false;
        clearOverlay('sw-bar');
        ipc({ cmd: 'cancel_switcher' });
      }
      return;
    }
    if (e.key === 'F5') {
      e.preventDefault();
      ipc({ cmd: 'reload' });
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.shiftKey && !e.altKey && (e.key === 'U' || e.key === 'u')) {
      e.preventDefault();
      if (window.__STATRA_READ_ALOUD_TOGGLE) window.__STATRA_READ_ALOUD_TOGGLE();
      else ipc({ cmd: 'read_active_page' });
      return;
    }
    // Ctrl+1..6 quick space switching
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key >= '1' && e.key <= '6') {
      e.preventDefault();
      ipc({ cmd: 'switch_workspace_index', index: Number(e.key) - 1 });
      return;
    }

    const combo = comboFromEvent(e).toLowerCase();
    const matched = customShortcuts.find((s) => (s.keys || '').toLowerCase() === combo);
    if (!matched) return;

    e.preventDefault();
    switch (matched.id) {
      case 'new_tab': ipc({ cmd: 'open_spotlight', new_tab: true }); break;
      case 'close_tab': e.stopPropagation(); if (!e.repeat) ipc({ cmd: 'close_active_tab' }); break;
      case 'reopen_tab': ipc({ cmd: 'reopen_closed_tab' }); break;
      case 'duplicate_tab': ipc({ cmd: 'duplicate_active_tab' }); break;
      case 'pin_tab': ipc({ cmd: 'toggle_pin_active' }); break;
      case 'unload_tab': ipc({ cmd: 'toggle_unload_active' }); break;
      case 'spotlight': ipc({ cmd: 'open_spotlight' }); break;
      case 'reload': ipc({ cmd: 'reload' }); break;
      case 'back': ipc({ cmd: 'back' }); break;
      case 'forward': ipc({ cmd: 'forward' }); break;
      case 'find_in_page': openFindBar(); break;
      case 'bookmark': ipc({ cmd: 'toggle_bookmark' }); break;
      case 'toggle_bookmarks_bar': ipc({ cmd: 'toggle_bookmarks_bar' }); break;
      case 'zoom_in': ipc({ cmd: 'zoom', delta: 0.1 }); break;
      case 'zoom_out': ipc({ cmd: 'zoom', delta: -0.1 }); break;
      case 'zoom_reset': ipc({ cmd: 'zoom', delta: -99.0 }); break;
      case 'toggle_compact': ipc({ cmd: 'toggle_compact' }); break;
      case 'toggle_split': ipc({ cmd: 'toggle_split' }); break;
      case 'new_incognito': ipc({ cmd: 'open_incognito_window' }); break;
      case 'open_settings': ipc({ cmd: 'open_settings', section: 'general' }); break;
      case 'read_aloud': if (window.__STATRA_READ_ALOUD_TOGGLE) window.__STATRA_READ_ALOUD_TOGGLE(); else ipc({ cmd: 'read_active_page' }); break;
      case 'ai_summarize': ipc({ cmd: 'summarize_active_page' }); break;
      case 'quick_notes': ipc({ cmd: 'open_quick_notes' }); break;
      case 'task_manager': ipc({ cmd: 'open_task_manager' }); break;
      case 'quit_browser': ipc({ cmd: 'request_quit' }); break;
    }
  }, true);

  window.addEventListener('keyup', function (e) {
    if (switcherOpen && (e.key === 'Alt' || e.key === 'Control')) {
      switcherOpen = false;
      clearOverlay('sw-bar');
      ipc({ cmd: 'commit_switcher' });
    }
  }, true);
  window.addEventListener('blur', function () {
    // Do NOT commit_switcher on blur while navigating with Ctrl+Tab; Rust handles release cleanly
  });

  // 8. Statra App Menu Popover (Trusted-Types-safe: zero innerHTML so it works on YouTube/Google/Gmail)
  window.__ZEN_OPEN_APP_MENU = function (data) {
    const sh = ensureShadow();
    if (sh.querySelector('.app-menu-wrap')) { clearOverlay('app-menu-wrap'); return; }
    clearOverlay('app-menu');
    clearOverlay('ctx');
    clearOverlay('ext-wrap');

    const wrap = document.createElement('div');
    wrap.className = 'app-menu-wrap';
    wrap.style.cssText = 'position:fixed;inset:0;pointer-events:auto;z-index:2147483646;';
    const closeMenu = () => wrap.remove();
    wrap.addEventListener('mousedown', (ev) => { if (ev.target === wrap) closeMenu(); });

    const m = document.createElement('div');
    m.className = 'app-menu';
    m.addEventListener('mousedown', (ev) => ev.stopPropagation());

    const addSep = () => {
      const s = document.createElement('div');
      s.className = 'am-sep';
      m.appendChild(s);
    };
    const addRow = (label, hint, onClick, bold) => {
      const r = document.createElement('div');
      r.className = 'am-row';
      if (bold) { r.style.fontWeight = '600'; r.style.color = '#fff'; }
      const l = document.createElement('span');
      l.className = 'am-l';
      l.textContent = label;
      r.appendChild(l);
      if (hint) {
        const k = document.createElement('span');
        k.className = 'am-k';
        k.textContent = hint;
        r.appendChild(k);
      }
      r.onclick = () => { closeMenu(); onClick(); };
      m.appendChild(r);
    };

    let zoomVal = (data && data.zoom) || 1;
    const acct = (data && data.account_name) || 'Statra Profile';

    addRow(acct, '›', () => ipc({ cmd: 'open_settings', section: 'sync' }), true);
    addSep();
    addRow('＋ New Tab', 'Ctrl+T', () => ipc({ cmd: 'open_spotlight', new_tab: true }));
    addRow('🕵 New Private Window', 'Ctrl+Shift+N', () => ipc({ cmd: 'open_incognito_window' }));
    addSep();
    addRow('🕘 History', '›', () => ipc({ cmd: 'open_settings', section: 'privacy' }));
    addRow('🔖 Show / Hide Bookmarks', 'Ctrl+Shift+B', () => ipc({ cmd: 'toggle_bookmarks_bar' }));
    addRow('🧩 Extensions & Themes', 'Ctrl+Shift+A', () => ipc({ cmd: 'open_settings', section: 'ai_ext' }));
    addSep();
    addRow('🔍 Find in Page...', 'Ctrl+F', () => openFindBar());
    addRow('📄 Open PDF Reader', '', () => ipc({ cmd: 'new_tab', url: 'statra://pdf', private: false }));
    addRow('🔊 Read Page Aloud', 'Ctrl+Shift+U', () => { if (window.__STATRA_READ_ALOUD_TOGGLE) window.__STATRA_READ_ALOUD_TOGGLE(); else ipc({ cmd: 'read_active_page' }); });

    const zRow = document.createElement('div');
    zRow.className = 'am-zoom';
    const zLbl = document.createElement('span');
    zLbl.style.color = '#d1d5db';
    zLbl.textContent = 'Zoom';
    const zCtrl = document.createElement('div');
    zCtrl.style.cssText = 'display:flex;align-items:center;gap:6px';
    const zMinus = document.createElement('button');
    zMinus.className = 'am-zbtn';
    zMinus.textContent = '−';
    zMinus.title = 'Zoom Out (Ctrl+-)';
    const zPct = document.createElement('span');
    zPct.style.cssText = 'min-width:42px;text-align:center;font-size:12px;font-variant-numeric:tabular-nums;cursor:pointer;border-radius:6px;padding:2px 4px';
    zPct.title = 'Click to reset to 100%';
    zPct.textContent = Math.round(zoomVal * 100) + '%';
    const zPlus = document.createElement('button');
    zPlus.className = 'am-zbtn';
    zPlus.textContent = '+';
    zPlus.title = 'Zoom In (Ctrl++)';
    const zReset = document.createElement('button');
    zReset.className = 'am-zbtn';
    zReset.style.cssText = 'width:auto;padding:0 7px;font-size:11px;font-weight:600';
    zReset.textContent = '100%';
    zReset.title = 'Reset Zoom to 100% (Ctrl+0)';
    const syncZ = () => {
      const pct = Math.round(zoomVal * 100);
      zPct.textContent = pct + '%';
      zReset.style.background = pct !== 100 ? 'rgba(139,92,246,0.32)' : '';
      zReset.style.color = pct !== 100 ? '#ede9fe' : '';
    };
    const doResetZ = () => { zoomVal = 1.0; syncZ(); ipc({ cmd: 'zoom', delta: -99 }); };
    zMinus.onclick = () => { zoomVal = Math.max(0.25, +(zoomVal - 0.1).toFixed(2)); syncZ(); ipc({ cmd: 'zoom', delta: -0.1 }); };
    zPlus.onclick = () => { zoomVal = Math.min(4.0, +(zoomVal + 0.1).toFixed(2)); syncZ(); ipc({ cmd: 'zoom', delta: 0.1 }); };
    zPct.onclick = doResetZ;
    zReset.onclick = doResetZ;
    syncZ();
    zCtrl.appendChild(zMinus);
    zCtrl.appendChild(zPct);
    zCtrl.appendChild(zPlus);
    zCtrl.appendChild(zReset);
    zRow.appendChild(zLbl);
    zRow.appendChild(zCtrl);
    m.appendChild(zRow);

    addSep();
    addRow('⚙ Settings', 'Ctrl+,', () => ipc({ cmd: 'open_settings', section: 'general' }));
    addRow('🚩 Browser Flags', 'statra://flags', () => ipc({ cmd: 'open_settings', section: 'advanced' }));
    addSep();
    addRow('✕ Quit', 'Ctrl+Q', () => ipc({ cmd: 'request_quit' }));

    wrap.appendChild(m);
    sh.appendChild(wrap);
  };

  
  // 8b. Statra Bookmarks Hover Library Card (for Horizontal Hover mode — Trusted-Types-safe)
  let bmHoverHideTimer = null;
  window.__ZEN_SET_THEME_BORDER = function (bgCss) {
    const sh = ensureShadow();
    const old = sh.querySelector('.zen-theme-frame');
    if (old) old.remove();
    if (!bgCss) return;
    const frame = document.createElement('div');
    frame.className = 'zen-theme-frame';
    frame.style.cssText = 'position:fixed;inset:0;pointer-events:none;z-index:2147483645;';
    const thick = '5px';
    const edges = [
      ['top:0;left:0;right:0;height:' + thick + ';', '0 0'],
      ['bottom:0;left:0;right:0;height:' + thick + ';', '0 100%'],
      ['top:0;bottom:0;left:0;width:' + thick + ';', '0 0'],
      ['top:0;bottom:0;right:0;width:' + thick + ';', '100% 0'],
    ];
    for (const [posCss, bgPos] of edges) {
      const bar = document.createElement('div');
      bar.style.cssText = 'position:fixed;' + posCss + 'pointer-events:none;background-size:100vw 100vh;background-position:' + bgPos + ';background-repeat:no-repeat;will-change:transform;transform:translateZ(0);contain:strict;';
      bar.style.backgroundImage = bgCss;
      frame.appendChild(bar);
    }
    if (document.fullscreenElement || document.webkitFullscreenElement) frame.style.display = 'none';
    sh.appendChild(frame);
  };

  // HTML5 / Video Fullscreen sync (hides browser chrome + border frame cleanly)
  let __zenLastFs = false;
  function __zenSyncPageFullscreen() {
    const isFs = Boolean(document.fullscreenElement || document.webkitFullscreenElement);
    const sh = document.getElementById('zen-overlay-host')?.shadowRoot;
    const frame = sh && sh.querySelector('.zen-theme-frame');
    if (frame) frame.style.display = isFs ? 'none' : '';
    if (isFs !== __zenLastFs) {
      __zenLastFs = isFs;
      send({ cmd: 'set_page_fullscreen', active: isFs });
    }
  }
  document.addEventListener('fullscreenchange', __zenSyncPageFullscreen, true);
  document.addEventListener('webkitfullscreenchange', __zenSyncPageFullscreen, true);

  // Zero-Lag Native GPU Compositor Smooth Scroll + Display-Hz / User-Selected FPS Scaling
  let __zenSmoothEnabled = true;
  let __statraTargetFps = 60;
  function __statraApplyScrollAndFps() {
    let st = document.getElementById('__statra_perf_css');
    if (!st) {
      st = document.createElement('style');
      st.id = '__statra_perf_css';
      (document.head || document.documentElement).appendChild(st);
    }
    const lowPower = __statraTargetFps <= 35;
    st.textContent =
      'html{scroll-behavior:' + (__zenSmoothEnabled ? 'smooth' : 'auto') + ' !important;}' +
      (lowPower ? '*,*::before,*::after{animation-duration:0.01ms !important;transition-duration:0.08s !important;}' : '');
  }
  window.__ZEN_SET_SMOOTH_SCROLL = function (enabled) {
    __zenSmoothEnabled = Boolean(enabled);
    __statraApplyScrollAndFps();
  };
  window.__ZEN_SET_SCROLL_FPS = function (fps, smooth) {
    if (typeof fps === 'number' && fps >= 30 && fps <= 240) __statraTargetFps = Math.round(fps);
    if (typeof smooth === 'boolean') __zenSmoothEnabled = smooth;
    __statraApplyScrollAndFps();
  };

  window.addEventListener('keydown', (e) => {
    if (e.key === 'F11' && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) {
      e.preventDefault();
      e.stopPropagation();
      send({ cmd: 'toggle_fullscreen' });
    }
  }, true);



  // Pure-JS SPA route sync so YouTube Home / back-navigation always updates Rust tab.url immediately
  (function () {
    let lastSentUrl = location.href;
    let lastSentTitle = document.title || '';
    function pushUrlSync() {
      try {
        const u = location.href || '';
        const t = document.title || '';
        if (!u || (!u.startsWith('http://') && !u.startsWith('https://') && !u.startsWith('file://'))) return;
        if (u !== lastSentUrl || (t && t !== lastSentTitle)) {
          lastSentUrl = u;
          lastSentTitle = t;
          if (window.ipc && window.ipc.postMessage) {
            window.ipc.postMessage(JSON.stringify({ cmd: 'sync_tab_url', url: u, title: t }));
          }
        }
      } catch (_) {}
    }
    try {
      const origPush = history.pushState;
      history.pushState = function () {
        const r = origPush.apply(this, arguments);
        setTimeout(pushUrlSync, 40);
        return r;
      };
      const origReplace = history.replaceState;
      history.replaceState = function () {
        const r = origReplace.apply(this, arguments);
        setTimeout(pushUrlSync, 40);
        return r;
      };
    } catch (_) {}
    window.addEventListener('popstate', () => setTimeout(pushUrlSync, 40));
    window.addEventListener('hashchange', () => setTimeout(pushUrlSync, 40));
    window.addEventListener('yt-navigate-finish', () => setTimeout(pushUrlSync, 80));
    window.addEventListener('yt-page-data-updated', () => setTimeout(pushUrlSync, 80));
    window.addEventListener('pagehide', pushUrlSync);
    window.addEventListener('beforeunload', pushUrlSync);
    setInterval(pushUrlSync, 1500);
  })();

  // Zen-Grade Pure-Visual Download & Install Orb Animation (Zero Text Clutter)
  window.__STATRA_DL_ANIM = function (info) {
    const sh = ensureShadow();
    let stTag = sh.getElementById('statra-zen-dl-style');
    if (!stTag) {
      stTag = document.createElement('style');
      stTag.id = 'statra-zen-dl-style';
      stTag.textContent = `
        @keyframes statraOrbIn { from { opacity: 0; transform: translateY(-10px) scale(0.6); } to { opacity: 1; transform: translateY(0) scale(1); } }
        @keyframes statraOrbSpin { to { transform: rotate(360deg); } }
        @keyframes statraArrowBob { 0%, 100% { transform: translateY(-1.5px); } 50% { transform: translateY(2.5px); } }
        @keyframes statraOrbBurst { 0% { transform: scale(0.85); opacity: 0.95; } 100% { transform: scale(2.4); opacity: 0; } }
        @keyframes statraCheckDraw { from { stroke-dashoffset: 36; } to { stroke-dashoffset: 0; } }
        @keyframes statraOrbFlyOut {
          0% { opacity: 1; transform: translate(0, 0) scale(1); }
          40% { opacity: 1; transform: translate(0, -4px) scale(1.08); }
          100% { opacity: 0; transform: translate(22px, -34px) scale(0.28); }
        }
        @keyframes statraSpark {
          0% { transform: translate(0, 0) scale(1); opacity: 1; }
          100% { transform: translate(var(--tx), var(--ty)) scale(0); opacity: 0; }
        }
        @keyframes statraOrbShake {
          0%, 100% { transform: translateX(0); }
          25% { transform: translateX(-5px); }
          75% { transform: translateX(5px); }
        }
        .statra-dl-orb {
          position: fixed; top: 14px; right: 20px;
          width: 44px; height: 44px; border-radius: 50%;
          background: rgba(16, 18, 28, 0.92);
          backdrop-filter: blur(22px) saturate(170%); -webkit-backdrop-filter: blur(22px) saturate(170%);
          border: 1px solid rgba(255, 255, 255, 0.14);
          box-shadow: 0 14px 36px rgba(0, 0, 0, 0.58), 0 0 22px rgba(139, 92, 246, 0.25);
          display: flex; align-items: center; justify-content: center;
          z-index: 2147483646; pointer-events: auto; cursor: pointer;
          animation: statraOrbIn 0.36s cubic-bezier(0.22, 1, 0.36, 1);
        }
        .statra-dl-orb .orb-ring {
          position: absolute; inset: -2px; width: 48px; height: 48px;
          animation: statraOrbSpin 0.95s linear infinite;
        }
        .statra-dl-orb .orb-arrow {
          width: 19px; height: 19px; stroke: #c4b5fd; fill: none; stroke-width: 2.2;
          stroke-linecap: round; stroke-linejoin: round;
          animation: statraArrowBob 0.85s ease-in-out infinite;
        }
        .statra-dl-orb.done {
          border-color: rgba(52, 211, 153, 0.65);
          box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55), 0 0 26px rgba(52, 211, 153, 0.48);
        }
        .statra-dl-orb.done::after {
          content: ""; position: absolute; inset: -2px; border-radius: 50%;
          border: 2px solid #34d399;
          animation: statraOrbBurst 0.72s cubic-bezier(0.16, 1, 0.3, 1) forwards;
        }
        .statra-dl-orb .orb-check {
          width: 21px; height: 21px; stroke: #34d399; fill: none; stroke-width: 2.6;
          stroke-linecap: round; stroke-linejoin: round;
        }
        .statra-dl-orb .orb-check path {
          stroke-dasharray: 36; stroke-dashoffset: 36;
          animation: statraCheckDraw 0.38s cubic-bezier(0.22, 1, 0.36, 1) 0.05s forwards;
        }
        .statra-dl-orb.fly-out {
          animation: statraOrbFlyOut 0.72s cubic-bezier(0.22, 1, 0.36, 1) forwards;
        }
        .statra-dl-orb.failed {
          border-color: rgba(248, 113, 113, 0.65);
          box-shadow: 0 12px 30px rgba(0, 0, 0, 0.55), 0 0 20px rgba(248, 113, 113, 0.35);
          animation: statraOrbShake 0.35s ease;
        }
        .statra-dl-spark {
          position: absolute; width: 5px; height: 5px; border-radius: 50%;
          background: #34d399; pointer-events: none;
          animation: statraSpark 0.62s cubic-bezier(0.16, 1, 0.3, 1) forwards;
        }
      `;
      sh.appendChild(stTag);
    }

    let orb = sh.querySelector('.statra-dl-orb');
    if (orb && orb._killTimer) { clearTimeout(orb._killTimer); orb._killTimer = null; }
    if (!orb) {
      orb = document.createElement('div');
      orb.className = 'statra-dl-orb';
      orb.title = 'Downloads';
      orb.onclick = () => { orb.remove(); ipc({ cmd: 'open_downloads_panel' }); };
      sh.appendChild(orb);
    }
    orb.classList.remove('done', 'fly-out', 'failed');
    orb.innerHTML = '';

    const state = (info && info.state) || 'downloading';
    if (state === 'downloading') {
      orb.innerHTML =
        '<svg class="orb-ring" viewBox="0 0 48 48"><circle cx="24" cy="24" r="21" fill="none" stroke="rgba(139,92,246,0.22)" stroke-width="2.5"/><path d="M24 3 A21 21 0 0 1 45 24" fill="none" stroke="#a78bfa" stroke-width="2.8" stroke-linecap="round"/></svg>' +
        '<svg class="orb-arrow" viewBox="0 0 24 24"><path d="M12 4v12m0 0-4.5-4.5M12 16l4.5-4.5M5 20h14"/></svg>';
    } else if (state === 'done' || state === 'installed') {
      orb.classList.add('done');
      orb.innerHTML = '<svg class="orb-check" viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>';
      const angles = [0, 60, 120, 180, 240, 300];
      for (const deg of angles) {
        const sp = document.createElement('span');
        sp.className = 'statra-dl-spark';
        const rad = (deg * Math.PI) / 180;
        sp.style.setProperty('--tx', Math.round(Math.cos(rad) * 28) + 'px');
        sp.style.setProperty('--ty', Math.round(Math.sin(rad) * 28) + 'px');
        if (state === 'installed') sp.style.background = '#a78bfa';
        orb.appendChild(sp);
      }
      orb._killTimer = setTimeout(() => {
        if (!orb || !orb.isConnected) return;
        orb.classList.add('fly-out');
        setTimeout(() => { if (orb && orb.isConnected) orb.remove(); }, 580);
      }, 950);
    } else {
      orb.classList.add('failed');
      orb.innerHTML = '<svg style="width:20px;height:20px;stroke:#f87171;fill:none;stroke-width:2.4;stroke-linecap:round" viewBox="0 0 24 24"><path d="M12 8v5m0 4h.01"/></svg>';
      orb._killTimer = setTimeout(() => { if (orb && orb.isConnected) orb.remove(); }, 1800);
    }
  };

  // Floating In-Page Extension Popover (never navigates away from current page)
  window.__STATRA_OPEN_EXT_POPUP = function (payload) {
    if (!payload || !payload.url) return;
    const sh = ensureShadow();
    const prev = sh.querySelector('.statra-ext-pop-backdrop');
    if (prev) prev.remove();
    clearOverlay('ext-wrap');
    clearOverlay('app-menu');

    const backdrop = document.createElement('div');
    backdrop.className = 'statra-ext-pop-backdrop';
    backdrop.style.cssText = 'position:fixed;inset:0;z-index:2147483645;background:transparent;pointer-events:auto;';
    backdrop.onclick = (e) => { if (e.target === backdrop) backdrop.remove(); };

    const card = document.createElement('div');
    card.style.cssText = 'position:fixed;top:12px;right:18px;width:min(390px,92vw);height:min(540px,82vh);background:#151822;border:1px solid rgba(255,255,255,0.14);border-radius:16px;box-shadow:0 24px 68px rgba(0,0,0,0.75);display:flex;flex-direction:column;overflow:hidden;font-family:-apple-system,Segoe UI,sans-serif;';

    const hdr = document.createElement('div');
    hdr.style.cssText = 'display:flex;align-items:center;justify-content:space-between;padding:8px 12px;background:rgba(255,255,255,0.04);border-bottom:1px solid rgba(255,255,255,0.08);gap:8px;';
    const ttl = document.createElement('span');
    ttl.style.cssText = 'font-size:12.5px;font-weight:600;color:#eef0f6;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;';
    ttl.textContent = payload.title || 'Extension';

    const btns = document.createElement('div');
    btns.style.cssText = 'display:flex;align-items:center;gap:4px;flex-shrink:0;';
    const mkH = (txt, title, fn) => {
      const b = document.createElement('button');
      b.type = 'button'; b.textContent = txt; b.title = title;
      b.style.cssText = 'background:transparent;border:none;color:#9ca3af;cursor:pointer;font-size:13px;width:24px;height:24px;border-radius:6px;display:inline-flex;align-items:center;justify-content:center;';
      b.onmouseenter = () => { b.style.background = 'rgba(255,255,255,0.1)'; b.style.color = '#fff'; };
      b.onmouseleave = () => { b.style.background = 'transparent'; b.style.color = '#9ca3af'; };
      b.onclick = fn;
      return b;
    };

    const frame = document.createElement('iframe');
    frame.src = payload.url;
    frame.allow = 'clipboard-read; clipboard-write';
    frame.style.cssText = 'flex:1;width:100%;border:none;background:#151822;';

    if (!window.__STATRA_EXT_MSG_WIRED) {
      window.__STATRA_EXT_MSG_WIRED = true;
      window.addEventListener('message', (ev) => {
        if (ev && ev.data && ev.data.__statra_ext_nav && typeof ev.data.url === 'string') {
          const bd = sh.querySelector('.statra-ext-pop-backdrop');
          if (bd) bd.remove();
          ipc({ cmd: 'new_tab', url: ev.data.url, private: false });
        }
      });
    }

    btns.appendChild(mkH('↻', 'Reload popup', () => { frame.src = payload.url; }));
    btns.appendChild(mkH('⚙', 'Manage Extensions', () => { backdrop.remove(); ipc({ cmd: 'open_settings', section: 'ai_ext' }); }));
    btns.appendChild(mkH('×', 'Close', () => backdrop.remove()));
    hdr.appendChild(ttl); hdr.appendChild(btns);
    card.appendChild(hdr); card.appendChild(frame);
    backdrop.appendChild(card);
    sh.appendChild(backdrop);
  };

  window.__ZEN_SHOW_DOWNLOADS = function (list) {
    const sh = ensureShadow();
    const existing = sh.querySelector('.dl-float');
    if (existing) { existing.remove(); return; }
    clearOverlay('app-menu');
    clearOverlay('ext-wrap');
    clearOverlay('bm-hover');
    const stTag = document.createElement('style');
    stTag.textContent = '@keyframes statraBucketIn{from{opacity:0;transform:translateY(-12px) scale(0.96)}to{opacity:1;transform:none}}';
    sh.appendChild(stTag);
    const card = document.createElement('div');
    card.className = 'dl-float';
    card.style.cssText = 'position:fixed;top:12px;right:16px;width:356px;max-height:460px;overflow-y:auto;background:linear-gradient(180deg,rgba(20,22,32,0.98),rgba(14,15,22,0.98));backdrop-filter:blur(20px);border:1px solid rgba(56,189,248,0.22);border-radius:16px;padding:12px;display:flex;flex-direction:column;gap:8px;pointer-events:auto;box-shadow:0 24px 64px rgba(0,0,0,0.78);color:#f3f4f6;font-size:12.5px;z-index:2147483647;animation:statraBucketIn .2s ease;';
    const head = document.createElement('div');
    head.style.cssText = 'display:flex;align-items:center;justify-content:space-between;gap:8px;padding-bottom:8px;border-bottom:1px solid rgba(255,255,255,0.08);';
    const title = document.createElement('span');
    title.style.cssText = 'font-weight:700;font-size:13.5px;display:inline-flex;align-items:center;gap:6px;';
    title.textContent = '⬇ Downloads Bucket';
    const hActs = document.createElement('div');
    hActs.style.cssText = 'display:flex;align-items:center;gap:6px;';
    const dirB = document.createElement('button');
    dirB.type = 'button';
    dirB.style.cssText = 'padding:4px 9px;border-radius:999px;border:1px solid rgba(56,189,248,0.3);background:rgba(56,189,248,0.14);color:#bae6fd;font-size:11px;font-weight:600;cursor:pointer;';
    dirB.textContent = 'Open Folder';
    dirB.onclick = () => { ipc({ cmd: 'open_downloads_dir' }); };
    const closeB = document.createElement('button');
    closeB.type = 'button';
    closeB.style.cssText = 'background:transparent;border:none;color:#9ca3af;cursor:pointer;font-size:16px;';
    closeB.textContent = '×';
    closeB.onclick = () => card.remove();
    hActs.appendChild(dirB);
    hActs.appendChild(closeB);
    head.appendChild(title);
    head.appendChild(hActs);
    card.appendChild(head);

    const items = Array.isArray(list) ? list : [];
    if (items.length === 0) {
      const em = document.createElement('div');
      em.style.cssText = 'padding:22px 10px;color:#9ca3af;text-align:center;font-size:12px;';
      em.textContent = 'No files in Downloads yet';
      card.appendChild(em);
    } else {
      for (const d of items) {
        const row = document.createElement('div');
        row.style.cssText = 'display:flex;align-items:center;gap:9px;padding:8px 9px;border-radius:11px;background:rgba(255,255,255,0.045);border:1px solid rgba(255,255,255,0.06);';
        const ext = ((d.filename || '').split('.').pop() || '').toUpperCase().slice(0, 4);
        const ic = document.createElement('div');
        ic.style.cssText = 'width:32px;height:32px;border-radius:9px;flex-shrink:0;background:rgba(56,189,248,0.14);border:1px solid rgba(56,189,248,0.24);color:#7dd3fc;font-size:9.5px;font-weight:700;display:flex;align-items:center;justify-content:center;';
        ic.textContent = ext || 'FILE';
        const mid = document.createElement('div');
        mid.style.cssText = 'flex:1;min-width:0;display:flex;flex-direction:column;gap:2px;';
        const fn = document.createElement('div');
        fn.style.cssText = 'font-weight:600;font-size:12px;color:#f9fafb;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;';
        fn.textContent = d.filename || 'file';
        const st = document.createElement('div');
        const isDl = (d.status || '').toLowerCase().includes('download');
        const isFail = (d.status || '').toLowerCase().includes('fail');
        st.style.cssText = 'font-size:10.5px;color:' + (isDl ? '#93c5fd' : isFail ? '#fca5a5' : '#86efac') + ';';
        st.textContent = d.status || 'Saved';
        mid.appendChild(fn);
        mid.appendChild(st);
        const btns = document.createElement('div');
        btns.style.cssText = 'display:flex;gap:4px;flex-shrink:0;';
        if (d.path && !isDl && !isFail) {
          const ob = document.createElement('button');
          ob.type = 'button';
          ob.title = 'Open File';
          ob.style.cssText = 'padding:4px 7px;border-radius:7px;border:1px solid rgba(255,255,255,0.1);background:rgba(255,255,255,0.07);color:#e5e7eb;font-size:11px;cursor:pointer;';
          ob.textContent = 'Open';
          ob.onclick = () => ipc({ cmd: 'open_download_file', path: d.path });
          const fb = document.createElement('button');
          fb.type = 'button';
          fb.title = 'Show in Folder';
          fb.style.cssText = 'padding:4px 7px;border-radius:7px;border:1px solid rgba(255,255,255,0.1);background:rgba(255,255,255,0.05);color:#cbd5e1;font-size:11px;cursor:pointer;';
          fb.textContent = '📁';
          fb.onclick = () => ipc({ cmd: 'reveal_download_folder', path: d.path });
          btns.appendChild(ob);
          btns.appendChild(fb);
        }
        row.appendChild(ic);
        row.appendChild(mid);
        row.appendChild(btns);
        card.appendChild(row);
      }
    }
    sh.appendChild(card);
    setTimeout(() => {
      const dismiss = (e) => { const path = e.composedPath ? e.composedPath() : []; if (!path.includes(card) && !card.contains(e.target)) { card.remove(); window.removeEventListener('mousedown', dismiss, true); } };
      window.addEventListener('mousedown', dismiss, true);
    }, 10);
  };

  window.__ZEN_SHOW_BM_HOVER = function (open, bookmarks) {
    const sh = ensureShadow();
    if (!open) {
      if (bmHoverHideTimer) clearTimeout(bmHoverHideTimer);
      bmHoverHideTimer = setTimeout(() => { clearOverlay('bm-hover-card'); }, 220);
      return;
    }
    if (bmHoverHideTimer) { clearTimeout(bmHoverHideTimer); bmHoverHideTimer = null; }
    clearOverlay('bm-hover-card');
    const card = document.createElement('div');
    card.className = 'bm-hover-card';
    card.addEventListener('mouseenter', () => { if (bmHoverHideTimer) { clearTimeout(bmHoverHideTimer); bmHoverHideTimer = null; } });
    card.addEventListener('mouseleave', () => { card.remove(); });
    const hd = document.createElement('div');
    hd.className = 'bm-hc-head';
    const ht = document.createElement('span'); ht.textContent = '★ Bookmarks Library';
    const hc = document.createElement('span'); hc.style.opacity = '0.6'; hc.textContent = String((bookmarks || []).length);
    hd.appendChild(ht); hd.appendChild(hc);
    card.appendChild(hd);
    if (!bookmarks || bookmarks.length === 0) {
      const em = document.createElement('div');
      em.style.cssText = 'padding:14px 8px;font-size:12px;color:#9ca3af;text-align:center;';
      em.textContent = 'No bookmarks yet — click ☆ in the address bar to save pages.';
      card.appendChild(em);
    } else {
      bookmarks.slice(0, 20).forEach((b) => {
        const row = document.createElement('div');
        row.className = 'bm-hc-item';
        const ic = document.createElement('div');
        ic.className = 'bm-hc-ic';
        const im = document.createElement('img');
        im.src = favUrl(b.url);
        im.onerror = () => { im.remove(); ic.textContent = '★'; };
        ic.appendChild(im);
        const meta = document.createElement('div');
        meta.className = 'bm-hc-meta';
        const t = document.createElement('div'); t.className = 'bm-hc-t'; t.textContent = b.title || b.url;
        const u = document.createElement('div'); u.className = 'bm-hc-u';
        u.textContent = (b.folder ? b.folder + ' · ' : '') + (b.url || '').replace(/^https?:\/\//, '');
        meta.appendChild(t); meta.appendChild(u);
        row.appendChild(ic); row.appendChild(meta);
        row.onclick = () => { card.remove(); ipc({ cmd: 'navigate', url: b.url }); };
        card.appendChild(row);
      });
    }
    sh.appendChild(card);
  };

  // Hover-over-tab All Tabs Popover (for Top Horizontal / Minimal tab bar)
  let tabsHoverHideTimer = null;
  window.__STATRA_SHOW_TABS_HOVER = function (open, tabs) {
    const sh = ensureShadow();
    if (!open) {
      if (tabsHoverHideTimer) clearTimeout(tabsHoverHideTimer);
      tabsHoverHideTimer = setTimeout(() => { clearOverlay('tabs-hover-card'); }, 260);
      return;
    }
    if (tabsHoverHideTimer) { clearTimeout(tabsHoverHideTimer); tabsHoverHideTimer = null; }
    clearOverlay('tabs-hover-card');
    const list = Array.isArray(tabs) ? tabs : [];
    const card = document.createElement('div');
    card.className = 'tabs-hover-card';
    card.addEventListener('mouseenter', () => {
      if (tabsHoverHideTimer) { clearTimeout(tabsHoverHideTimer); tabsHoverHideTimer = null; }
    });
    card.addEventListener('mouseleave', () => {
      if (tabsHoverHideTimer) clearTimeout(tabsHoverHideTimer);
      tabsHoverHideTimer = setTimeout(() => { card.remove(); }, 150);
    });
    const dismissOutside = (ev) => {
      if (!card.isConnected) { window.removeEventListener('mousedown', dismissOutside, true); return; }
      const path = ev.composedPath ? ev.composedPath() : [];
      if (!path.includes(card)) {
        card.remove();
        window.removeEventListener('mousedown', dismissOutside, true);
      }
    };
    window.addEventListener('mousedown', dismissOutside, true);

    const hd = document.createElement('div');
    hd.className = 'thc-head';
    const ht = document.createElement('span');
    ht.textContent = 'All Open Tabs (' + list.length + ')';
    const addB = document.createElement('button');
    addB.className = 'thc-new';
    addB.textContent = '+ New Tab';
    addB.onclick = (ev) => { ev.stopPropagation(); card.remove(); ipc({ cmd: 'open_spotlight', new_tab: true }); };
    hd.appendChild(ht);
    hd.appendChild(addB);
    card.appendChild(hd);

    list.forEach((t) => {
      const row = document.createElement('div');
      row.className = 'thc-tab' + (t.active ? ' active' : '') + (t.unloaded ? ' unloaded' : '');
      const fav = document.createElement('img');
      fav.className = 'thc-fav';
      if (t.url && !t.url.startsWith('statra://') && !t.url.startsWith('zen://')) {
        fav.src = favUrl(t.url);
        fav.onerror = () => { fav.style.display = 'none'; };
        row.appendChild(fav);
      } else {
        const ic = document.createElement('span');
        ic.textContent = t.url && t.url.includes('settings') ? '⚙' : '✦';
        ic.style.fontSize = '13px';
        row.appendChild(ic);
      }
      const meta = document.createElement('div');
      meta.className = 'thc-meta';
      const titleEl = document.createElement('div');
      titleEl.className = 'thc-title';
      titleEl.textContent = (t.pinned ? '📌 ' : '') + (t.title || t.url || 'Tab');
      const hostEl = document.createElement('div');
      hostEl.className = 'thc-host';
      let hostTxt = (t.url || '').replace(/^https?:\/\//, '');
      try { if (t.url && t.url.startsWith('http')) hostTxt = new URL(t.url).hostname; } catch (_) {}
      hostEl.textContent = hostTxt + (t.unloaded ? ' · Sleeping' : '');
      meta.appendChild(titleEl);
      meta.appendChild(hostEl);
      row.appendChild(meta);

      const closeB = document.createElement('button');
      closeB.className = 'thc-x';
      closeB.title = 'Close Tab';
      closeB.textContent = '×';
      closeB.onclick = (ev) => {
        ev.stopPropagation();
        row.remove();
        ipc({ cmd: 'close_tab', id: t.id });
      };
      row.appendChild(closeB);

      row.onclick = () => {
        card.remove();
        ipc({ cmd: 'switch_tab', id: t.id });
      };
      card.appendChild(row);
    });

    sh.appendChild(card);
  };

  // Statra AI Quick Hub (Multi-Model Assistant with Summarize, Explain, Ask, Translate, Code/Math, Rewrite)
  let aiHubOutEl = null;
  let aiHubLastText = '';

  window.__STATRA_AI_HUB_RESULT = function (title, body) {
    if (!aiHubOutEl || !aiHubOutEl.isConnected) return false;
    aiHubLastText = String(body || '');
    aiHubOutEl.textContent = aiHubLastText;
    return true;
  };

  window.__STATRA_OPEN_AI_HUB = function (opts) {
    const sh = ensureShadow();
    if (sh.querySelector('.ai-hub') && !(opts && opts.autoPrompt)) {
      clearOverlay('ai-hub');
      aiHubOutEl = null;
      return;
    }
    clearOverlay('ai-hub');
    clearOverlay('ctx');
    clearOverlay('ext-wrap');

    const box = document.createElement('div');
    box.className = 'ai-hub';

    const hd = document.createElement('div');
    hd.className = 'ai-head';
    const ttl = document.createElement('div');
    ttl.className = 'ai-title';
    const tSpan = document.createElement('span');
    tSpan.textContent = '✨ Statra AI';
    const badge = document.createElement('span');
    badge.className = 'ai-badge';
    badge.textContent = ((opts && opts.provider) || 'AI') + (opts && opts.model ? ' · ' + opts.model : '');
    ttl.appendChild(tSpan);
    ttl.appendChild(badge);

    const hdRight = document.createElement('div');
    hdRight.style.cssText = 'display:flex;gap:6px;align-items:center;';
    const cfgB = document.createElement('button');
    cfgB.className = 'thc-new';
    cfgB.textContent = '⚙ Models';
    cfgB.onclick = () => { clearOverlay('ai-hub'); aiHubOutEl = null; ipc({ cmd: 'open_settings', section: 'extensions' }); };
    const clsB = document.createElement('button');
    clsB.className = 'pop-close';
    clsB.textContent = '✕';
    clsB.onclick = () => { clearOverlay('ai-hub'); aiHubOutEl = null; };
    hdRight.appendChild(cfgB);
    hdRight.appendChild(clsB);
    hd.appendChild(ttl);
    hd.appendChild(hdRight);
    box.appendChild(hd);

    const getPageContext = () => {
      const sel = (window.getSelection && window.getSelection().toString() || '').trim();
      if (sel.length >= 20) return sel.slice(0, 5000);
      return (document.body && document.body.innerText || '').trim().slice(0, 5500);
    };

    const runAction = (prompt, statusMsg) => {
      if (aiHubOutEl) aiHubOutEl.textContent = statusMsg || 'Thinking...';
      aiHubLastText = '';
      ipc({ cmd: 'ask_ai', prompt });
    };

    const chips = document.createElement('div');
    chips.className = 'ai-chips';
    const langSel = document.createElement('select');
    langSel.className = 'tts-sel';
    langSel.style.maxWidth = '110px';
    ['English', 'Hindi', 'Kannada', 'Spanish', 'French', 'German', 'Japanese'].forEach((l) => {
      const o = document.createElement('option'); o.value = l; o.textContent = l; langSel.appendChild(o);
    });

    const actions = [
      ['📝 Summarize', () => runAction('Summarize this webpage clearly in 5 concise bullet points:\n\n' + getPageContext(), 'Summarizing page...')],
      ['💡 Explain Simply', () => runAction('Explain the main concepts of this page in simple, easy-to-understand terms:\n\n' + getPageContext(), 'Simplifying content...')],
      ['✅ Key Notes', () => runAction('Extract key takeaways, definitions, and action items as structured study notes:\n\n' + getPageContext(), 'Extracting study notes...')],
      ['💻 Explain Code/Math', () => runAction('Explain any code, equations, or technical concepts on this page step by step:\n\n' + getPageContext(), 'Analyzing code & math...')],
      ['✍️ Rewrite / Polish', () => runAction('Rewrite and polish this text for clarity, grammar, and conciseness:\n\n' + getPageContext(), 'Polishing text...')],
      ['🌐 Translate', () => runAction('Translate the main content below into natural ' + langSel.value + ':\n\n' + getPageContext(), 'Translating to ' + langSel.value + '...')],
    ];
    actions.forEach(([lbl, fn]) => {
      const c = document.createElement('button');
      c.className = 'ai-chip';
      c.textContent = lbl;
      c.onclick = fn;
      chips.appendChild(c);
    });
    chips.appendChild(langSel);
    box.appendChild(chips);

    const askRow = document.createElement('div');
    askRow.className = 'ai-ask-row';
    const askIn = document.createElement('input');
    askIn.className = 'ai-ask-in';
    askIn.placeholder = 'Ask anything about this page...';
    const askSend = document.createElement('button');
    askSend.className = 'ai-send';
    askSend.textContent = 'Ask';
    const submitAsk = () => {
      const q = askIn.value.trim();
      if (!q) return;
      runAction('Answer this question using the webpage content below.\nQuestion: ' + q + '\n\nPage Content:\n' + getPageContext(), 'Answering "' + q + '"...');
    };
    askSend.onclick = submitAsk;
    askIn.onkeydown = (ev) => { if (ev.key === 'Enter') { ev.preventDefault(); submitAsk(); } };
    askRow.appendChild(askIn);
    askRow.appendChild(askSend);
    box.appendChild(askRow);

    const out = document.createElement('div');
    out.className = 'ai-out';
    out.textContent = 'Pick an action above or ask a question about this page.';
    aiHubOutEl = out;
    box.appendChild(out);

    const ft = document.createElement('div');
    ft.className = 'ai-foot';
    const copyB = document.createElement('button');
    copyB.className = 'thc-new';
    copyB.textContent = '📋 Copy Answer';
    copyB.onclick = () => {
      if (!aiHubLastText) return;
      try { navigator.clipboard.writeText(aiHubLastText); copyB.textContent = '✓ Copied'; setTimeout(() => { copyB.textContent = '📋 Copy Answer'; }, 1200); } catch (_) {}
    };
    const speakB = document.createElement('button');
    speakB.className = 'thc-new';
    speakB.textContent = '🔊 Read Answer';
    speakB.onclick = () => {
      if (aiHubLastText && window.__ZEN_SPEAK_FALLBACK) window.__ZEN_SPEAK_FALLBACK(aiHubLastText);
    };
    ft.appendChild(copyB);
    ft.appendChild(speakB);
    box.appendChild(ft);

    sh.appendChild(box);
    if (opts && opts.autoPrompt) {
      runAction(opts.autoPrompt, opts.autoLabel || 'Thinking...');
    } else {
      setTimeout(() => { try { askIn.focus(); } catch (_) {} }, 30);
    }
  };

  // 9. CORS-Safe Visual Page Preview Thumbnail Generator for Alt+Tab Switcher
  function findHeroImageUrl() {
    try {
      // YouTube watch page thumbnail (high-res, zero CORS issue in <img>)
      if (location.hostname.includes('youtube.com')) {
        const vid = new URLSearchParams(location.search).get('v');
        if (vid) return 'https://i.ytimg.com/vi/' + encodeURIComponent(vid) + '/hqdefault.jpg';
        const ytThumb = document.querySelector('ytd-thumbnail img[src*="ytimg.com"]');
        if (ytThumb && ytThumb.src) return ytThumb.src;
      }
      // OpenGraph / Twitter hero image
      const og = document.querySelector('meta[property="og:image"], meta[name="twitter:image"]');
      if (og && og.content && og.content.startsWith('http')) return og.content;
      // First large visible image on the page
      const imgs = Array.from(document.querySelectorAll('img')).filter((im) => {
        if (!im.src || !im.src.startsWith('http')) return false;
        const r = im.getBoundingClientRect();
        return r.width >= 160 && r.height >= 90 && r.top < window.innerHeight && r.bottom > 0;
      });
      if (imgs[0]) return imgs[0].src;
    } catch (_) {}
    return '';
  }

  function capturePagePreview() {
    try {
      // Internal statra:// pages load via about:blank and render dedicated native cards in the switcher
      if (!location.hostname || location.href === 'about:blank') return;
      const heroUrl = findHeroImageUrl();
      const pageTitle = String(document.title || '').trim().slice(0, 120);
      if (navigator.userAgent && navigator.userAgent.indexOf('Windows') !== -1) {
        const sig = pageTitle + '|' + (heroUrl || '');
        if (window.__zenLastPreviewSig === sig) return;
        window.__zenLastPreviewSig = sig;
        ipc({ cmd: 'tab_preview', preview: '', preview_img: heroUrl || '', title: pageTitle });
        return;
      }

      // Always render a guaranteed-untainted live miniature layout snapshot of the page
      const c = document.createElement('canvas');
      c.width = 320;
      c.height = 180;
      const ctx = c.getContext('2d');
      const bodyStyle = document.body ? getComputedStyle(document.body) : null;
      let bg = (bodyStyle && bodyStyle.backgroundColor) || '#141720';
      if (bg === 'rgba(0, 0, 0, 0)' || bg === 'transparent') bg = '#141720';
      let isDarkBg = true;
      const rgb = bg.match(/\d+/g);
      if (rgb && rgb.length >= 3) {
        const lum = (0.299 * Number(rgb[0]) + 0.587 * Number(rgb[1]) + 0.114 * Number(rgb[2]));
        isDarkBg = lum < 140;
      }
      const fg = isDarkBg ? '#f3f4f6' : '#111827';
      const muted = isDarkBg ? 'rgba(229,231,235,0.72)' : 'rgba(31,41,55,0.75)';

      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, 320, 180);

      // Draw miniature top navigation bar from real header/nav
      const headerEl = document.querySelector('header, nav, .page-head');
      const hBg = headerEl ? getComputedStyle(headerEl).backgroundColor : '';
      ctx.fillStyle = (hBg && hBg !== 'rgba(0, 0, 0, 0)' && hBg !== 'transparent') ? hBg : (isDarkBg ? 'rgba(255,255,255,0.06)' : 'rgba(0,0,0,0.06)');
      ctx.fillRect(0, 0, 320, 24);

      // Draw subtle miniature UI cards/blocks matching visible page sections
      const blocks = Array.from(document.querySelectorAll('main, article, section, .card, ytd-video-renderer, .g')).slice(0, 3);
      blocks.forEach((b, idx) => {
        const r = b.getBoundingClientRect();
        if (r.width > 60 && r.height > 20) {
          const sx = Math.max(10, Math.min(230, (r.left / Math.max(1, window.innerWidth)) * 320));
          const sy = Math.max(32, Math.min(130, 32 + idx * 34));
          const sw = Math.min(300 - sx, Math.max(90, (r.width / Math.max(1, window.innerWidth)) * 296));
          ctx.fillStyle = isDarkBg ? 'rgba(255,255,255,0.05)' : 'rgba(0,0,0,0.05)';
          ctx.fillRect(sx, sy, sw, 26);
        }
      });

      // Render real H1 / title + real visible body text snippet (innerText avoids hidden script/style noise)
      const h1El = document.querySelector('h1, h2');
      const titleLine = String((h1El && h1El.innerText) || pageTitle || location.hostname || 'Tab')
        .trim().replace(/\s+/g, ' ').slice(0, 34);
      ctx.fillStyle = fg;
      ctx.font = 'bold 14px -apple-system, BlinkMacSystemFont, sans-serif';
      ctx.fillText(titleLine, 12, 48);

      const rawText = (document.body && (document.body.innerText || document.body.textContent)) || '';
      const snippet = rawText.trim().replace(/\s+/g, ' ').slice(0, 160);
      ctx.fillStyle = muted;
      ctx.font = '11px -apple-system, BlinkMacSystemFont, sans-serif';
      let line = '', y = 72;
      for (const w of snippet.split(' ')) {
        if ((line + ' ' + w).length > 42) {
          ctx.fillText(line, 12, y);
          line = w;
          y += 16;
          if (y > 148) break;
        } else {
          line = line ? line + ' ' + w : w;
        }
      }
      if (line && y <= 148) ctx.fillText(line, 12, y);

      // Bottom host strip
      ctx.fillStyle = isDarkBg ? 'rgba(0,0,0,0.45)' : 'rgba(0,0,0,0.08)';
      ctx.fillRect(0, 156, 320, 24);
      ctx.fillStyle = isDarkBg ? '#cbd5e1' : '#374151';
      ctx.font = '10.5px -apple-system, BlinkMacSystemFont, sans-serif';
      ctx.fillText(location.hostname.replace(/^www\./, '').slice(0, 38), 12, 171);

      const sig = pageTitle + '|' + (heroUrl || '') + '|' + titleLine + '|' + snippet.slice(0, 32);
      if (window.__zenLastPreviewSig === sig) return;
      window.__zenLastPreviewSig = sig;
      if (document.visibilityState !== 'visible') return;
      const dataUrl = c.toDataURL('image/jpeg', 0.52);
      ipc({ cmd: 'tab_preview', preview: dataUrl || '', preview_img: heroUrl || '', title: pageTitle });
    } catch (_) {}
  }

  let previewTimer = null;
  function schedulePreview(delay) {
    if (document.hidden) return;
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => {
      previewTimer = null;
      if (!document.hidden) {
        if (window.requestIdleCallback) window.requestIdleCallback(() => capturePagePreview(), { timeout: 1200 });
        else capturePagePreview();
      }
    }, delay);
  }

  
  // --- Statra Gestures (Mouse, Touchpad, Rocker, F2) & Quick Notes ---
  let VIV = { mouse_gestures: true, rocker_gestures: false, quick_commands_f2: true };
  let GEST = {
    mouse_enabled: true,
    touchpad_enabled: true,
    pinch_zoom: true,
    touchpad_sensitivity: 45,
    mouse_left: 'back',
    mouse_right: 'forward',
    mouse_up: 'scroll_top',
    mouse_down: 'new_tab',
    mouse_down_right: 'close_tab',
    mouse_left_up: 'reopen_closed_tab',
    mouse_up_down: 'reload',
    mouse_down_up: 'scroll_bottom',
    mouse_right_up: 'toggle_compact',
    touchpad_left: 'back',
    touchpad_right: 'forward',
  };
  window.__ZEN_SET_VIVALDI = function(cfg) { if (cfg) VIV = Object.assign(VIV, cfg); };
  window.__STATRA_SET_GESTURES = function(cfg) { if (cfg) GEST = Object.assign(GEST, cfg); };

  const GESTURE_LABELS = {
    none: 'Disabled',
    back: '← Back',
    forward: 'Forward →',
    reload: '↻ Reload',
    new_tab: '+ New Tab',
    close_tab: '× Close Tab',
    reopen_closed_tab: '↶ Reopen Closed Tab',
    scroll_top: '↑ Scroll to Top',
    scroll_bottom: '↓ Scroll to Bottom',
    toggle_compact: '◧ Toggle Compact Sidebar',
    open_notes: '📝 Quick Notes',
    task_manager: '⚡ Tab Task Manager',
    duplicate_tab: '❐ Duplicate Tab',
    toggle_pin: '📌 Pin / Unpin Tab',
    open_settings: '⚙ Settings',
  };

  function runGestureAction(act) {
    if (!act || act === 'none') return;
    switch (act) {
      case 'back': ipc({ cmd: 'back' }); break;
      case 'forward': ipc({ cmd: 'forward' }); break;
      case 'reload': ipc({ cmd: 'reload' }); break;
      case 'new_tab': ipc({ cmd: 'open_spotlight', new_tab: true }); break;
      case 'close_tab': ipc({ cmd: 'close_active_tab' }); break;
      case 'reopen_closed_tab': ipc({ cmd: 'reopen_closed_tab' }); break;
      case 'scroll_top': window.scrollTo({ top: 0, behavior: 'smooth' }); break;
      case 'scroll_bottom': window.scrollTo({ top: document.documentElement.scrollHeight || 999999, behavior: 'smooth' }); break;
      case 'toggle_compact': ipc({ cmd: 'toggle_compact' }); break;
      case 'open_notes': ipc({ cmd: 'open_quick_notes' }); break;
      case 'task_manager': ipc({ cmd: 'open_task_manager' }); break;
      case 'duplicate_tab': ipc({ cmd: 'duplicate_active_tab' }); break;
      case 'toggle_pin': ipc({ cmd: 'toggle_pin_active' }); break;
      case 'open_settings': ipc({ cmd: 'open_settings', section: 'shortcuts' }); break;
    }
  }

  function showGestureHud(seq, act) {
    const sh = ensureShadow();
    let hud = sh.querySelector('.statra-gest-hud');
    if (!hud) {
      hud = document.createElement('div');
      hud.className = 'statra-gest-hud';
      hud.style.cssText = 'position:fixed;top:50%;left:50%;transform:translate(-50%,-50%);z-index:2147483647;padding:10px 18px;border-radius:14px;background:rgba(15,17,24,0.92);backdrop-filter:blur(16px);border:1px solid rgba(167,139,250,0.45);color:#f9fafb;font:600 13px -apple-system,BlinkMacSystemFont,sans-serif;box-shadow:0 14px 40px rgba(0,0,0,0.55);pointer-events:none;display:flex;align-items:center;gap:10px;';
      sh.appendChild(hud);
    }
    const arrows = seq.replace(/L/g, '←').replace(/R/g, '→').replace(/U/g, '↑').replace(/D/g, '↓');
    hud.textContent = arrows + '  ·  ' + (GESTURE_LABELS[act] || 'Release to cancel');
  }
  function hideGestureHud() {
    clearOverlay('statra-gest-hud');
  }

  function mapMouseGesture(seq) {
    switch (seq) {
      case 'L': return GEST.mouse_left;
      case 'R': return GEST.mouse_right;
      case 'U': return GEST.mouse_up;
      case 'D': return GEST.mouse_down;
      case 'DR': return GEST.mouse_down_right;
      case 'LU': return GEST.mouse_left_up;
      case 'UD': return GEST.mouse_up_down;
      case 'DU': return GEST.mouse_down_up;
      case 'RU': return GEST.mouse_right_up;
      default: return 'none';
    }
  }

  window.addEventListener('keydown', (e) => {
    if (VIV.quick_commands_f2 && e.key === 'F2' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      const tag = (e.target && e.target.tagName) || '';
      if (tag !== 'INPUT' && tag !== 'TEXTAREA' && !(e.target && e.target.isContentEditable)) {
        e.preventDefault();
        ipc({ cmd: 'open_spotlight', new_tab: false });
      }
    }
  }, true);

  let mgActive = false, mgLastX = 0, mgLastY = 0, mgSeq = '', mgMoved = false;
  let btnLeft = false, btnRight = false, suppressCtx = false;

  window.addEventListener('mousedown', (e) => {
    if (e.button === 0) {
      btnLeft = true;
      if (VIV.rocker_gestures && btnRight) {
        e.preventDefault();
        suppressCtx = true;
        ipc({ cmd: 'back' });
        return;
      }
    }
    if (e.button === 2) {
      btnRight = true;
      if (VIV.rocker_gestures && btnLeft) {
        e.preventDefault();
        suppressCtx = true;
        ipc({ cmd: 'forward' });
        return;
      }
      if (GEST.mouse_enabled && VIV.mouse_gestures !== false) {
        mgActive = true;
        mgLastX = e.clientX;
        mgLastY = e.clientY;
        mgSeq = '';
        mgMoved = false;
      }
    }
  }, true);

  window.addEventListener('mousemove', (e) => {
    if (!mgActive) return;
    const dx = e.clientX - mgLastX;
    const dy = e.clientY - mgLastY;
    if (Math.hypot(dx, dy) >= 34) {
      const dir = Math.abs(dx) > Math.abs(dy) ? (dx < 0 ? 'L' : 'R') : (dy < 0 ? 'U' : 'D');
      if (!mgSeq.endsWith(dir) && mgSeq.length < 2) {
        mgSeq += dir;
      }
      mgLastX = e.clientX;
      mgLastY = e.clientY;
      mgMoved = true;
      suppressCtx = true;
      showGestureHud(mgSeq, mapMouseGesture(mgSeq));
    }
  }, true);

  window.addEventListener('mouseup', (e) => {
    if (e.button === 0) btnLeft = false;
    if (e.button === 2) {
      btnRight = false;
      if (mgActive) {
        mgActive = false;
        hideGestureHud();
        if (mgMoved && mgSeq) {
          suppressCtx = true;
          const act = mapMouseGesture(mgSeq);
          runGestureAction(act);
        }
      }
    }
  }, true);

  window.addEventListener('contextmenu', (e) => {
    if (suppressCtx || mgMoved) {
      e.preventDefault();
      e.stopImmediatePropagation();
      suppressCtx = false;
      mgMoved = false;
    }
  }, true);

  // Touchpad two-finger horizontal swipe + pinch-to-zoom
  let tpAccumX = 0, tpTimer = null, tpCooldown = 0;
  function showTpPill(dir, act) {
    const sh = ensureShadow();
    let pill = sh.querySelector('.statra-tp-pill');
    if (!pill) {
      pill = document.createElement('div');
      pill.className = 'statra-tp-pill';
      pill.style.cssText = 'position:fixed;top:50%;transform:translateY(-50%);z-index:2147483647;padding:8px 14px;border-radius:999px;background:rgba(15,17,24,0.92);border:1px solid rgba(124,92,255,0.45);color:#f9fafb;font:600 12.5px -apple-system,BlinkMacSystemFont,sans-serif;box-shadow:0 10px 28px rgba(0,0,0,0.48);pointer-events:none;';
      sh.appendChild(pill);
    }
    pill.style.left = dir < 0 ? '18px' : 'auto';
    pill.style.right = dir > 0 ? '18px' : 'auto';
    pill.textContent = GESTURE_LABELS[act] || (dir < 0 ? '← Back' : 'Forward →');
  }
  function hideTpPill() { clearOverlay('statra-tp-pill'); }

  window.addEventListener('wheel', (e) => {
    if (!GEST.touchpad_enabled || e.ctrlKey || e.shiftKey) return;
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY) * 1.4 && Math.abs(e.deltaX) > 4) {
      // Skip if user is scrolling a horizontally scrollable element
      let el = e.target;
      while (el && el !== document.body && el !== document.documentElement) {
        if (el.scrollWidth > el.clientWidth + 4) {
          const ov = getComputedStyle(el).overflowX;
          if ((ov === 'auto' || ov === 'scroll') && ((e.deltaX > 0 && el.scrollLeft + el.clientWidth < el.scrollWidth - 2) || (e.deltaX < 0 && el.scrollLeft > 2))) {
            return;
          }
        }
        el = el.parentElement;
      }
      const now = Date.now();
      if (now < tpCooldown) return;
      tpAccumX += e.deltaX;
      const thresh = Math.max(40, (100 - (GEST.touchpad_sensitivity || 45)) * 2.2 + 45);
      const act = tpAccumX < 0 ? GEST.touchpad_left : GEST.touchpad_right;
      if (act && act !== 'none' && Math.abs(tpAccumX) > thresh * 0.45) {
        showTpPill(tpAccumX < 0 ? -1 : 1, act);
      }
      if (Math.abs(tpAccumX) >= thresh) {
        const chosen = tpAccumX < 0 ? GEST.touchpad_left : GEST.touchpad_right;
        tpAccumX = 0;
        tpCooldown = now + 520;
        hideTpPill();
        runGestureAction(chosen);
      }
      if (tpTimer) clearTimeout(tpTimer);
      tpTimer = setTimeout(() => { tpAccumX = 0; hideTpPill(); }, 260);
    }
  }, { passive: true });
  window.addEventListener('wheel', (e) => {
    if (!e.ctrlKey || !GEST.pinch_zoom) return;
    if (window.__STATRA_PDF_ZOOM) return;
    if (Math.abs(e.deltaY) >= 4) {
      e.preventDefault();
      const now = Date.now();
      if (now - tpCooldown > 120) {
        tpCooldown = now;
        ipc({ cmd: 'zoom', delta: e.deltaY < 0 ? 0.1 : -0.1 });
      }
    }
  }, { passive: false });

  // Floating Browser Zoom HUD pill (shows on Ctrl++/Ctrl+-/Ctrl+0/Ctrl+Wheel with 1-click 100% reset)
  let zoomHudTimer = null;
  window.__STATRA_SHOW_ZOOM_HUD = function(zoomVal) {
    try {
      if (window.__STATRA_PDF_ZOOM) return;
      const sh = ensureShadow();
      let hud = sh.querySelector('.statra-zoom-hud');
      const pct = Math.round((typeof zoomVal === 'number' ? zoomVal : 1) * 100);
      if (!hud) {
        hud = document.createElement('div');
        hud.className = 'statra-zoom-hud';
        hud.style.cssText = [
          'position:fixed;top:16px;right:18px;z-index:2147483646;pointer-events:auto;',
          'display:flex;align-items:center;gap:4px;padding:5px 8px;border-radius:999px;',
          'background:rgba(18,20,28,0.92);backdrop-filter:blur(20px) saturate(160%);',
          'border:1px solid rgba(255,255,255,0.14);',
          'box-shadow:inset 0 1px 0 rgba(255,255,255,0.08),0 12px 34px rgba(0,0,0,0.52);',
          'color:#f1f3f9;font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;',
          'font-size:12px;transition:opacity 0.18s ease,transform 0.18s ease;'
        ].join('');
        const mkBtn = (txt, title, fn, extra) => {
          const b = document.createElement('button');
          b.type = 'button';
          b.textContent = txt;
          b.title = title;
          b.style.cssText = 'height:26px;min-width:26px;padding:0 6px;border-radius:999px;border:1px solid transparent;background:transparent;color:#f1f3f9;font-size:12.5px;font-weight:600;cursor:pointer;display:inline-flex;align-items:center;justify-content:center;' + (extra || '');
          b.onmouseenter = () => { if (!b.dataset.hi) b.style.background = 'rgba(255,255,255,0.12)'; };
          b.onmouseleave = () => { if (!b.dataset.hi) b.style.background = b.dataset.baseBg || 'transparent'; };
          b.onclick = (ev) => { ev.stopPropagation(); fn(); };
          return b;
        };
        const bOut = mkBtn('−', 'Zoom Out (Ctrl+-)', () => ipc({ cmd: 'zoom', delta: -0.1 }));
        const lbl = document.createElement('span');
        lbl.className = 'sz-pct';
        lbl.title = 'Click to reset to 100% (Ctrl+0)';
        lbl.style.cssText = 'min-width:44px;text-align:center;font-weight:600;font-variant-numeric:tabular-nums;cursor:pointer;padding:2px 4px;border-radius:6px;';
        lbl.onclick = (ev) => { ev.stopPropagation(); ipc({ cmd: 'zoom', delta: -99 }); };
        const bIn = mkBtn('+', 'Zoom In (Ctrl++)', () => ipc({ cmd: 'zoom', delta: 0.1 }));
        const sep = document.createElement('span');
        sep.style.cssText = 'width:1px;height:16px;background:rgba(255,255,255,0.13);margin:0 3px;';
        const bReset = mkBtn('100%', 'Reset to 100% (Ctrl+0)', () => ipc({ cmd: 'zoom', delta: -99 }), 'font-size:11.5px;padding:0 9px;background:rgba(255,255,255,0.07);border-color:rgba(255,255,255,0.12);');
        bReset.className = 'sz-reset';
        bReset.dataset.baseBg = 'rgba(255,255,255,0.07)';
        hud.appendChild(bOut);
        hud.appendChild(lbl);
        hud.appendChild(bIn);
        hud.appendChild(sep);
        hud.appendChild(bReset);
        hud.onmouseenter = () => { if (zoomHudTimer) clearTimeout(zoomHudTimer); };
        hud.onmouseleave = () => {
          if (zoomHudTimer) clearTimeout(zoomHudTimer);
          zoomHudTimer = setTimeout(() => { if (hud) hud.style.opacity = '0'; setTimeout(() => { if (hud && hud.style.opacity === '0') hud.remove(); }, 200); }, 1800);
        };
        sh.appendChild(hud);
      }
      const lbl = hud.querySelector('.sz-pct');
      const bReset = hud.querySelector('.sz-reset');
      if (lbl) lbl.textContent = pct + '%';
      if (bReset) {
        if (pct !== 100) {
          bReset.dataset.hi = '1';
          bReset.style.background = 'rgba(139,92,246,0.32)';
          bReset.style.borderColor = 'rgba(167,139,250,0.5)';
          bReset.style.color = '#ede9fe';
        } else {
          delete bReset.dataset.hi;
          bReset.style.background = 'rgba(255,255,255,0.07)';
          bReset.style.borderColor = 'rgba(255,255,255,0.12)';
          bReset.style.color = '#9ca3af';
        }
      }
      hud.style.opacity = '1';
      hud.style.transform = 'translateY(0)';
      if (zoomHudTimer) clearTimeout(zoomHudTimer);
      zoomHudTimer = setTimeout(() => {
        if (!hud) return;
        hud.style.opacity = '0';
        hud.style.transform = 'translateY(-4px)';
        setTimeout(() => { if (hud && hud.style.opacity === '0') hud.remove(); }, 200);
      }, 2600);
    } catch (_) {}
  };

  // Floating Quick Notes Scratchpad (Alt+N)
  window.__STATRA_TOGGLE_NOTES = function(initialText) {
    const sh = ensureShadow();
    const existing = sh.querySelector('.statra-notes-wrap');
    if (existing) { existing.remove(); return; }
    const box = document.createElement('div');
    box.className = 'statra-notes-wrap';
    box.style.cssText = 'position:fixed;right:18px;bottom:18px;width:330px;height:310px;z-index:2147483647;background:rgba(16,18,26,0.97);backdrop-filter:blur(18px);border:1px solid rgba(255,255,255,0.14);border-radius:14px;box-shadow:0 22px 60px rgba(0,0,0,0.72);display:flex;flex-direction:column;overflow:hidden;pointer-events:auto;color:#f3f4f6;font-family:-apple-system,BlinkMacSystemFont,Segoe UI,sans-serif;';

    const head = document.createElement('div');
    head.style.cssText = 'display:flex;align-items:center;justify-content:space-between;padding:10px 12px;border-bottom:1px solid rgba(255,255,255,0.08);background:rgba(255,255,255,0.03);';
    const title = document.createElement('span');
    title.style.cssText = 'font-weight:700;font-size:12.5px;color:#fff;';
    title.textContent = 'Statra Quick Notes (Alt+N)';
    const acts = document.createElement('div');
    acts.style.cssText = 'display:flex;gap:6px;align-items:center;';
    const mkBtn = (txt, fn) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = txt;
      b.style.cssText = 'padding:3px 8px;border-radius:7px;border:1px solid rgba(255,255,255,0.12);background:rgba(255,255,255,0.06);color:#e5e7eb;font-size:11px;cursor:pointer;';
      b.onclick = fn;
      return b;
    };
    const ta = document.createElement('textarea');
    ta.value = typeof initialText === 'string' ? initialText : '';
    ta.placeholder = 'Jot down links, reminders, or ideas... (auto-saved in Statra)';
    ta.style.cssText = 'flex:1;width:100%;box-sizing:border-box;padding:11px 12px;background:transparent;border:none;outline:none;resize:none;color:#f3f4f6;font-size:12.5px;line-height:1.5;font-family:inherit;';

    const foot = document.createElement('div');
    foot.style.cssText = 'display:flex;align-items:center;justify-content:space-between;padding:6px 12px;border-top:1px solid rgba(255,255,255,0.07);font-size:10.5px;color:#9ca3af;';
    const stat = document.createElement('span');
    const saved = document.createElement('span');
    saved.textContent = 'Saved';
    const updateStat = () => {
      const words = ta.value.trim() ? ta.value.trim().split(/\s+/).length : 0;
      stat.textContent = words + ' words · ' + ta.value.length + ' chars';
    };
    updateStat();

    let saveT = null;
    ta.addEventListener('input', () => {
      updateStat();
      saved.textContent = 'Saving...';
      if (saveT) clearTimeout(saveT);
      saveT = setTimeout(() => {
        ipc({ cmd: 'save_quick_notes', text: ta.value });
        saved.textContent = 'Saved';
      }, 350);
    });

    acts.appendChild(mkBtn('Copy', () => {
      try { navigator.clipboard.writeText(ta.value); } catch (_) {}
      saved.textContent = 'Copied!';
    }));
    acts.appendChild(mkBtn('Clear', () => {
      ta.value = '';
      updateStat();
      ipc({ cmd: 'save_quick_notes', text: '' });
      saved.textContent = 'Cleared';
    }));
    acts.appendChild(mkBtn('×', () => {
      ipc({ cmd: 'save_quick_notes', text: ta.value });
      box.remove();
    }));

    head.appendChild(title);
    head.appendChild(acts);
    foot.appendChild(stat);
    foot.appendChild(saved);
    box.appendChild(head);
    box.appendChild(ta);
    box.appendChild(foot);
    sh.appendChild(box);
    setTimeout(() => ta.focus(), 20);
  };

  // --- Glance Hover Preview (frosted glass design + smooth coming-out spring animation) ---
  function formatGlanceUrl(raw) {
    try {
      let target = raw || '';
      const parsed = new URL(target);
      if (parsed.hostname.includes('youtube.com') && parsed.pathname === '/redirect' && parsed.searchParams.get('q')) {
        target = parsed.searchParams.get('q');
      }
      const u = new URL(target);
      const path = (u.pathname === '/' ? '' : u.pathname) + (u.search ? u.search.slice(0, 32) : '');
      return { host: u.hostname.replace(/^www\./, ''), path };
    } catch (_) {
      return { host: raw || 'Preview', path: '' };
    }
  }

  window.__ZEN_GLANCE_BACKDROP = function(open, url) {
    let bd = document.getElementById('__zen_glance_backdrop');
    if (!open) {
      if (bd) {
        bd.classList.add('__glance_closing');
        setTimeout(() => { try { bd.remove(); } catch (_) {} }, 210);
      }
      return;
    }
    if (!document.getElementById('__zen_glance_style')) {
      const st = document.createElement('style');
      st.id = '__zen_glance_style';
      st.textContent = `
        @keyframes __glanceBgIn { from { opacity: 0; backdrop-filter: blur(0px); } to { opacity: 1; backdrop-filter: blur(12px) saturate(140%); } }
        @keyframes __glanceBgOut { from { opacity: 1; } to { opacity: 0; } }
        @keyframes __glanceBarPop {
          0% { opacity: 0; transform: translateY(-14px) scale(0.92); }
          65% { opacity: 1; transform: translateY(2px) scale(1.015); }
          100% { opacity: 1; transform: translateY(0) scale(1); }
        }
        @keyframes __glanceCardPop {
          0% { opacity: 0; transform: translateY(24px) scale(0.88); }
          65% { opacity: 1; transform: translateY(-3px) scale(1.01); }
          100% { opacity: 1; transform: translateY(0) scale(1); }
        }
        @keyframes __glanceCardOut {
          from { opacity: 1; transform: translateY(0) scale(1); }
          to { opacity: 0; transform: translateY(14px) scale(0.92); }
        }
        #__zen_glance_backdrop {
          position: fixed; inset: 0; z-index: 2147483640;
          background: radial-gradient(circle at 50% 45%, rgba(18, 22, 36, 0.58), rgba(4, 6, 12, 0.80));
          backdrop-filter: blur(12px) saturate(140%); -webkit-backdrop-filter: blur(12px) saturate(140%);
          display: flex; flex-direction: column; align-items: center; justify-content: flex-start;
          font-family: system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
          animation: __glanceBgIn 0.28s cubic-bezier(0.22, 1, 0.36, 1) forwards;
        }
        #__zen_glance_backdrop.__glance_closing {
          animation: __glanceBgOut 0.2s ease forwards;
        }
        #__zen_glance_bar {
          margin-top: 12px; display: flex; align-items: center; gap: 10px;
          padding: 6px 8px 6px 14px; border-radius: 999px;
          background: linear-gradient(135deg, rgba(22, 25, 40, 0.94), rgba(14, 17, 28, 0.96));
          border: 1px solid rgba(255, 255, 255, 0.16);
          box-shadow: 0 14px 38px rgba(0, 0, 0, 0.55), 0 0 0 1px rgba(139, 92, 246, 0.18), inset 0 1px 0 rgba(255, 255, 255, 0.12);
          color: #f4f4f5; font-size: 12px;
          animation: __glanceBarPop 0.38s cubic-bezier(0.22, 1, 0.36, 1) forwards;
        }
        #__zen_glance_backdrop.__glance_closing #__zen_glance_bar,
        #__zen_glance_backdrop.__glance_closing #__zen_glance_frame {
          animation: __glanceCardOut 0.2s ease forwards;
        }
        #__zen_glance_dot {
          width: 8px; height: 8px; border-radius: 50%;
          background: linear-gradient(135deg, #34d399, #a78bfa);
          box-shadow: 0 0 10px rgba(167, 139, 250, 0.7); flex-shrink: 0;
        }
        #__zen_glance_url {
          max-width: 44vw; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
          display: flex; align-items: center; gap: 4px;
        }
        #__zen_glance_url .gh { font-weight: 600; color: #fff; }
        #__zen_glance_url .gp { color: rgba(228, 228, 231, 0.56); font-size: 11.5px; }
        .__glance_btn {
          border: none; border-radius: 999px; padding: 5px 12px; cursor: pointer;
          font-size: 11.5px; font-weight: 600; transition: transform 0.16s ease, background 0.16s ease, box-shadow 0.16s ease;
        }
        .__glance_btn:hover { transform: translateY(-1px); }
        .__glance_btn:active { transform: scale(0.96); }
        .__glance_open {
          background: linear-gradient(135deg, rgba(139, 92, 246, 0.35), rgba(52, 211, 153, 0.26));
          color: #fff; border: 1px solid rgba(196, 181, 253, 0.32);
          box-shadow: 0 4px 14px rgba(139, 92, 246, 0.22);
        }
        .__glance_open:hover {
          background: linear-gradient(135deg, rgba(139, 92, 246, 0.52), rgba(52, 211, 153, 0.38));
          box-shadow: 0 6px 18px rgba(139, 92, 246, 0.35);
        }
        .__glance_close {
          background: rgba(255, 255, 255, 0.08); color: #fda4af;
          border: 1px solid rgba(251, 113, 133, 0.22);
        }
        .__glance_close:hover { background: rgba(239, 68, 68, 0.28); color: #fff; }
        #__zen_glance_frame {
          position: fixed;
          top: 56px; bottom: 28px; left: 7.5%; right: 7.5%;
          border-radius: 16px; pointer-events: none;
          border: 1px solid rgba(255, 255, 255, 0.14);
          box-shadow: 0 28px 80px rgba(0, 0, 0, 0.68), 0 0 0 1px rgba(139, 92, 246, 0.22), 0 0 42px rgba(139, 92, 246, 0.14);
          background: rgba(12, 14, 22, 0.35);
          animation: __glanceCardPop 0.4s cubic-bezier(0.22, 1, 0.36, 1) forwards;
        }
        #__zen_glance_backdrop.__glance_ext_mode {
          background: rgba(0, 0, 0, 0.14) !important;
          backdrop-filter: none !important;
          -webkit-backdrop-filter: none !important;
          align-items: flex-start !important;
        }
        #__zen_glance_backdrop.__glance_ext_mode #__zen_glance_bar {
          margin-top: 8px; margin-left: 12px; width: 390px; box-sizing: border-box;
          justify-content: space-between; border-radius: 12px 12px 0 0;
          padding: 7px 10px 7px 12px;
        }
        #__zen_glance_backdrop.__glance_ext_mode #__zen_glance_url {
          max-width: 210px;
        }
        #__zen_glance_backdrop.__glance_ext_mode #__zen_glance_frame {
          top: 46px; left: 12px; right: auto; bottom: auto;
          width: 390px; height: min(580px, calc(100vh - 60px));
          border-radius: 0 0 14px 14px;
          background: rgba(16, 18, 26, 0.96);
          box-shadow: 0 20px 56px rgba(0, 0, 0, 0.65), 0 0 0 1px rgba(255, 255, 255, 0.12);
        }
      `;
      (document.head || document.documentElement).appendChild(st);
    }
    if (!bd) {
      bd = document.createElement('div');
      bd.id = '__zen_glance_backdrop';
      const frame = document.createElement('div');
      frame.id = '__zen_glance_frame';
      const bar = document.createElement('div');
      bar.id = '__zen_glance_bar';
      const dot = document.createElement('span');
      dot.id = '__zen_glance_dot';
      const uSpan = document.createElement('span');
      uSpan.id = '__zen_glance_url';
      const btnOpen = document.createElement('button');
      btnOpen.className = '__glance_btn __glance_open';
      btnOpen.textContent = '↗ Open Full Tab';
      btnOpen.onclick = (ev) => { ev.stopPropagation(); ipc({ cmd: 'promote_glance_to_tab' }); };
      const btnClose = document.createElement('button');
      btnClose.className = '__glance_btn __glance_close';
      btnClose.textContent = '✕ Close';
      btnClose.onclick = (ev) => { ev.stopPropagation(); ipc({ cmd: 'close_glance' }); };
      bar.appendChild(dot);
      bar.appendChild(uSpan);
      bar.appendChild(btnOpen);
      bar.appendChild(btnClose);
      bd.appendChild(frame);
      bd.appendChild(bar);
      bd.addEventListener('click', (ev) => { if (ev.target === bd) ipc({ cmd: 'close_glance' }); });
      document.documentElement.appendChild(bd);
    }
    bd.classList.remove('__glance_closing');
    const isExtPop = typeof url === 'string' && (url.startsWith('chrome-extension://') || url.startsWith('edge-extension://') || url.includes('__statra_ext='));
    bd.classList.toggle('__glance_ext_mode', isExtPop);
    const sp = document.getElementById('__zen_glance_url');
    if (sp) {
      const info = formatGlanceUrl(url || '');
      sp.innerHTML = '';
      const h = document.createElement('span');
      h.className = 'gh';
      h.textContent = info.host;
      sp.appendChild(h);
      if (info.path) {
        const pt = document.createElement('span');
        pt.className = 'gp';
        pt.textContent = info.path;
        sp.appendChild(pt);
      }
    }
  };

  // --- Built-in Return YouTube Dislike + Black-Video Player Watchdog ---
  if (/(^|\.)youtube\.com$/i.test(location.hostname || '')) {
    const __rydCache = new Map();
    let __ytWatchdogTimer = null;

    function fmtCompact(n) {
      const num = Number(n) || 0;
      if (num >= 1000000) return (num / 1000000).toFixed(num >= 10000000 ? 0 : 1).replace(/\.0$/, '') + 'M';
      if (num >= 1000) return (num / 1000).toFixed(num >= 10000 ? 0 : 1).replace(/\.0$/, '') + 'K';
      return String(num);
    }

    function getYtVideoId() {
      try {
        const u = new URL(location.href);
        if (u.pathname === '/watch') return u.searchParams.get('v') || '';
        const m = u.pathname.match(/^\/shorts\/([a-zA-Z0-9_-]{11})/);
        return m ? m[1] : '';
      } catch (_) { return ''; }
    }

    function findDislikeButton() {
      return (
        document.querySelector('dislike-button-view-model button') ||
        document.querySelector('#segmented-dislike-button button') ||
        document.querySelector('ytd-segmented-like-dislike-button-renderer dislike-button-view-model button') ||
        document.querySelector('#top-level-buttons-computed ytd-toggle-button-renderer:nth-child(2) button')
      );
    }

    function renderDislikeUi(data) {
      const btn = findDislikeButton();
      if (!btn || !data) return false;
      const countText = fmtCompact(data.dislikes);
      let span = btn.querySelector('.__statra_ryd_count');
      if (!span) {
        span = document.createElement('span');
        span.className = '__statra_ryd_count';
        span.style.cssText = 'margin-left:6px;font-size:14px;font-weight:500;line-height:1;letter-spacing:0.01em;';
        btn.style.width = 'auto';
        btn.style.paddingRight = '14px';
        btn.appendChild(span);
      }
      span.textContent = countText;
      btn.title = (data.dislikes || 0).toLocaleString() + ' dislikes (' + Math.round((data.rating || 0) * 20) + '% liked)';

      const pill = btn.closest('ytd-segmented-like-dislike-button-renderer, segmented-like-dislike-button-view-model');
      if (pill) {
        pill.style.position = 'relative';
        let bar = pill.querySelector('.__statra_ryd_bar');
        if (!bar) {
          bar = document.createElement('div');
          bar.className = '__statra_ryd_bar';
          bar.style.cssText = 'position:absolute;left:12px;right:12px;bottom:-5px;height:2.5px;border-radius:99px;background:rgba(255,255,255,0.18);overflow:hidden;pointer-events:none;';
          const fill = document.createElement('div');
          fill.className = '__statra_ryd_fill';
          fill.style.cssText = 'height:100%;background:linear-gradient(90deg,#f4f4f5,#a78bfa);border-radius:99px;transition:width 0.35s ease;';
          bar.appendChild(fill);
          pill.appendChild(bar);
        }
        const total = (Number(data.likes) || 0) + (Number(data.dislikes) || 0);
        const pct = total > 0 ? Math.max(2, Math.min(100, (Number(data.likes) / total) * 100)) : 50;
        const fill = bar.querySelector('.__statra_ryd_fill');
        if (fill) fill.style.width = pct.toFixed(1) + '%';
      }
      return true;
    }

    async function refreshDislikes() {
      const vid = getYtVideoId();
      if (!vid) return;
      if (__rydCache.has(vid)) {
        renderDislikeUi(__rydCache.get(vid));
        return;
      }
      try {
        const res = await fetch('https://returnyoutubedislikeapi.com/votes?videoId=' + encodeURIComponent(vid));
        if (!res.ok) return;
        const data = await res.json();
        __rydCache.set(vid, data);
        if (getYtVideoId() === vid) {
          if (!renderDislikeUi(data)) {
            setTimeout(() => renderDislikeUi(data), 500);
            setTimeout(() => renderDislikeUi(data), 1400);
          }
        }
      } catch (_) {}
    }

    function scheduleYtVideoWatchdog() {
      if (__ytWatchdogTimer) clearTimeout(__ytWatchdogTimer);
      const vid = getYtVideoId();
      if (!vid || location.pathname !== '/watch') return;
      __ytWatchdogTimer = setTimeout(() => {
        try {
          if (getYtVideoId() !== vid) return;
          const v = document.querySelector('#movie_player video.html5-main-video');
          const mp = document.getElementById('movie_player');
          if (v && v.readyState === 0 && v.networkState === 0 && mp && typeof mp.loadVideoById === 'function') {
            mp.loadVideoById(vid);
          }
        } catch (_) {}
      }, 2600);
    }

    const onYtNav = () => {
      setTimeout(refreshDislikes, 350);
      setTimeout(refreshDislikes, 1200);
      scheduleYtVideoWatchdog();
    };
    window.addEventListener('yt-navigate-finish', onYtNav);
    window.addEventListener('yt-page-data-updated', () => setTimeout(refreshDislikes, 300));
    window.addEventListener('load', onYtNav);
    setTimeout(onYtNav, 800);
  }

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
      if (shadow && shadow.querySelector('.app-menu-wrap')) {
        e.preventDefault();
        clearOverlay('app-menu-wrap');
        return;
      }
      if (document.getElementById('__zen_glance_backdrop') || window.__ZEN_IS_GLANCE) {
        e.preventDefault();
        ipc({ cmd: 'close_glance' });
      }
    }
  }, true);

  document.addEventListener('click', (e) => {
    if (e.defaultPrevented || e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (!a) return;
    const href = a.href || '';
    if (!href.startsWith('http://') && !href.startsWith('https://')) return;
    const isTargetBlank = (a.getAttribute('target') || '').toLowerCase() === '_blank';
    if (e.altKey || isTargetBlank) {
      e.preventDefault();
      e.stopPropagation();
      ipc({ cmd: 'open_glance', url: href });
    }
  }, true);

  window.__ZEN_CAPTURE_PREVIEW = capturePagePreview;
  window.addEventListener('load', () => schedulePreview(1200), { once: true });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) schedulePreview(400); });

  // Frameless top-right hover window controls (for Vertical / Zen Mode & fullscreen pages)
  (function __statraHoverWinCtrls() {
    if (window.top !== window) return;
    let pill = null;
    let host = null;
    let overPill = false;
    let hideTimer = null;

    function setShown(show) {
      if (!pill) return;
      if (show) {
        if (hideTimer) { clearTimeout(hideTimer); hideTimer = null; }
        pill.style.opacity = '1';
        pill.style.transform = 'translateY(0)';
        pill.style.pointerEvents = 'auto';
      } else {
        if (hideTimer) clearTimeout(hideTimer);
        hideTimer = setTimeout(() => {
          if (overPill || !pill) return;
          pill.style.opacity = '0';
          pill.style.transform = 'translateY(-6px)';
          pill.style.pointerEvents = 'none';
        }, 140);
      }
    }

    let hoverWcEnabled = true;
    window.__STATRA_SET_HOVER_WC = function (enabled) {
      hoverWcEnabled = Boolean(enabled);
      if (!hoverWcEnabled) {
        overPill = false;
        const existing = document.getElementById('statra-hover-wc');
        if (existing) existing.remove();
        host = null;
        pill = null;
      } else {
        mount();
      }
    };

    function mount() {
      if (!hoverWcEnabled) return;
      const root = document.documentElement || document.body;
      if (!root) return;
      if (document.getElementById('statra-hover-wc')) return;
      host = document.createElement('div');
      host.id = 'statra-hover-wc';
      host.style.cssText = 'position:fixed;top:0;right:6px;width:120px;height:36px;z-index:2147483647;display:flex;align-items:flex-start;justify-content:flex-end;padding:4px 4px 0 0;pointer-events:none;';
      pill = document.createElement('div');
      pill.style.cssText = 'display:flex;align-items:center;gap:3px;padding:4px 5px;border-radius:10px;background:rgba(15,16,24,0.92);border:1px solid rgba(255,255,255,0.16);backdrop-filter:blur(12px);box-shadow:0 8px 24px rgba(0,0,0,0.55);opacity:0;transform:translateY(-6px);transition:opacity 0.16s ease,transform 0.16s ease;pointer-events:none;';
      const mkBtn = (txt, title, cmd, danger) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.textContent = txt;
        b.title = title;
        b.style.cssText = 'width:28px;height:24px;border:none;border-radius:7px;background:transparent;color:#f3f4f8;font-size:12.5px;line-height:1;cursor:pointer;display:inline-flex;align-items:center;justify-content:center;font-family:system-ui,sans-serif;';
        b.onmouseenter = () => { b.style.background = danger ? '#e11d48' : 'rgba(255,255,255,0.16)'; };
        b.onmouseleave = () => { b.style.background = 'transparent'; };
        b.onclick = (e) => { e.preventDefault(); e.stopPropagation(); ipc({ cmd }); };
        return b;
      };
      pill.appendChild(mkBtn('\u2014', 'Minimize', 'window_minimize', false));
      pill.appendChild(mkBtn('\u25a2', 'Maximize / Restore', 'window_toggle_maximize', false));
      pill.appendChild(mkBtn('\u2715', 'Close', 'window_close', true));
      pill.onmouseenter = () => { overPill = true; setShown(true); };
      pill.onmouseleave = () => { overPill = false; setShown(false); };
      host.appendChild(pill);
      root.appendChild(host);
    }

    window.addEventListener('mousemove', (e) => {
      if (!hoverWcEnabled) return;
      if (!document.getElementById('statra-hover-wc')) mount();
      const inZone = e.clientY <= 6 && e.clientX >= (window.innerWidth - 110);
      if (inZone || overPill) setShown(true);
      else if (pill && pill.style.opacity === '1') setShown(false);
    }, true);

    window.addEventListener('mouseleave', () => {
      overPill = false;
      setShown(false);
    });

    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount);
    else mount();
    setTimeout(mount, 500);
  })();

  // Lightweight YouTube ad-overlay cleaner & instant ad skipper (zero polling, zero scroll lag)
  (function __statraYtAdCleaner() {
    if (window.top !== window) return;
    const h = (location.hostname || '').toLowerCase();
    if (!h.endsWith('youtube.com') && h !== 'youtu.be') return;

    function injectYtCss() {
      if (document.getElementById('__statra_yt_ad_css')) return;
      const st = document.createElement('style');
      st.id = '__statra_yt_ad_css';
      st.textContent = [
        '.ytp-ad-overlay-container, .ytp-ad-player-overlay, .ytp-ad-player-overlay-layout,',
        '.ytp-ad-module, .ytp-ad-message-container, .ytp-ad-action-interstitial,',
        '.video-ads, ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer,',
        'ytd-banner-promo-renderer, #masthead-ad, #player-ads,',
        'ytd-enforcement-message-view-model, tp-yt-paper-dialog:has(ytd-enforcement-message-view-model)',
        '{ display: none !important; visibility: hidden !important; pointer-events: none !important; }'
      ].join(' ');
      (document.head || document.documentElement).appendChild(st);
    }

    function clearActiveAd(player) {
      if (!player) return;
      if (!player.classList.contains('ad-showing') && !player.classList.contains('ad-interrupting')) return;
      const skip = player.querySelector('.ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern');
      if (skip) skip.click();
      const vid = player.querySelector('video');
      if (vid) {
        vid.muted = true;
        if (Number.isFinite(vid.duration) && vid.duration > 0 && vid.currentTime < vid.duration - 0.1) {
          vid.currentTime = vid.duration;
        }
      }
    }

    function attachObserver() {
      injectYtCss();
      const player = document.querySelector('.html5-video-player');
      if (!player || player.__statraAdObs) return;
      player.__statraAdObs = true;
      clearActiveAd(player);
      const obs = new MutationObserver(() => clearActiveAd(player));
      obs.observe(player, { attributes: true, attributeFilter: ['class'] });
    }

    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', attachObserver);
    else attachObserver();
    window.addEventListener('yt-navigate-finish', attachObserver);
    setTimeout(attachObserver, 1200);
  })();

  // Track installed extensions so Chrome Web Store & Firefox Add-ons show "Already Installed"
  window.__STATRA_INSTALLED_EXTS = window.__STATRA_INSTALLED_EXTS || [];
  function statraIsExtInstalled(idOrSlug, title) {
    const list = Array.isArray(window.__STATRA_INSTALLED_EXTS) ? window.__STATRA_INSTALLED_EXTS : [];
    const key = (idOrSlug || '').toLowerCase().trim();
    const tLow = (title || '').toLowerCase().trim();
    return list.some(e => {
      const sid = (e.source_id || '').toLowerCase();
      const dir = (e.install_dir || '').toLowerCase();
      const nm = (e.name || '').toLowerCase();
      if (key && (sid === key || dir.includes(key))) return true;
      if (tLow && tLow.length >= 4 && nm && (nm === tLow || nm.includes(tLow) || tLow.includes(nm))) return true;
      return false;
    });
  }
  window.__STATRA_SET_INSTALLED_EXTS = function (list) {
    window.__STATRA_INSTALLED_EXTS = Array.isArray(list) ? list : [];
    if (window.__statraSyncCwsBtn) window.__statraSyncCwsBtn();
    if (window.__statraSyncAmoBtn) window.__statraSyncAmoBtn();
  };

  // Chrome Web Store direct CRX installer button (shows Already Installed badge when installed)
  (function initStatraWebStoreInstaller() {
    if (!/(^|\.)chromewebstore\.google\.com$/i.test(location.hostname)) return;
    if (window.__statraCwsInit) return;
    window.__statraCwsInit = true;
    const BTN_ID = '__statra_cws_install_btn';
    function getExtId() {
      const m = location.pathname.match(/\/detail\/(?:[^\/]+\/)?([a-p]{32})(?:\/|$)/i);
      return m ? m[1] : null;
    }
    function syncBtn() {
      const extId = getExtId();
      let btn = document.getElementById(BTN_ID);
      if (!extId) {
        if (btn) btn.remove();
        return;
      }
      if (!btn) {
        btn = document.createElement('button');
        btn.id = BTN_ID;
        btn.type = 'button';
        (document.body || document.documentElement).appendChild(btn);
      }
      const h1 = document.querySelector('h1');
      const title = (h1 && h1.textContent ? h1.textContent.trim() : document.title || extId).slice(0, 80);
      const installed = statraIsExtInstalled(extId, title);
      if (installed) {
        btn.style.cssText = 'position:fixed;right:20px;bottom:20px;z-index:2147483645;padding:10px 16px;border-radius:12px;border:1px solid rgba(52,211,153,0.55);background:rgba(16,42,33,0.95);color:#86efac;font:600 13px/1.2 -apple-system,Segoe UI,sans-serif;cursor:pointer;box-shadow:0 10px 28px rgba(0,0,0,0.45);backdrop-filter:blur(12px);';
        btn.textContent = '✓ Already Installed in Statra';
        btn.onclick = () => { if (window.ipc) window.ipc.postMessage(JSON.stringify({ cmd: 'open_ext_panel' })); };
      } else {
        btn.style.cssText = 'position:fixed;right:20px;bottom:20px;z-index:2147483645;padding:10px 16px;border-radius:12px;border:1px solid rgba(167,139,250,0.45);background:rgba(20,18,32,0.92);color:#fff;font:600 13px/1.2 -apple-system,Segoe UI,sans-serif;cursor:pointer;box-shadow:0 10px 28px rgba(0,0,0,0.45);backdrop-filter:blur(12px);transition:transform .15s ease,background .15s ease';
        btn.textContent = '+ Install in Statra';
        btn.onclick = () => {
          const idNow = getExtId();
          if (!idNow || !window.ipc) return;
          btn.textContent = 'Downloading CRX…';
          window.ipc.postMessage(JSON.stringify({ cmd: 'install_web_store_extension', ext_id: idNow, title: title }));
          setTimeout(syncBtn, 4500);
        };
      }
    }
    window.__statraSyncCwsBtn = syncBtn;
    const start = () => {
      syncBtn();
      let lastHref = location.href;
      const mo = new MutationObserver(() => {
        if (location.href !== lastHref || !document.getElementById(BTN_ID)) {
          lastHref = location.href;
          syncBtn();
        }
      });
      if (document.body) mo.observe(document.body, { childList: true, subtree: true });
    };
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true });
    else start();
  })();

  // Firefox Add-ons (addons.mozilla.org) direct XPI installer button (shows Already Installed badge)
  (function initStatraFirefoxAddonInstaller() {
    if (!/(^|\.)addons\.mozilla\.org$/i.test(location.hostname)) return;
    if (window.__statraAmoInit) return;
    window.__statraAmoInit = true;
    const BTN_ID = '__statra_amo_install_btn';
    function getSlug() {
      const m = location.pathname.match(/\/addon\/([^\/?#]+)/i);
      return m ? m[1] : null;
    }
    function syncBtn() {
      const slug = getSlug();
      let btn = document.getElementById(BTN_ID);
      if (!slug) {
        if (btn) btn.remove();
        return;
      }
      if (!btn) {
        btn = document.createElement('button');
        btn.id = BTN_ID;
        btn.type = 'button';
        (document.body || document.documentElement).appendChild(btn);
      }
      const h1 = document.querySelector('h1');
      const title = (h1 && h1.textContent ? h1.textContent.trim() : document.title || slug).slice(0, 80);
      const installed = statraIsExtInstalled(slug, title);
      if (installed) {
        btn.style.cssText = 'position:fixed;right:20px;bottom:20px;z-index:2147483645;padding:10px 16px;border-radius:12px;border:1px solid rgba(52,211,153,0.55);background:rgba(16,42,33,0.95);color:#86efac;font:600 13px/1.2 -apple-system,Segoe UI,sans-serif;cursor:pointer;box-shadow:0 10px 28px rgba(0,0,0,0.45);backdrop-filter:blur(12px);';
        btn.textContent = '✓ Already Installed in Statra';
        btn.onclick = () => { if (window.ipc) window.ipc.postMessage(JSON.stringify({ cmd: 'open_ext_panel' })); };
      } else {
        btn.style.cssText = 'position:fixed;right:20px;bottom:20px;z-index:2147483645;padding:10px 16px;border-radius:12px;border:1px solid rgba(167,139,250,0.45);background:rgba(20,18,32,0.92);color:#fff;font:600 13px/1.2 -apple-system,Segoe UI,sans-serif;cursor:pointer;box-shadow:0 10px 28px rgba(0,0,0,0.45);backdrop-filter:blur(12px);transition:transform .15s ease,background .15s ease';
        btn.textContent = '+ Install in Statra';
        btn.onclick = () => {
          const slugNow = getSlug();
          if (!slugNow || !window.ipc) return;
          btn.textContent = 'Downloading XPI…';
          window.ipc.postMessage(JSON.stringify({ cmd: 'install_firefox_addon', slug: slugNow, title: title }));
          setTimeout(syncBtn, 4500);
        };
      }
    }
    window.__statraSyncAmoBtn = syncBtn;
    const start = () => {
      syncBtn();
      let lastHref = location.href;
      const mo = new MutationObserver(() => {
        if (location.href !== lastHref || !document.getElementById(BTN_ID)) {
          lastHref = location.href;
          syncBtn();
        }
      });
      if (document.body) mo.observe(document.body, { childList: true, subtree: true });
    };
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start, { once: true });
    else start();
  })();

  // Smooth tab-switch entrance animation (GPU-composited, cleans up transform after 170ms)
  window.__STATRA_TAB_ENTER = function () {
    try {
      const root = document.documentElement;
      if (!root) return;
      root.style.transition = 'none';
      root.style.opacity = '0.92';
      root.style.transform = 'translateY(4px)';
      void root.offsetWidth;
      root.style.transition = 'opacity 160ms cubic-bezier(0.22,1,0.36,1), transform 160ms cubic-bezier(0.22,1,0.36,1)';
      root.style.opacity = '1';
      root.style.transform = 'translateY(0)';
      setTimeout(() => {
        root.style.transition = '';
        root.style.opacity = '';
        root.style.transform = '';
      }, 180);
    } catch (_) {}
  };

  // Live per-tab RAM / JS Heap / DOM metrics reporter
  (function initTabMetricsReporter() {
    if (window.__statraMetricsInit) return;
    window.__statraMetricsInit = true;
    const report = () => {
      try {
        if (!window.ipc || document.visibilityState === 'hidden') return;
        const mem = performance && performance.memory ? performance.memory : null;
        const jsMb = mem && mem.usedJSHeapSize ? (mem.usedJSHeapSize / (1024 * 1024)) : 0;
        const nodes = document.getElementsByTagName('*').length || 0;
        window.ipc.postMessage(JSON.stringify({
          cmd: 'tab_metrics',
          tab_id: 0,
          js_mb: Math.round(jsMb * 10) / 10,
          dom_nodes: nodes
        }));
      } catch (_) {}
    };
    setTimeout(report, 1800);
    setInterval(report, 15000);
  })();

  // Shift+Esc opens Statra Tab Task Manager
  window.addEventListener('keydown', (e) => {
    if (e.shiftKey && e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      ipc({ cmd: 'open_task_manager' });
    }
  }, true);

  // Statra Individual Tab RAM & Usage Task Manager Modal (Trusted-Types-safe DOM builder)
  window.__STATRA_OPEN_TASK_MANAGER = function (data) {
    const sh = ensureShadow();
    const existing = sh.querySelector('.statra-tm-backdrop');
    if (existing) existing.remove();
    const backdrop = document.createElement('div');
    backdrop.className = 'statra-tm-backdrop';
    backdrop.style.cssText = 'position:fixed;inset:0;background:rgba(6,8,14,0.68);backdrop-filter:blur(10px);z-index:2147483647;display:flex;align-items:center;justify-content:center;pointer-events:auto;font-family:-apple-system,Segoe UI,sans-serif;';
    backdrop.onclick = (e) => { if (e.target === backdrop) backdrop.remove(); };

    const modal = document.createElement('div');
    modal.style.cssText = 'width:min(780px,92vw);max-height:82vh;display:flex;flex-direction:column;background:rgba(16,17,24,0.98);border:1px solid rgba(255,255,255,0.12);border-radius:16px;box-shadow:0 24px 70px rgba(0,0,0,0.75);color:#e5e7eb;overflow:hidden;';

    const head = document.createElement('div');
    head.style.cssText = 'display:flex;align-items:center;justify-content:space-between;padding:14px 18px;border-bottom:1px solid rgba(255,255,255,0.08);';
    const titleWrap = document.createElement('div');
    const h1 = document.createElement('div');
    h1.style.cssText = 'font-size:15px;font-weight:700;color:#fff;';
    h1.textContent = 'Statra Task Manager';
    const sub = document.createElement('div');
    sub.style.cssText = 'font-size:12px;color:#9ca3af;margin-top:2px;';
    const totalMb = (data && data.total_ram_mb) ? data.total_ram_mb : 0;
    const procs = (data && data.process_count) ? data.process_count : 1;
    const tabs = (data && Array.isArray(data.tabs)) ? data.tabs.slice() : [];
    tabs.sort((a, b) => (b.ram_mb || 0) - (a.ram_mb || 0));
    sub.textContent = 'Total Browser RAM: ' + totalMb.toFixed(1) + ' MB · ' + procs + ' processes · ' + tabs.length + ' tabs';
    titleWrap.appendChild(h1);
    titleWrap.appendChild(sub);

    const headActs = document.createElement('div');
    headActs.style.cssText = 'display:flex;gap:8px;align-items:center;';
    const mkBtn = (label, primary, fn) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.textContent = label;
      b.style.cssText = 'padding:6px 11px;border-radius:8px;border:1px solid ' + (primary ? 'rgba(167,139,250,0.45)' : 'rgba(255,255,255,0.12)') + ';background:' + (primary ? 'rgba(124,92,255,0.28)' : 'rgba(255,255,255,0.05)') + ';color:#f3f4f6;font-size:12px;cursor:pointer;';
      b.onclick = fn;
      return b;
    };
    headActs.appendChild(mkBtn('Trim RAM', true, () => { ipc({ cmd: 'trim_ram_now' }); setTimeout(() => ipc({ cmd: 'open_task_manager' }), 500); }));
    headActs.appendChild(mkBtn('Refresh', false, () => ipc({ cmd: 'open_task_manager' })));
    headActs.appendChild(mkBtn('Close', false, () => backdrop.remove()));
    head.appendChild(titleWrap);
    head.appendChild(headActs);
    modal.appendChild(head);

    const list = document.createElement('div');
    list.style.cssText = 'overflow-y:auto;padding:8px 14px 14px;display:flex;flex-direction:column;gap:6px;';
    tabs.forEach((t) => {
      const row = document.createElement('div');
      row.style.cssText = 'display:grid;grid-template-columns:1fr 90px 85px 80px 150px;gap:10px;align-items:center;padding:9px 12px;border-radius:10px;background:' + (t.active ? 'rgba(124,92,255,0.14)' : 'rgba(255,255,255,0.035)') + ';border:1px solid ' + (t.active ? 'rgba(167,139,250,0.35)' : 'rgba(255,255,255,0.06)') + ';';

      const info = document.createElement('div');
      info.style.cssText = 'min-width:0;';
      const nm = document.createElement('div');
      nm.style.cssText = 'font-size:12.5px;font-weight:600;color:#f9fafb;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;';
      nm.textContent = (t.active ? '● ' : '') + (t.title || 'Untitled');
      const meta = document.createElement('div');
      meta.style.cssText = 'font-size:11px;color:#9ca3af;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;';
      meta.textContent = (t.workspace || 'Personal') + ' · ' + (t.url || '');
      info.appendChild(nm); info.appendChild(meta);

      const ram = document.createElement('div');
      ram.style.cssText = 'font-size:12px;font-weight:600;color:' + (t.unloaded ? '#9ca3af' : ((t.ram_mb || 0) > 150 ? '#fca5a5' : '#86efac')) + ';text-align:right;';
      ram.textContent = t.unloaded ? '0 MB' : ('~' + (t.ram_mb || 0).toFixed(0) + ' MB');

      const js = document.createElement('div');
      js.style.cssText = 'font-size:11.5px;color:#cbd5e1;text-align:right;';
      js.textContent = t.unloaded ? 'Sleeping' : ('JS ' + (t.js_mb || 0).toFixed(1) + 'M');

      const dom = document.createElement('div');
      dom.style.cssText = 'font-size:11px;color:#9ca3af;text-align:right;';
      dom.textContent = t.unloaded ? '—' : ((t.dom_nodes || 0) + ' DOM');

      const acts = document.createElement('div');
      acts.style.cssText = 'display:flex;gap:5px;justify-content:flex-end;';
      acts.appendChild(mkBtn('Focus', false, () => { backdrop.remove(); ipc({ cmd: 'switch_tab', id: t.id }); }));
      if (!t.active) {
        acts.appendChild(mkBtn(t.unloaded ? 'Wake' : 'Sleep', false, () => { ipc({ cmd: 'toggle_unload', id: t.id }); setTimeout(() => ipc({ cmd: 'open_task_manager' }), 250); }));
      }
      acts.appendChild(mkBtn('End', false, () => { ipc({ cmd: 'close_tab', id: t.id }); setTimeout(() => ipc({ cmd: 'open_task_manager' }), 250); }));

      row.appendChild(info); row.appendChild(ram); row.appendChild(js); row.appendChild(dom); row.appendChild(acts);
      list.appendChild(row);
    });
    modal.appendChild(list);
    backdrop.appendChild(modal);
    sh.appendChild(backdrop);
  };


  // Small, hideable floating update notification pill (bottom-right) with "Start" button (no forced restart)
  window.__STATRA_UPDATE_TOAST = function (status) {
    if (!status || (status.state !== 'downloading' && status.state !== 'ready' && status.state !== 'available')) return;
    const ver = status.latest_version || '';
    if (window.__statraHiddenUpdateVer && window.__statraHiddenUpdateVer === ver && status.state === 'downloading') return;
    const sh = ensureShadow();
    let pill = sh.querySelector('.statra-upd-pill');
    if (!pill) {
      pill = document.createElement('div');
      pill.className = 'statra-upd-pill';
      pill.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483646;display:flex;align-items:center;gap:8px;max-width:min(380px,calc(100vw - 24px));padding:8px 11px;border-radius:11px;background:rgba(17,18,26,0.96);backdrop-filter:blur(14px);border:1px solid rgba(167,139,250,0.42);box-shadow:0 12px 32px rgba(0,0,0,0.58);color:#e5e7eb;font:500 12px/1.3 -apple-system,Segoe UI,sans-serif;pointer-events:auto;';
      sh.appendChild(pill);
    }
    pill.textContent = '';
    const dot = document.createElement('span');
    dot.style.cssText = 'width:8px;height:8px;border-radius:99px;flex-shrink:0;background:' + (status.state === 'ready' ? '#4ade80' : '#a78bfa') + ';';
    const txt = document.createElement('span');
    txt.style.cssText = 'overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1;min-width:0;';
    txt.textContent = status.state === 'ready'
      ? ('Update v' + ver + ' ready')
      : ('Updating Statra to v' + ver + '…');
    const startBtn = document.createElement('button');
    startBtn.type = 'button';
    startBtn.textContent = 'Start';
    startBtn.style.cssText = 'background:#7c5cff;border:none;color:#fff;font-weight:600;font-size:11px;padding:4px 10px;border-radius:6px;cursor:pointer;flex-shrink:0;';
    startBtn.onclick = () => {
      startBtn.textContent = 'Starting…';
      startBtn.disabled = true;
      ipc({ cmd: 'start_update_now' });
      setTimeout(() => { if (pill && pill.parentNode) pill.remove(); }, 1800);
    };
    const hideBtn = document.createElement('button');
    hideBtn.type = 'button';
    hideBtn.textContent = 'Hide';
    hideBtn.style.cssText = 'background:rgba(255,255,255,0.08);border:none;color:#cbd5e1;font-size:11px;padding:4px 8px;border-radius:6px;cursor:pointer;flex-shrink:0;';
    hideBtn.onclick = () => {
      window.__statraHiddenUpdateVer = ver;
      pill.remove();
    };
    pill.appendChild(dot);
    pill.appendChild(txt);
    pill.appendChild(startBtn);
    pill.appendChild(hideBtn);
  };

  // Smooth Tab-Switch Content Animation
  window.__STATRA_TAB_SWITCH_ANIM = function () {
    try {
      const root = document.documentElement;
      if (!root || !root.animate) return;
      root.animate(
        [
          { opacity: 0.90, transform: 'translateY(3px)' },
          { opacity: 1, transform: 'translateY(0)' }
        ],
        { duration: 150, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' }
      );
    } catch (_) {}
  };

  // WebExtension Login & Auth Bridge (enables Proton VPN, Proton Pass, Bitwarden login inside localhost extension pages)
  (function initExtBridge() {
    try {
      const isExtOrigin = (location.hostname === '127.0.0.1' || location.hostname === 'localhost') && location.search.includes('__statra_ext=');
      if (!isExtOrigin) return;
      const origOpen = window.open;
      window.open = function (u) {
        if (typeof u === 'string' && /^https?:\/\//i.test(u)) {
          ipc({ cmd: 'new_tab', url: u });
          return null;
        }
        return origOpen ? origOpen.apply(window, arguments) : null;
      };
      const mkStorageArea = (prefix) => ({
        get: (keys, cb) => {
          const out = {};
          const list = Array.isArray(keys) ? keys : (typeof keys === 'string' ? [keys] : (keys && typeof keys === 'object' ? Object.keys(keys) : Object.keys(localStorage).filter(k => k.startsWith(prefix)).map(k => k.slice(prefix.length))));
          for (const k of list) {
            const raw = localStorage.getItem(prefix + k);
            if (raw !== null) { try { out[k] = JSON.parse(raw); } catch (_) { out[k] = raw; } }
            else if (keys && typeof keys === 'object' && !Array.isArray(keys) && k in keys) out[k] = keys[k];
          }
          if (cb) cb(out);
          return Promise.resolve(out);
        },
        set: (obj, cb) => {
          if (obj && typeof obj === 'object') {
            for (const [k, v] of Object.entries(obj)) {
              try { localStorage.setItem(prefix + k, JSON.stringify(v)); } catch (_) {}
            }
          }
          if (cb) cb();
          return Promise.resolve();
        },
        remove: (keys, cb) => {
          const list = Array.isArray(keys) ? keys : [keys];
          for (const k of list) localStorage.removeItem(prefix + k);
          if (cb) cb();
          return Promise.resolve();
        },
        clear: (cb) => {
          for (const k of Object.keys(localStorage)) if (k.startsWith(prefix)) localStorage.removeItem(k);
          if (cb) cb();
          return Promise.resolve();
        },
      });
      const listeners = [];
      const extApi = {
        runtime: {
          id: new URLSearchParams(location.search).get('__statra_ext') || 'statra-ext',
          getURL: (rel) => new URL(String(rel || '').replace(/^\/+/, ''), location.origin + '/').href,
          getManifest: () => ({ manifest_version: 3, name: 'Statra Extension', version: '1.0' }),
          sendMessage: (msg, cb) => {
            for (const fn of listeners) { try { fn(msg, {}, cb || (() => {})); } catch (_) {} }
            if (cb) cb({});
            return Promise.resolve({});
          },
          onMessage: { addListener: (fn) => listeners.push(fn), removeListener: (fn) => { const i = listeners.indexOf(fn); if (i >= 0) listeners.splice(i, 1); } },
          onInstalled: { addListener: () => {} },
          lastError: null,
        },
        storage: { local: mkStorageArea('__st_ext_l_'), sync: mkStorageArea('__st_ext_s_'), session: mkStorageArea('__st_ext_t_'), onChanged: { addListener: () => {} } },
        tabs: {
          create: (opts, cb) => {
            const u = (opts && opts.url) || '';
            if (u) ipc({ cmd: 'new_tab', url: /^https?:\/\//i.test(u) ? u : new URL(u, location.origin + '/').href });
            const res = { id: Date.now(), url: u, active: true };
            if (cb) cb(res);
            return Promise.resolve(res);
          },
          query: (_q, cb) => {
            const res = [{ id: 1, url: location.href, title: document.title, active: true }];
            if (cb) cb(res);
            return Promise.resolve(res);
          },
          update: (_id, props, cb) => {
            if (props && props.url) ipc({ cmd: 'new_tab', url: props.url });
            if (cb) cb({});
            return Promise.resolve({});
          },
          onUpdated: { addListener: () => {} },
          onActivated: { addListener: () => {} },
        },
        windows: {
          create: (opts, cb) => {
            const u = (opts && opts.url) || '';
            if (u) ipc({ cmd: 'new_tab', url: Array.isArray(u) ? u[0] : u });
            if (cb) cb({ id: 1 });
            return Promise.resolve({ id: 1 });
          },
        },
        identity: {
          launchWebAuthFlow: (opts, cb) => {
            if (opts && opts.url) ipc({ cmd: 'new_tab', url: opts.url });
            if (cb) cb(opts && opts.url);
            return Promise.resolve(opts && opts.url);
          },
        },
        permissions: {
          contains: (_p, cb) => { if (cb) cb(true); return Promise.resolve(true); },
          request: (_p, cb) => { if (cb) cb(true); return Promise.resolve(true); },
        },
        i18n: {
          getMessage: (k) => k || '',
          getUILanguage: () => navigator.language || 'en-US',
        },
      };
      if (!window.chrome) window.chrome = extApi;
      else Object.assign(window.chrome, extApi);
      if (!window.browser) window.browser = window.chrome;
    } catch (_) {}
  })();

  // Automatic YouTube & Heavy-Site RAM Saver (disables YouTube Ambient Mode GPU canvas + trims background media preload)
  (function initSiteRamSaver() {
    try {
      const host = (location.hostname || '').toLowerCase();
      if (host.includes('youtube.com')) {
        const st = document.createElement('style');
        st.textContent = '#cinematics, #cinematics-container, ytd-watch-flexy #cinematics { display: none !important; }';
        (document.head || document.documentElement).appendChild(st);
      }
      document.addEventListener('visibilitychange', () => {
        if (document.hidden) {
          document.querySelectorAll('video').forEach(v => {
            if (v.paused) { try { v.preload = 'metadata'; } catch (_) {} }
          });
        }
      });
    } catch (_) {}
  })();

})();
