#!/usr/bin/env bash
set -euo pipefail

echo "[1/3] Adding Windows GNU Rust target..."
rustup target add x86_64-pc-windows-gnu

echo "[2/3] Building Windows .exe (requires mingw64-gcc on Fedora: sudo dnf install mingw64-gcc)..."
cargo build --release --target x86_64-pc-windows-gnu

echo "[3/3] Copying Statra-0.75.8-windows-x64.exe..."
cp target/x86_64-pc-windows-gnu/release/statra-browser.exe Statra-0.75.8-windows-x64.exe
echo "Done: $(pwd)/Statra-0.75.8-windows-x64.exe"
