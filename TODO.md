# VisualSubSync RS — Development checklist

- ✅ Remove the duplicate heading above the preset selector.
- ✅ Save and restore all three hotkey modes in personal presets while preserving older layouts.
- ✅ Combine preset selection and reading speed in one editor with named copies, updates and deletion.
- ✅ Add 14 subtitle profiles and selectable reading speed targets for JavaScript extensions.
- ✅ Edit shot offsets inline below Minimum gap and apply or discard them with the other preferences.
- ✅ Move shot offsets to Subtitle and draw independent brown and violet bands without changing Netflix timing or snapping.
- ✅ Remember the Windows Whisper device and copy complete speech errors, status messages and individual log entries.
- ✅ Retry Windows Whisper recognition once in a fresh CPU process after a native Vulkan failure.
- ✅ Show JS plugin names before metadata loads, recover missing stock scripts and report an empty catalog.
- ✅ Search, filter and replace in Text or Actor, respecting the current FN view.
- ✅ Add optional background release checks, verified downloads and Windows x64 Inno updates on exit.
- [ ] Verify installed Windows x64 upgrades on a real machine, including the executable-only path and full installer fallback.
- ✅ Open projects with missing tracks, keep available originals in their slots and verify waveform cache regeneration.
- ✅ Start new subtitles with empty text and localize dialogue list (DOCX) defaults in all 13 languages.
- ✅ Group Save as with the File menu save commands and bind Ctrl+Shift+S.
- ✅ Clear either original independently in Project properties.
- ✅ Apply violet shot zones and boundary snapping with preset-specific offsets and gaps.
- ✅ Link successful subtitle saves to the RS project and retain actor names, FN flags and reordered ASS dialogue rows.

- ✅ Keep cues, selection and raw times aligned when start times cross.
- ✅ Open a project passed on launch before considering recent projects and register Windows Open with support.
- ✅ Reassign vacant project actor shortcuts by frequency without renumbering active actors.
- ✅ Mark published releases as Latest and include eight download links, installation instructions and a change log.

- ✅ Support Apple Silicon cross-compilation on Intel Macs during ARM runner shortages.

- ✅ Publish eight application packages with checksums in the notes and only GitHub-generated RS source archives.

- ✅ Use a PNG launcher icon for Flatpak export without an SVG loader.
- ✅ Load stock VSS scripts from files with local overrides and preserve user overrides.
- ✅ Include plugin source copies, component licenses and Windows mpv notices. Open the license folder from About.
- [ ] Verify and supply corresponding source for the exact FFmpeg and Windows libmpv builds, including dependencies and build scripts.
- ✅ Replace the legacy VisualSubSync artwork with an original RS icon for the editor, Windows installer and Flatpak.
- ✅ License original gru123 code under MIT and preserve the GPLv2 text for plugins in packages.
- ✅ Inventory root Cargo licenses for six targets and package the jsdifflib notice.
- [ ] Resolve the distribution issues in docs/license-audit.md before the first binary release.
- ✅ Generate Windows ARM64 QuickJS bindings with libclang and allow individual package checks.
- ✅ Release workflow with eight packages, including the x64 Inno Setup installer, Flatpak and SHA-256 checksums.
- [ ] Verify installation and playback on all release architectures.
- ✅ Corrected the macOS ARM64 package check and added a Mac-only build option.
- ✅ A single Tester builds workflow for Windows x64, Linux x64 and Apple Silicon Macs, installation instructions and an English JS guide.
- ✅ Actor picker beside the subtitle number, F9 search and fixed Alt+1–9 assignments saved in the project.
- ✅ Audio, All / Center, Filter and Shot changes can be reordered and moved independently between toolbars.
- ✅ Two toolbar previews support dragging icons between them. The FN selector defaults to the position beside Shot changes.
- ✅ Toolbar switch for forced narrative (FN) views, subtitle counts in the menu and an optional keyboard shortcut.
- ✅ Removed the `demo` directory. Media tests generate their own samples.

A check mark means the feature is implemented. Testing its appearance and behavior on target systems is a separate task.

- ✅ Find, replace, go to subtitle, timing shifts and JS reports with batch fixes respect the active FN view.
- ✅ The report suggests timing fixes for Duration outside the Netflix (NF) profile, line breaks and ways to split long text into two subtitles.
- [ ] Test split suggestions, undo and the report after a batch replacement in the FN view.
- ✅ Shifting from the current subtitle skips hidden rows and checks the order of the entire project.
- ✅ Regular and FN subtitle lists support insertion, deletion, merging, dialogue splitting and gap adjustments. Merging subtitles with different FN assignments is blocked.
- ✅ The FN waveform view supports selection, dragging, overlap prevention, context menus, alternating colors and F5/F6 playback.
- ✅ Regular and FN views calculate gaps, overlaps, CPS, RS and ratings for the selected version. Automatic column sizing ignores hidden subtitles.
- ✅ FN column, three assignment options, list and waveform views, separate SRT exports and project storage for FN assignments. See docs/forced-narratives.md.
- ✅ FN filtering in the player, full-screen FN assignment, TTML/IMSC export for both versions and reading and writing forcedDisplay.
- [ ] Test switching views during playback with overlapping FN subtitles on Windows, Linux and macOS.
- [ ] Test NF suggestion previews and Ctrl-dragging on target systems.
- ✅ NF suggestions show shifts in ms and adjust both boundaries after snapping to a cut or adjacent subtitle. Up to four options remain after checking project order.
- ✅ NF timing suggestions in the report, waveform previews and undoable changes. Separate gap and half-second zones, with Ctrl to bypass snapping.
- ✅ 53 NF guides, children’s and SDH modes, selected punctuation and dialogue rules. See docs/timing.md.
- ✅ Dedicated GPUI scrollbar columns and scrolling in Hotkeys, Theme and Toolbar. Dialogue list separator and higher-contrast menus and tooltips.
- ✅ English README.md with README.pl.md preserved.
- [ ] Add screenshots from the current application to the relevant documentation sections.
- ✅ The Netflix profile runs a built-in JS plugin and temporarily overrides conflicting checks. The report and list share the active profile’s thresholds. Waveform zones extend ±500 ms. Short-gap fixes require visible shot change data.
- [ ] Add profiles for other platforms based on their guidelines, each with its own plugins and conflict lists.
- [ ] Test switching to NF, plugin states, batch fixes and restoration of previous settings in the GUI.

- ✅ After fixes from the subtitle list or report, the open report reruns checks and updates the results and count.
- ✅ Dedicated scrollbar column (16 px, 6/10 px thumb) in the report, JS settings, plugin language picker and voice test.
- [ ] Test scrolling and fixing the last error at different display scales.

- ✅ Waveform shot changes are separate from manually marked scene changes in the voice-over dialogue list.
- ✅ Preferences → Subtitle → Netflix timing. [NF guidelines](https://partnerhelp.netflixstudios.com/hc/en-us/articles/360051554394-Timed-Text-Style-Guide-Subtitle-Timing-Guidelines). Minimum duration of ⅚ s rounded up to a frame, with a gap of 2 frames or ≥ ½ s. Yellow times near visible cuts require dialogue review. End times snap to 2 frames before a cut. The default is 24 fps when FPS is unknown.
- [ ] Test the preset in the application at 23.976, 25 and 30 fps with dialogue spanning a cut and FN subtitles.


## Localization

- [x] ✅ Japanese and Korean interface, API documentation and JS suggestions.
- [x] ✅ Waveform settings use smaller color swatches, two option groups, a settings button beside safety zones and a localized preset name.

- [x] ✅ Simplified Chinese (zh-Hans) and Traditional Chinese (zh-Hant) interface, language names, API documentation and JS suggestions.

- [x] ✅ English always appears first in the menu. Other languages are sorted by code.

- [x] ✅ Isolated the Preferences tab test from the GPUI test macro.

- [x] ✅ API documentation, tooltips and JS editor suggestions in EN, PL, FR, IT, ES-ES, ES-419, EL, DE and UK.
- [x] ✅ Reviewed EN/PL, placed English first, added FR, IT, ES-ES and ES-419 and refreshed the system menu on language changes.
- [x] ✅ The list menu uses configured shortcuts. Localized messages include counts for file deletion, assignments, review and subtitle replacement.
- [x] ✅ EL, DE and UK interfaces. Plural forms in nine languages for deleted files, assignments, items to review and subtitles replacing the list.
- [x] ✅ Preferences, safety zone settings and panel layout widths adapt to translated labels. Preferences tabs wrap on narrow screens.
- [ ] Test tabs, toolbars and buttons when changing languages, scaling the display and resizing the window manually.
- ✅ Plural forms in 13 languages for errors, subtitles, languages, replacements and voice test results. PL and UK plural tests.

## Colors, hotkeys and slow drives

- [x] ✅ Cream-colored Top and scene start markers in selected rows.
- [x] ✅ Preview after selection ends, coalescing of queued mpv commands after wake-up and player process shutdown off the GUI thread.
- [x] Compared four Baguette screenshots. Added shifts from the current subtitle, navigation between silent zones and an overlap prevention toggle.
- [x] ✅ Independent VO and VO#2 offsets with a warning, persistent indicator, undo and redo, project storage and waveform timecode support.
- [ ] Check warnings and indicators for shifted originals in narrow panels.
- [x] ✅ Project checkpoints for VO and VO#2, waveform markers, differences from the first checkpoint, navigation and offset restoration.
- [x] ✅ Project translation memory (TM) supports exact repeats with one-to-one matching, usage counts, FN views, previews and undoable replacements.
- [x] ✅ Manual encoding selection when opening subtitles and either original in Project Properties.
- [x] ✅ TM scans series folders recursively and lets users select new projects before linking.
- [x] ✅ TM uses a dark background, matching accents on both panels, aligned labels, an arrow beside the submenu name and a separate metadata line.
- [x] ✅ TM prevents repeated Alt+Enter replacement, compares both sources under the appropriate field and shows context beside the score.
- [x] ✅ Two-line TM display, word and number comparisons, abbreviated episode names and wrapped results.
- [x] ✅ Shared document and subtitle encoding detection in the editor and TM, including Windows-1250 and ISO-8859-2.
- [x] ✅ TM searches both originals in linked projects and shows context, usage counts, differences and a suggestion below the editor with Alt+Enter support.
- [x] ✅ Automatic TM similarity indicator, matches from 70%, manual project linking across subfolders, refresh and unlink options.
- [ ] Test checkpoints and TM replacement in the GUI with two originals and in the FN view.

- [x] Theme-independent WAV palette with nine swatches, including the active subtitle background, and a color reset option.
- [x] [Hotkeys](docs/keyboard-shortcuts.md) include Spirit on first launch, Enhanced, Baguette, the Greek VSS 2 edition and named custom presets. A shared editor covers three modes, search and conflict resolution.
- [x] Background tasks read projects, subtitles and originals, start FFmpeg and FFplay, wait for processes, autosave before playback and check recent paths.
- [x] About shows the logo, version, copyable commit ID, license, authors, VSS edition links and thanks to niksedk. Preferences includes a voice classification test.
- [x] ✅ INI and JSON presets load and JS plugin and backup directories are created off the UI thread.
- [x] ✅ Background writes for settings.json and .vssprj projects preserve the last settings change on exit and protect the original project.
- [x] ✅ Manual subtitle saves and .bak backups run off the UI thread and protect reference files and edits made during saving.
- [x] ✅ Empty SRT files are read in the background on close. Retry allows confirmation without waiting for the drive.
- [x] ✅ Preferences, Error report and Toolbar window positions and sizes are read and written in the background and cached for the session.
- [x] ✅ The JS editor opens files, validates names, saves and restores defaults off the UI thread.
- ✅ The user’s initial HDD wake-up test passed.
- ✅ Background loading of settings.json and jsplugin/params.json at startup. The report and JS editor use cached parameters.
- [ ] Verify Timing mode in a running copy of the Greek VSS edition. Add shortcuts as missing features are ported, including online suggestions.

## Plugins and error reporting

- [x] Preferences and Error report load the catalog and scripts in the background. Local changes are marked without checking the disk on every redraw.

- [x] The (Spirit) label identifies 14 searchable plugins from Baguette’s PluginOriginTag list.

- [x] GPUI Kit color picker with palette, HSL and HEX. The JS editor supports word wrap (Alt+Z) and API headings without Markdown markup.

- [x] Original JS parameter names with tooltip descriptions, visible edit fields, language and conflict details and a Spirit / VSS 2 / Enhanced / Custom preset selector.

- [x] Two-column JS tab with search, colors and tooltips. Report sorting in Error checking. Consistent resize handles inside windows.

- [x] JS support for Languages, ExcludedLanguages and ConflictsWith, searchable language selection, conflict resolution and PL/EN API descriptions.

- [x] QuickJS support for Baguette scripts and API extensions for actors, VO, VO2, video and speaker diarization.
- [x] Plugin selection, colors, parameters and settings for Spirit, VSS 2 and Enhanced.
- [x] JS plugin language restrictions, duplicate suppression and temporary Line settings for Italian and Greek.
- [x] Separate, maximizable JS editor with line numbers, syntax highlighting, indentation, bracket completion and matching.
- [x] Find and replace, API object suggestions and QuickJS error locations.
- [x] Go to Definition within the current script and Show Code Actions for commenting and uncommenting lines.
- [x] Polish and English API documentation in the JS editor, examples, hover tooltips and a Spirit / VSS 2 / Enhanced settings button on every Preferences tab.
- [x] Tooltips and completion descriptions for documentation with LF or CRLF line endings, plus tooltips in HasError and FixError definitions.
- [x] Color-coded PL/EN JS documentation, object and parameter descriptions, a tooltip delay and eight examples tested in QuickJS.
- [x] Previews of checks, fixes and actions on a copy of the subtitles.
- [x] Local plugin overrides, change indicators, folder access and restoration of defaults.
- [x] Toolbar access to the report, continuous scrolling, subtitle selection without closing the report, context actions, sorting and tooltips.
- [x] Preferences and Error report can be moved by the title bar and resized from all four edges and corners. Each window saves its own position and size.
- [ ] Test the editor, tooltips, resize handles and scrolling on Windows at different display scales with MPV active.

## Audio and subtitles

- [x] Model and add-on folder selection on first use and in Preferences, with available disk space on Windows, Linux and macOS.
- [x] Experimental audEERING test using subtitle timings without diarization, with audio preview and TSV results copied to the clipboard.
- [x] Manual marking of expected grammatical gender and an agreement report with a separate count of inconclusive lines.
- [ ] Measure accuracy on real dialogue, including audio processed by RoFormer.

- [x] Standalone RoFormer tool with range validation, reuse of existing output and separation time estimates.
- [x] Isolated audio available for the waveform, playback, transcription and diarization.
- [x] Speech-to-text (STT) track and range selection, including a test of the first five minutes.
- [x] Automatic completion of empty Actor fields and session updates to names while preserving manual corrections.
- [x] When the list is empty, choose between blank subtitles and transcription using existing diarization results.
- [x] SRT actor assignments stored in the VSSPRJ project.
- [x] Reworked diarization setup with separate steps and links, token detection, permission checks before download, component status, cancellation, installation repair and a direct path to analysis.
- [ ] On Windows x64, test a clean installation, interruption and resumption, and a Community-1 download using a real Hugging Face account.
- [x] STT window height adapts to selected features. Fields and footer are aligned. A missing token warning appears only for new diarization.
- [ ] Test the full workflow on user files from separation through reopening the project.
- [x] Single-line status bar, CPU indicator when Vulkan decoding is unavailable and details in shot change diagnostics.
- [x] ✅ The interface uses English keys directly. Expanded PL and UK plural tests and corrected gender labels and DE, EL, UK and PL translations.
- [x] ✅ English DOCX field names and export defaults, English defaults for new subtitles and Python discovery independent of the author’s local paths.

## Interface and platforms

- [x] ✅ The empty screen shows all columns. Once a document loads, visibility reflects the format, originals, FPS and hidden columns.

- ✅ Removed Settings shortcuts for dialogue markers and WAV display. Both remain in Preferences. Removed duplicate font, backup, statistics and color settings. Time format is in View.

- ✅ Full-screen playback refreshes the paused frame when the subtitle size changes or resets.

- ✅ Esc returns from full-screen playback to the editor even when assigned to Stop.

- ✅ The safety zone configuration link matches the waveform option row height.

- ✅ Full-screen playback supports 1×, 2×, 4× and 8× speeds, mute and adding FN subtitles with actor selection while paused.

- ✅ Toolbar settings use aligned tiles with checkmarks, a labeled preview separated from filters and an OK button matching Preferences.
- [x] ✅ New script creation in the JS editor and plugin settings, with a VSSPlugin template, filename validation and protection against overwriting files.
- [x] ✅ Full-screen ASS subtitle scaling from 10–300%, reset to the file style and independent scaling for the open video.

- [x] ✅ Full-screen playback starts at the active subtitle or at the beginning of the video when no subtitles are loaded.

- [x] ✅ Explicit SVG colors in toolbar previews and command tiles for both themes.

- [x] ✅ Toolbar settings remember window size and support automatic tile layout, search and eight categories shared with hotkeys.
- [x] ✅ Icons for 181 commands, drag-and-drop placement of icons and the clock in the preview, reset to defaults, saving on confirmation and support for older visibility settings.
- [ ] Test dragging in the toolbar preview, resizing and persistence after restart on Windows, Linux and macOS.

- [x] Pride and Prejudice and Sense and Sensibility themes.
- [x] Corrected icon positions on the lower toolbar.
- [ ] Audit all windows and menus for PL/EN translations, consistency, missing options, messages and behavior without an open project.
- [x] Initial review of Windows dependencies and libmpv Render API capabilities.
- [ ] Isolate platform-specific code and benchmark the libmpv Render API prototype.
- [x] Native macOS application menu, ⌘ shortcuts and a title bar layout that keeps window controls clear of the menu.
- [x] Linux and macOS data paths and Python environments, Whisper CPU support and Linux x64 transcription tests with and without VAD.
- [x] Manually triggered workflow for Linux x64 and macOS ARM64 archives.
- [x] ✅ Removed the sample media and preview instructions from the repository and tester packages.
- [ ] Verify both archives on their target systems.
- [ ] Deliver Linux and macOS versions, including Apple Silicon, with automated builds and installation packages.

## Team collaboration

### Work offline first

- [ ] Add persistent subtitle IDs and revisions, track origins through splits and merges, and provide history and version comparisons.
- [ ] Create a series bible, a glossary with accepted inflections and rules for how each character addresses another starting at a specified line.
- [ ] Divide work by character count and scene breaks. Allow manual boundary adjustments on the waveform and distribute assignments with read-only context.
- [ ] Provide predefined roles and statuses, revoke approval after edits and distinguish questions, comments and suggestions by color and shape.
- [ ] Merge by ID, preview conflicts and let the project lead resolve them. Report inconsistent terminology, forms of address, timing at boundaries, missing material and open questions.

### Synchronization

- [ ] Share the glossary and questions in real time.
- [ ] Support an embedded or standalone server, offline revisions and conflicts, expiring locks on text and timing, and undo for each user’s own changes.
- [ ] Check video compatibility using FPS, duration and an audio fingerprint. Support joint review sessions.

## Deferred

- Text Pipe — continue using STT and external script conversion tools for now.
