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
Summary:        VoiletBuilder - C Language IDE (Kotlin + Compose Multiplatform)
License:        MIT
URL:            https://git.linuxacme.com/liyepan/VoiletBuilder
BuildArch:      $arch
AutoReqProv:    no
Recommends:     gcc, clang, gdb, cmake, make, ninja-build, clang-tools-extra

%define _build_id_links none

%description
A native C language IDE built with Kotlin, JetBrains Compose Multiplatform,
and official Material Design 3, bundling its own trimmed Java 21 runtime.
Features C/C++/CMake/Makefile syntax highlighting, clangd LSP integration,
GCC/Clang/CMake/Make build runner with clickable diagnostics, GDB/MI2
debugger, and an integrated terminal.

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a "$stage"/opt %{buildroot}/opt
cp -a "$stage"/usr %{buildroot}/usr

%files
/opt/voiletbuilder
/usr/bin/voiletbuilder
/usr/share/applications/voiletbuilder.desktop
/usr/share/icons/hicolor/256x256/apps/voiletbuilder.png

%changelog
EOF

rpmbuild -bb --define "_topdir $top" "$top/SPECS/voiletbuilder.spec"

find "$top/RPMS" -name '*.rpm' -exec cp -v {} "$out/" \;
