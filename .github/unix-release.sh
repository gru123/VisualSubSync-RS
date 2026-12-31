#!/usr/bin/env bash
set -euo pipefail
platform=$1
bash .github/package.sh
mkdir -p package/bin out
cp -R package/jsplugin package/bin/
cp target/release/vss-dark package/bin/
case "$platform" in
  linux-x64)
    arch=linux64
    digest=6c59f665cfd0ecb0c02bb6946464ce1f8b197899480c6de2a39073e5346a1832 ;;
  linux-arm64)
    arch=linuxarm64
    digest=90625b09cee8947ccaa2c636c58043b66bf3159743c33f56fe140a65ac1665a5 ;;
  macos-*) ;;
  *) exit 1 ;;
esac
if [[ $platform == linux-* ]]; then
  url="https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-31-12-43/ffmpeg-n8.1.4-54-gc9f829d653-$arch-gpl-8.1.tar.xz"
  curl -fsSL --retry 3 "$url" -o ffmpeg.tar.xz
  echo "$digest  ffmpeg.tar.xz" | sha256sum -c -
  mkdir media
  tar -xJf ffmpeg.tar.xz -C media --strip-components=1
  cp media/bin/{ffmpeg,ffprobe,ffplay} package/bin/
  cp media/LICENSE.txt package/FFmpeg-LICENSE.txt
  echo "$url" > package/FFmpeg-distribution.txt
  cp package/FFmpeg-{LICENSE,distribution}.txt package/licenses/
  for tool in ffmpeg ffprobe ffplay; do "package/bin/$tool" -version; done
  ldd package/bin/vss-dark | tee package/libraries.txt
  if grep -q 'not found' package/libraries.txt; then exit 1; fi
else
  arch=x86_64
  if [[ $platform == macos-arm64 ]]; then arch=arm64; fi
  lipo package/bin/vss-dark -verify_arch "$arch"
  otool -L package/bin/vss-dark > package/libraries.txt
  codesign --force --sign - package/bin/vss-dark
  codesign --verify package/bin/vss-dark
fi
cat > package/vss-dark <<'LAUNCH'
#!/bin/sh
root=$(CDPATH='' cd "$(dirname "$0")" && pwd) || exit 1
export PATH="$root/bin:/opt/homebrew/opt/ffmpeg-full/bin:/usr/local/opt/ffmpeg-full/bin:$PATH"
exec "$root/bin/vss-dark" "$@"
LAUNCH
chmod +x package/vss-dark
tar -czf "out/VisualSubSync-RS-$platform.tar.gz" -C package .
