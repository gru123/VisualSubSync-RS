#!/usr/bin/env bash
# Collect upstream snapshots separately from the executable packages.
set -euo pipefail
mkdir -p out
snapshot() {
  local repo=$1 rev=$2 name=$3
  local archive="out/$name-$rev.tar.gz"
  curl -fsSL --retry 3 "https://codeload.github.com/$repo/tar.gz/$rev" -o "$archive"
  tar -tzf "$archive" > "$archive.list"
  grep -Fxq "${repo##*/}-$rev/" "$archive.list"
  rm "$archive.list"
}
snapshot FFmpeg/FFmpeg 74e4393595cf2b5857f0da925c4e0dd74ea306e5 ffmpeg-win64
snapshot FFmpeg/FFmpeg c9f829d6537c35a5754b54464cc884e3ad4b69ac ffmpeg-linux-winarm64
snapshot FFmpeg-Builds/FFmpeg-Builds f9657781b2b015692f7de1cbb54cb5a8301eb323 ffmpeg-recipes
snapshot mpv-player/mpv afd386480c27e8556e9fdef503a9ca82ab754d4f mpv
snapshot shinchiro/mpv-winbuild-cmake 75033c1e5b207aee88d0c44a5839331ba64dfb5d mpv-recipes
