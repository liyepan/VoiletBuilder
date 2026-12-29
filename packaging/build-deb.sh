#!/usr/bin/env bash
# Build a .deb from the staged install tree (containing /opt/voiletbuilder and /usr/...).
#   usage: build-deb.sh <stage-dir> <version> <arch> <out-dir>
set -euo pipefail

stage=${1:?usage: build-deb.sh <stage-dir> <version> <arch> <out-dir>}
version=${2:?version}
arch=${3:?arch}
out=${4:-dist}

pkg=voiletbuilder
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT

cp -a "$stage"/. "$root"/
mkdir -p "$root/DEBIAN"
installed_size=$(du -sk "$root" | cut -f1)

cat > "$root/DEBIAN/control" <<EOF
Package: $pkg
Version: $version
Section: devel
Priority: optional
Architecture: $arch
Maintainer: liyepan <liyepan@linuxacme.com>
Installed-Size: $installed_size
Depends: libc6, libgtk-4-1 (>= 4.14), libglib2.0-0t64 | libglib2.0-0, libcairo2, libpango-1.0-0, libgdk-pixbuf-2.0-0, libgraphene-1.0-0, libfontconfig1, libfreetype6
Recommends: gcc, clang, gdb, cmake, make, ninja-build, clangd
Description: VoiletBuilder - C Language IDE (Rust + Native Shell)
 A native C language IDE written in Rust on Native Shell (GTK 4 backend,
 no WebView), with a native desktop interface.
 Features TOML projects with virtual folders, JSON-described multi-version
 compiler management (Linux native/cross, Windows Clang+MSVC/MinGW, Darwin,
 ARM/RISC-V GCC, SDCC 8051), bundled Ninja incremental builds with
 compile_commands.json, clangd LSP integration, GDB/MI2 debugger, and an
 integrated terminal.
EOF

mkdir -p "$out"
dpkg-deb --root-owner-group --build "$root" "$out/${pkg}_${version}_${arch}.deb"
echo "built $out/${pkg}_${version}_${arch}.deb"
