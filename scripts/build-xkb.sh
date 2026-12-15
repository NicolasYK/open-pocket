#!/usr/bin/env bash
# Ubuntu release builds include GPUI's keyboard libraries in the executable.
set -euo pipefail
out="${1:?Informe o diretório de compilação}"
mkdir -p "$out"
cd "$out"
# Keep missing build tools inside Cargo's output directory on minimal Ubuntu hosts.
for tool in bison m4 ninja meson; do
  if ! command -v "$tool" >/dev/null; then
    package="$tool"
    if [[ "$tool" == ninja ]]; then package=ninja-build; fi
    apt-get download "$package"
    dpkg-deb -x "${package}"_*.deb tools
    export PATH="$PWD/tools/usr/bin:$PATH"
    export PYTHONPATH="$PWD/tools/usr/lib/python3/dist-packages:${PYTHONPATH:-}"
  fi
done
if [[ -d tools/usr/share/bison ]]; then export BISON_PKGDATADIR="$PWD/tools/usr/share/bison"; fi
export M4="$(command -v m4)"
if [[ ! -e source.tar.xz ]]; then
  curl -fsSL --retry 3 https://xkbcommon.org/download/libxkbcommon-1.7.0.tar.xz -o source.tar.xz.tmp
  mv source.tar.xz.tmp source.tar.xz
fi
echo '65782f0a10a4b455af9c6baab7040e2f537520caa2ec2092805cdfd36863b247  source.tar.xz' | sha256sum --check -
tar xf source.tar.xz
meson setup build libxkbcommon-1.7.0 --default-library=static \
  -Dxkb-config-root=/usr/share/X11/xkb -Dx-locale-root=/usr/share/X11/locale \
  -Denable-wayland=false -Denable-docs=false -Denable-tools=false \
  -Denable-xkbregistry=false -Denable-x11=true
ninja -j 4 -C build libxkbcommon-x11.a libxkbcommon.a
cp "$(pkg-config --variable=libdir xcb-xkb)/libxcb-xkb.a" build/
