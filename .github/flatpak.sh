#!/usr/bin/env bash
set -euo pipefail
id=io.github.gru123.VisualSubSyncRS
runtime=25.08
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y --noninteractive flathub "org.freedesktop.Platform//$runtime" "org.freedesktop.Sdk//$runtime"
flatpak build-init flatpak-app "$id" org.freedesktop.Sdk org.freedesktop.Platform "$runtime"
base=flatpak-app/files
install -Dm644 resources/vss.svg "$base/share/icons/hicolor/scalable/apps/$id.svg"
mkdir -p "$base/bin" "$base/share/applications" "$base/share/doc/$id"
cp -R package/bin/* "$base/bin/"
cp -R package/{LICENSE,*.md,*.txt,docs,jsplugin,locales,licenses,resources} "$base/share/doc/$id/"
cat > "$base/share/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Name=VisualSubSync RS
Exec=vss-dark
Type=Application
Icon=$id
Categories=AudioVideo;Video;
Terminal=false
DESKTOP
flatpak build-finish --command=vss-dark --share=ipc --share=network --socket=wayland \
  --socket=fallback-x11 --socket=pulseaudio --device=dri --filesystem=home flatpak-app
flatpak build-export repo flatpak-app
flatpak build-bundle --runtime-repo=https://flathub.org/repo/flathub.flatpakrepo repo \
  out/VisualSubSync-RS-linux-x64.flatpak "$id" master
