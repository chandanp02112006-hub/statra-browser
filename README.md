# Zen Rust Browser (v0.2 — Zen Design + Brave Shields + All 14 User Mods)

Pure-Rust browser built with `tao` + `wry` + Brave's `adblock-rust` engine.

## What's Included

### Brave Privacy & Power Features
- **Brave Shields Panel (per-site)**: Master UP/DOWN toggle, Ads & Trackers (`adblock-rust` + cosmetic filtering + live blocked counter), **HTTPS Upgrades**, **Fingerprint Farbling** (Canvas + hardware spoofing), **Cookie Banner Blocker**, and **Strict Script Blocking**.
- **Custom Filter Lists**: Drop EasyList / EasyPrivacy `.txt` files into `~/.config/zen-rust-browser/filters/`.
- **Private / Incognito Tabs**: Isolated WebView session with zero history logging.

### Everyday Browser Features
- Persistent **Bookmarks** (`Ctrl+D`), searchable **History**, **Downloads Manager** (saves to `~/Downloads`), **Find in Page** (`Ctrl+F`), **Zoom** (`−`/`+`), **Tab Sleep / Unload** (`☾` frees OS WebView RAM), **Mute Tab**, **Split View**, **Compact Mode** (`Ctrl+B`), and **Workspaces**.

### All 14 of Your Zen Mods Pre-Installed & Live-Toggleable
1. Better Unloaded Tabs
2. Better CtrlTab Panel (`Ctrl+Tab`)
3. Better Tab Indicators
4. Audio Indicator Enhanced
5. Load Bar
6. Zen Back Forward
7. SuperPins
8. Trackpad Animation
9. Animations Plus
10. Zen Colored Picker (rainbow HSL pad in 🎨 drawer)
11. Cleaned URL bar
12. Custom uiFont (font switcher in 🎨 drawer)
13. Tab Preview Enhanced
14. Transparent Zen

## Build & Run on Fedora Linux

```bash
sudo dnf install gtk3-devel webkit2gtk4.1-devel pkg-config
cargo run --release
```
