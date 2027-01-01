#!/usr/bin/env bash
set -euo pipefail
base="https://github.com/$GH_REPO"
echo "**Build:** Release · **Published (UTC):** ${RELEASE_DATE:-$(date -u '+%Y-%m-%d %H:%M')} · [${GITHUB_SHA:0:7}]($base/commit/$GITHUB_SHA)"
echo
if [[ $TAG == *-* ]]; then
  echo "**Test version ($TAG).** Back up your project before testing."
  echo
fi
echo '## Downloads'
echo
download() {
  local name="VisualSubSync-RS-$2"
  echo "- **$1** — [$name]($base/releases/download/$TAG/$name)"
}
download 'Windows x64 installer (Inno Setup)' windows-x64-setup.exe
download 'Windows x64 portable' windows-x64.zip
download 'Windows ARM64 portable' windows-arm64.zip
download 'macOS Apple Silicon (M1–M5)' macos-arm64.tar.gz
download 'macOS Intel x64' macos-x64.tar.gz
download 'Linux x64' linux-x64.tar.gz
download 'Linux ARM64 (aarch64)' linux-arm64.tar.gz
download 'Linux x64 Flatpak' linux-x64.flatpak
cat <<'TEXT'

## Installation

- **Windows** — Run the x64 installer or extract the entire ZIP and launch `vss-dark.exe`. Install the Visual C++ runtime for your CPU and update your graphics driver. The builds are unsigned.
- **macOS** — Install Homebrew, run `brew install ffmpeg-full python@3.12`, extract the archive and run `./vss-dark` in the extracted folder. The executable is ad hoc signed and not notarized.
- **Linux tarball** — Extract the archive and run `./vss-dark` on an Ubuntu 24.04-compatible desktop with Vulkan.
- **Flatpak** — With Flatpak and Flathub configured, run the following in your download folder.

```sh
flatpak install --user flathub org.freedesktop.Platform//25.08
flatpak install --user --bundle VisualSubSync-RS-linux-x64.flatpak
flatpak run io.github.gru123.VisualSubSyncRS
```
TEXT
echo
echo "[System requirements and setup]($base/blob/$GITHUB_SHA/README.md#releases)"
echo
echo '## Change log'
echo
if [[ -n ${PREVIOUS:-} ]]; then
  git log --no-merges --format='- %s' "$PREVIOUS..$GITHUB_SHA" | sed -n '1,25p'
  echo
  echo "[Full comparison]($base/compare/$PREVIOUS...$TAG)"
else
  echo '- First public beta for Windows, macOS and Linux.'
  echo '- Edit and synchronize subtitles against the waveform and video.'
  echo '- Review timing suggestions, manage forced narratives and reuse translations across episodes.'
fi
echo
