# statra-browser

A fast, lightweight, pure-Rust desktop browser built with `tao`, `wry`, and `adblock-rust` for Linux, Windows (x64 & ARM64), and macOS (Apple Silicon).

## Features

### Interface & Navigation
- **Horizontal & Vertical Layouts**: Switch freely between a classic top/bottom tab bar and a left/right vertical sidebar, with customizable density, corner radius, and UI scaling.
- **Zen Mode**: Auto-hiding sidebar or top bar with an optional **Translucent Bar on Hover** glass overlay that peeks over webpages without shifting layout.
- **Floating Spotlight (`Ctrl+T`)**: Instant floating search & URL launcher merged directly into New Tab.
- **Browser Border & Image Themes**: Built-in color themes, **Multicolour Prism**, and custom image/wallpaper themes that frame the browser and open pages.
- **Flexible Bookmarks (`Ctrl+Shift+B`)**: Separate Bookmarks Bar by default, plus Folders, Stacked, Hover, and Hidden modes.
- **Workspaces, Split View & Tab Sleep**: Organize tabs into Spaces, view two tabs side-by-side, and unload background tabs to free RAM.
- **Smooth Scrolling & Fullscreen**: Adaptive high-refresh-rate (`60Hz–240Hz`) smooth scrolling, HTML5 video fullscreen, and `F11` borderless fullscreen.

### Privacy & Extensions
- **Per-Site Shields**: Built-in ad and tracker blocking (`adblock-rust`), HTTPS upgrades, fingerprint protection, cookie banner blocking, strict script blocking, and private/incognito sessions.
- **Minimal Extensions Manager**: Install real browser extensions and userscripts from Firefox Add-ons (`.xpi`), Chrome Web Store (`.crx` / `.zip` / unpacked), or GreasyFork (`.user.js`) with zero pre-installed bloat.

## Downloads

Pre-built binaries are published automatically on the **[Releases](https://github.com/chandanp02112006-hub/statra-browser/releases)** page:
- **Linux (x86_64)**: `statra-browser-*-x86_64.AppImage`
- **Windows (x64)**: `statra-browser-*-windows-x64.exe`
- **Windows (ARM64)**: `statra-browser-*-windows-arm64.exe`
- **macOS (Apple Silicon)**: `statra-browser-*-macos-apple-silicon.dmg`

## Build from Source

### Fedora Linux
```bash
sudo dnf install gtk3-devel webkit2gtk4.1-devel pkg-config
cargo run --release
```

### Windows / macOS
```bash
cargo run --release
```

## Support & Donate

Statra Browser is 100% free, open, and ad-free. If you enjoy using Statra and want to support independent development, you can donate via **UPI** (PhonePe, Google Pay, Paytm, BHIM, or any UPI app):

- **Recipient**: Chandan P
- **Scan & Pay (UPI QR)**:

<p align="left">
  <img src="assets/donate-upi-qr.png" alt="Donate via UPI — Chandan P" width="260" />
</p>
