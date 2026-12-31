# Distribution review for v0.1.0-beta.1

**Pending clearance.** This inventory records declared licenses. It does not grant permission to redistribute binaries. Public Actions artifacts also need review.

## Rust application

Run `python3 tools/license_inventory.py` from the repository root with Python 3.11+ and Cargo. The [inventory](cargo-licenses.tsv) covers all 887 entries in the root lockfile. An x marks a default-feature normal or build dependency graph entry for that target, including the root. Across six targets there are 625 distinct entries, 30 declaring Apache-2.0 alone. Build tools need separate assessment because graph membership does not establish linkage. Separate experiments, downloaded models and native libraries fall outside this manifest check.

The [license file](../LICENSE) grants MIT terms for original code owned by gru123. Commercial and noncommercial reuse is permitted with the copyright and permission notice. Cargo points to the file because the source package also includes separately licensed material. Earlier GPL grants remain valid.

GPUI, GPUI Kit and the modified GPUI component declare Apache-2.0 on every target. MIT permits their use alongside original RS code. Combining GPL-2.0-only code with Apache-2.0 in one work remains an issue. See the [Apache compatibility explanation](https://www.apache.org/licenses/GPL-compatibility.html) and [GNU license list](https://www.gnu.org/licenses/license-list.html#apache2).

Check any translated upstream source and outside contributions file by file. Collect required copyright notices, Apache modification notices, MPL source information for option-ext and applicable Hunspell notices.

## Embedded and packaged material

- Review [Baguette provenance](../jsplugin/README.md). The editor reads 36 stock scripts and four libraries from separate files. QuickJS executes them in-process through the RS API. Separate files alone do not establish independent works. Five headers explicitly mention GPL v2 (filter_inside, safe_merge, style_french, tu_vous_french and vo_timing). Unlike common_errors.js, those headers do not expressly allow later versions. Obtain clarification or replace affected code if the grants do not permit the proposed distribution. Check scripts without individual grants too.
- RS uses its own MIT-licensed icon (resources/vss.svg). Verify the toolbar SVGs and individual theme grants. Keep the jsdifflib BSD notice in binary packages.
- Check the exact Windows libmpv builds, Vulkan loader and FFmpeg distributions on Windows and Linux including Flatpak. See [packaged notices](licenses.md). Verify build flags and arrange access to corresponding source and build scripts for covered binaries. A download URL for a binary alone is insufficient. Check macOS package contents separately.
- After clearance, build all eight packages from one revision, inspect their notices and sources, verify checksums and publish the prerelease.

## Media source snapshots

Run `bash .github/media-sources.sh` to fetch the same five upstream archives as the release workflow. The filenames contain the full Git commits. These are partial sources.

| Binary | Revision evidence | Outstanding checks |
| --- | --- | --- |
| Windows x64 FFmpeg | [Gyan 9.1](https://github.com/GyanD/codexffmpeg/releases/tag/9.1) identifies 74e4393595 | Obtain the exact build scripts, patches and external library sources. |
| Windows ARM64 and Linux FFmpeg | [Build names](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/tag/autobuild-2026-12-31-12-43) identify c9f829d653. Build repository tag points to f9657781b2. | Match the recipe to the run and recover dependency revisions. |
| Windows libmpv | [Release](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210) identifies afd386480c and [workflow run](https://github.com/shinchiro/mpv-winbuild-cmake/actions/runs/48435676886) used 75033c1e5b. | The FFmpeg recipe enables GPL. Recover the exact FFmpeg and other dependency checkouts for both architectures. Do not assume the standalone FFmpeg revision applies inside libmpv. |

Before distribution, verify the sources against the shipped builds, including dependencies and scripts controlling compilation and installation. See [GPLv2 section 3](https://www.gnu.org/licenses/old-licenses/gpl-2.0.html#section3) and [GPLv3 section 6](https://www.gnu.org/licenses/gpl-3.0.html#section6).
