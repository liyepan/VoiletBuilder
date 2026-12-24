#!/usr/bin/env bash
# Build a .deb from the staged install tree.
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
installed_size=$(du -sk "$root/usr" | cut -f1)

cat > "$root/DEBIAN/control" <<EOF
Package: $pkg
Version: $version
Section: devel
Priority: optional
Architecture: $arch
Maintainer: liyepan <liyepan@linuxacme.com>
Installed-Size: $installed_size
Depends: libc6, libgcc-s1, libdbus-1-3, libudev1, libvulkan1, libfontconfig1, libxkbcommon0
Recommends: gcc, clang, gdb, cmake, make, clangd, libwayland-client0, libxcb1, libxkbcommon-x11-0
Description: VoiletBuilder - Native C Language IDE (Rust + GPUI Kit)
 A native GPU-accelerated C language IDE built with Rust and GPUI Kit,
 with zero WebView dependency. Features Tree-sitter C/C++/CMake/Makefile
 syntax highlighting, clangd LSP integration, GCC/Clang/CMake/Make build
 runner with clickable diagnostics, GDB/MI2 debugger, and integrated PTY terminal.
EOF

mkdir -p "$out"
dpkg-deb --root-owner-group --build "$root" "$out/${pkg}_${version}_${arch}.deb"
echo "built $out/${pkg}_${version}_${arch}.deb"
