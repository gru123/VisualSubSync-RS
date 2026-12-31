# Distribution review for v0.1.0-beta.1

**Pending clearance.** This inventory records declared licenses. It does not grant permission to redistribute binaries. Public Actions artifacts also need review.

## Rust application

Run `python3 tools/license_inventory.py` from the repository root with Python 3.11+ and Cargo. The [inventory](cargo-licenses.tsv) covers all 887 entries in the root lockfile. An x marks a default-feature normal or build dependency graph entry for that target, including the root. Across six targets there are 625 distinct entries, 30 declaring Apache-2.0 alone. Build tools need separate assessment because graph membership does not establish linkage. Separate experiments, downloaded models and native libraries fall outside this manifest check.

The [license file](../LICENSE) grants MIT terms for original code owned by gru123. Commercial and noncommercial reuse is permitted with the copyright and permission notice. Cargo points to the file because the source package also includes separately licensed material. Earlier GPL grants remain valid.

GPUI, GPUI Kit and the modified GPUI component declare Apache-2.0 on every target. MIT permits their use alongside original RS code. Combining GPL-2.0-only code with Apache-2.0 in one work remains an issue. See the [Apache compatibility explanation](https://www.apache.org/licenses/GPL-compatibility.html) and [GNU license list](https://www.gnu.org/licenses/license-list.html#apache2).

Check any translated upstream source and outside contributions file by file. Collect required copyright notices, Apache modification notices, MPL source information for option-ext and applicable Hunspell notices.

## Embedded and packaged material

- Review [Baguette provenance](../jsplugin/README.md). The editor embeds scripts through src/plugins.rs. Five headers explicitly mention GPL v2 (filter_inside, safe_merge, style_french, tu_vous_french and vo_timing). Unlike common_errors.js, those headers do not expressly allow later versions. Obtain clarification or replace affected code if the grants do not permit the proposed distribution. Check scripts without individual grants too.
- Verify the [Windows icon](https://github.com/Red5goahead/VisualSubSync-Enhanced/blob/HEAD/Resources/VSS.ico), toolbar SVGs and individual theme grants. Keep the jsdifflib BSD notice in binary packages.
- Check the exact Windows libmpv builds, Vulkan loader and FFmpeg distributions on Windows and Linux including Flatpak. Retain required notices and arrange access to corresponding source and build scripts for covered binaries. A download URL for a binary alone is insufficient. Check macOS package contents separately.
- After clearance, build all eight packages from one revision, inspect their notices and sources, verify checksums and publish the prerelease.
