#!/usr/bin/env bash
set -euo pipefail
mkdir -p package/docs package/jsplugin package/locales
mkdir -p package/resources
cp resources/vss.svg package/resources/
cp LICENSE README.md README.pl.md TODO.md package/
cp docs/*.md package/docs/
cp jsplugin/LICENSE jsplugin/README.md jsplugin/API*.txt package/jsplugin/
cp jsplugin/*.js package/jsplugin/
cp -R jsplugin/common jsplugin/general package/jsplugin/
for script in jsplugin/*.js jsplugin/{common,general}/*.js; do cmp "$script" "package/$script"; done
cp locales/README.md package/locales/
printf '%s\n' "$GITHUB_SHA" > package/REVISION.txt
mkdir -p package/licenses
cp vendor/gpui-component/LICENSE-APACHE package/licenses/GPUI-APACHE.txt
mkdir -p package/licenses/Hunspell
cp vendor/hunspell/COPYING* package/licenses/Hunspell/
cp docs/cargo-licenses.tsv package/docs/
sed -n '1,/^\*\*\*\//p' jsplugin/common/difflib.js > package/licenses/jsdifflib.txt
grep -q '^DAMAGE\.' package/licenses/jsdifflib.txt
cp LICENSE package/licenses/VisualSubSync-RS.txt
cp docs/licenses.md package/licenses/README.md
cp docs/cargo-licenses.tsv package/licenses/
mkdir -p package/licenses/jsplugin
cp jsplugin/LICENSE jsplugin/*.js package/licenses/jsplugin/
cp -R jsplugin/common jsplugin/general package/licenses/jsplugin/
if [[ -f package/libmpv-2.dll ]]; then
  cp -R licenses/mpv package/licenses/
  cp package/mpv-distribution.txt package/licenses/mpv/
  cp package/VulkanRT-License.txt package/FFmpeg-{LICENSE,distribution}.txt package/licenses/
fi
