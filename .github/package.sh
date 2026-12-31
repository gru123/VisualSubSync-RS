#!/usr/bin/env bash
set -euo pipefail
mkdir -p package/docs package/jsplugin package/locales
cp LICENSE README.md README.pl.md TODO.md package/
cp docs/*.md package/docs/
cp jsplugin/README.md jsplugin/API*.txt package/jsplugin/
cp locales/README.md package/locales/
printf '%s\n' "$GITHUB_SHA" > package/REVISION.txt
mkdir -p package/licenses
cp vendor/gpui-component/LICENSE-APACHE package/licenses/GPUI-APACHE.txt
cp vendor/hunspell/COPYING* package/licenses/
