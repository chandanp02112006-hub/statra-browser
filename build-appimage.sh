#!/usr/bin/env bash
set -euo pipefail

VERSION="$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')"
APPDIR="target/statra-browser.AppDir"
OUT="statra-browser-${VERSION}-x86_64.AppImage"

echo "[1/4] Building release binary..."
cargo build --profile dist

echo "[2/4] Assembling AppDir..."
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/512x512/apps" "$APPDIR/usr/share/icons/hicolor/scalable/apps"
cp target/dist/statra-browser "$APPDIR/usr/bin/statra-browser"
chmod +x "$APPDIR/usr/bin/statra-browser"
cp assets/statra-browser.png "$APPDIR/statra-browser.png"
cp assets/statra-browser.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/statra-browser.png"
cp assets/statra-browser.svg "$APPDIR/usr/share/icons/hicolor/scalable/apps/statra-browser.svg"

cat > "$APPDIR/statra-browser.desktop" << 'DESK'
[Desktop Entry]
Type=Application
Name=statra-browser
Comment=Fast Rust desktop browser with Brave Shields and Zen UI
Exec=statra-browser %U
Icon=statra-browser
Categories=Network;WebBrowser;
Terminal=false
StartupNotify=true
DESK

cat > "$APPDIR/AppRun" << 'RUN'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "${0}")")"
exec "$HERE/usr/bin/statra-browser" "$@"
RUN
chmod +x "$APPDIR/AppRun"

echo "[3/4] Checking appimagetool..."
TOOL="target/appimagetool-x86_64.AppImage"
if [ ! -x "$TOOL" ]; then
  curl -L -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
  chmod +x "$TOOL"
fi

echo "[4/4] Packaging $OUT..."
ARCH=x86_64 "$TOOL" --appimage-extract-and-run "$APPDIR" "$OUT"
chmod +x "$OUT"
echo "Done: $(pwd)/$OUT"
