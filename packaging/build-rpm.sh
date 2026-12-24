#!/usr/bin/env bash
# Build a .rpm from the staged install tree.
#   usage: build-rpm.sh <stage-dir> <version> <arch> <out-dir>
set -euo pipefail

stage=${1:?usage: build-rpm.sh <stage-dir> <version> <arch> <out-dir>}
version=${2:?version}
arch=${3:?arch}
out=${4:-dist}

stage=$(cd "$stage" && pwd)
mkdir -p "$out"
out=$(cd "$out" && pwd)

top=$(mktemp -d)
trap 'rm -rf "$top"' EXIT
mkdir -p "$top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}

cat > "$top/SPECS/voiletbuilder.spec" <<EOF
Name:           voiletbuilder
Version:        $version
Release:        1
Summary:        VoiletBuilder - Native C Language IDE (Rust + GPUI Kit)
License:        MIT
URL:            https://git.linuxacme.com/liyepan/VoiletBuilder
BuildArch:      $arch
AutoReqProv:    yes
Recommends:     gcc, clang, gdb, cmake, make, clang-tools-extra, vulkan-loader, libwayland-client, fontconfig, libxkbcommon

%description
A native GPU-accelerated C language IDE built with Rust and GPUI Kit,
with zero WebView dependency. Features Tree-sitter C/C++/CMake/Makefile
syntax highlighting, clangd LSP integration, GCC/Clang/CMake/Make build
runner with clickable diagnostics, GDB/MI2 debugger, and integrated PTY terminal.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a "$stage"/usr %{buildroot}/usr

%files
/usr/bin/voiletbuilder
/usr/share/applications/voiletbuilder.desktop
/usr/share/icons/hicolor/256x256/apps/voiletbuilder.png

%changelog
EOF

rpmbuild -bb --define "_topdir $top" "$top/SPECS/voiletbuilder.spec"

find "$top/RPMS" -name '*.rpm' -exec cp -v {} "$out/" \;
