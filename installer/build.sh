#!/bin/sh
# Builds dist/AxisSim-Setup-<version>.exe on Linux.
set -e
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p dist
cargo run --release -- --esi dist/AxisSim.xml
cargo build --release --target x86_64-pc-windows-gnu
makensis -V2 -INPUTCHARSET UTF8 -DVERSION="$version" installer/axissim.nsi
ls -l dist
