#!/usr/bin/env bash
set -euo pipefail
mkdir -p package/docs package/jsplugin package/locales
mkdir -p package/resources
cp resources/vss.svg package/resources/
cp LICENSE README.md README.pl.md TODO.md package/
cp docs/*.md package/docs/
cp jsplugin/LICENSE jsplugin/README.md jsplugin/API*.txt package/jsplugin/
cp locales/README.md package/locales/
printf '%s\n' "$GITHUB_SHA" > package/REVISION.txt
mkdir -p package/licenses
cp vendor/gpui-component/LICENSE-APACHE package/licenses/GPUI-APACHE.txt
cp vendor/hunspell/COPYING* package/licenses/
cp docs/cargo-licenses.tsv package/docs/
sed -n '1,/^\*\*\*\//p' jsplugin/common/difflib.js > package/licenses/jsdifflib.txt
grep -q '^DAMAGE\.' package/licenses/jsdifflib.txt
