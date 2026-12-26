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
Depends: libc6, libx11-6, libxext6, libxrender1, libxtst6, libxi6, libfontconfig1, libfreetype6, libgl1
Recommends: gcc, clang, gdb, cmake, make, ninja-build, clangd
Description: VoiletBuilder - C Language IDE (Kotlin + Compose Multiplatform)
 A native C language IDE built with Kotlin, JetBrains Compose Multiplatform,
 and official Material Design 3, bundling its own trimmed Java 21 runtime.
 Features C/C++/CMake/Makefile syntax highlighting, clangd LSP integration,
 GCC/Clang/CMake/Make build runner with clickable diagnostics, GDB/MI2
 debugger, and an integrated terminal.
EOF

mkdir -p "$out"
dpkg-deb --root-owner-group --build "$root" "$out/${pkg}_${version}_${arch}.deb"
echo "built $out/${pkg}_${version}_${arch}.deb"
