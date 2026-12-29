#!/usr/bin/env bash
# Build a .rpm from the staged install tree (containing /opt/voiletbuilder and /usr/...).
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
Summary:        VoiletBuilder - C Language IDE (Rust + Native Shell)
License:        MIT
URL:            https://git.linuxacme.com/liyepan/VoiletBuilder
BuildArch:      $arch
AutoReqProv:    no
Requires:       gtk4 >= 4.14
Recommends:     gcc, clang, gdb, cmake, make, ninja-build, clang-tools-extra

%define _build_id_links none

%description
A native C language IDE written in Rust on Native Shell (GTK 4 backend,
no WebView), with a native desktop interface.
Features TOML projects with virtual folders, JSON-described multi-version
compiler management (Linux native/cross, Windows Clang+MSVC/MinGW, Darwin,
ARM/RISC-V GCC, SDCC 8051), bundled Ninja incremental builds with
compile_commands.json, clangd LSP integration, GDB/MI2 debugger, and an
integrated terminal.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
if [ -d "$stage"/opt ]; then cp -a "$stage"/opt %{buildroot}/opt; fi
cp -a "$stage"/usr %{buildroot}/usr

%files
/usr/bin/voiletbuilder
/usr/lib/voiletbuilder/ninja
/usr/share/doc/voiletbuilder/NINJA-LICENSE.txt
/usr/share/applications/voiletbuilder.desktop
/usr/share/icons/hicolor/256x256/apps/voiletbuilder.png

%changelog
EOF

rpmbuild -bb --define "_topdir $top" "$top/SPECS/voiletbuilder.spec"

find "$top/RPMS" -name '*.rpm' -exec cp -v {} "$out/" \;
