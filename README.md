<img src="resources/vss.svg" width="72" alt="VisualSubSync RS icon">

# VisualSubSync RS

A Rust port of [VisualSubSync](https://www.visualsubsync.org/) for editing and timing subtitles against audio and video. Built with GPUI Kit. Rust port by **gru123**, with contributions from OpenAI Codex.

[Polish documentation](README.pl.md) · [Timing and quality control](docs/timing.md) · [Forced narratives](docs/forced-narratives.md) · [JS plugins](jsplugin/README.md) · [Releases](#releases) · [Tester builds](#tester-builds)

Original RS code owned by gru123 is available under the [MIT License](LICENSE) for commercial and noncommercial use. Retain the copyright and permission notice. [Plugins](jsplugin/README.md) and other third-party materials retain their own terms.

See the [development checklist](TODO.md) for completed work and pending platform tests.

## Getting started

1. Open a subtitle file or create a project. Add the video or audio track and check its frame rate.
2. Select a row to locate its dialogue on the waveform. Use Timing mode to adjust boundaries and Edit mode to work on the text.
3. Open **Error report** to inspect issues. Select a result to navigate to its cue. Right-click for available fixes.
4. Save the subtitles and the project. Keep the original media and reference files accessible.

In **Find**, select **Text** or **Actor** at the bottom. Find next, filtering and replacement use that column. Actor is unavailable when the current view has no actor names.

**Help → Check for updates** checks GitHub Releases. Notifications and automatic downloads are separate and off by default. When either is enabled, startup checks run in the background at most once per 24 hours, including failed attempts. Manual checks bypass the cooldown. Checks require curl and HTTPS access to GitHub.

On Windows x64, installations made with the new Inno Setup installer can **Update automatically on exit**. After a successful download, Windows PowerShell verifies the SHA-256 hash again and applies the update after the editor exits. When runtime dependencies match, only the compressed executable is fetched from the release ZIP. This leaves local documentation and installer metadata unchanged. Otherwise the full installer is used. Disable automatic updates before quitting to cancel installation. On portable builds and other platforms, use **Help → Open updates folder** and install the downloaded package manually.

Projects open even when linked files are missing. Check the status bar for skipped paths. If the translation is missing, the editor opens blank without a save target. Reattach missing tracks before saving the project if you want to keep those links. Missing waveform caches are rebuilt from available audio.

New subtitles start blank. Set a custom starting text in **Preferences → Subtitle**. The **Dialogue list (DOCX)** form uses the interface language for its document text, title card names and highlight markers. Custom entries persist across language changes.

**File → Save as…** (Ctrl+Shift+S) writes a new subtitle file. An open RS project follows the saved file, including after SRT to ASS conversion. The project keeps forced narrative flags and a backup of actor names. When opening an ASS project, a nonempty actor in the ASS file takes precedence. For a legacy project, save an RS project copy to keep the original project unchanged.

In **File → Project properties**, click **Clear** beside either original to detach it without deleting the file. Save the project to keep this change.

## Editing and review

- To correct a single original, open the delay menu above **Original #1** or **Original #2**. Choose a step or use **Custom** to enter the total offset in milliseconds. For example, enter **−500** (type `-500`) if the original appears half a second late. Program timecode sets the common time origin and stays unchanged.
- Confirm the warning when leaving zero. An amber border and signed value mark a shifted original. Use **Undo** or **Redo** in its own menu, or **↺ 0 ms** to reset it. Save the project to keep both offsets. Only the current offsets are saved. The original files and translation timings are untouched.
- To check for drift, align an original near the beginning, then open its delay menu and choose **Sync checkpoints → Save current offset**. Repeat later in the film. Each checkpoint shows the time, saved offset and difference (Δ) from the earliest checkpoint. The waveform shows cyan marks at the top for Original #1 and amber marks at the bottom for Original #2. Save the project to keep them.
- Use **Go to** on a checkpoint to inspect that moment. Choosing **Delay** applies its saved offset to the entire original. Checkpoints do not stretch or retime individual sections.
- The editor and translation memory read UTF-8, BOM-marked UTF-16 and older subtitle encodings. Automatic detection checks the BOM first, then valid UTF-8, then uses chardetng. To override a guess, open **File → Project Properties** and choose **Encoding** beside the subtitle or original you want to open. Select the encoding and pick the file. This applies to one read only. A BOM still takes priority. Check accented letters before saving, particularly in short files. Subtitle output remains UTF-8.
- **TM** shows matches from the active subtitle view. Linked episodes are searched across both original slots. Matching ignores formatting tags, line breaks, extra whitespace and apostrophe variants. **100%** means the normalized sources match. Scores of **70–99%** measure character similarity. Both TM panels use matching left borders. The borders and score are green for exact source matches and blue for partial matches. The tooltip brackets changed words in both sources. Short lines with fewer than five letters or digits are available in the menu without highlighting.
- With an original loaded, the fixed-height strip aligns the suggested translation with the subtitle editor. Under the matching original, **↑** shows the current source and **TM** shows the earlier source. Both lines highlight changed words in blue and changed numbers in amber. Hover for the full episode name, original slot and comparison. The TM menu wraps longer entries and shows the episode, subtitle number and actor on a separate line below each translation when available. Click it or press **Alt+Enter** to replace the current text immediately. If the current text already matches any eligible suggestion from either original, the strip and shortcut stay inactive. Use the TM menu to choose another version explicitly. Existing bindings take priority. Use **Undo** to revert. Open **TM** to review other suggestions before applying them. Ties favor the current project and matching actor. Counts include qualifying occurrences across both slots, counting each subtitle once.
- Choose **TM → Add series folder…** to search a folder and its subfolders for `.vssprj` files in the background. The checklist shows relative paths and preselects every new project. The current project and existing links are skipped. Uncheck unwanted episodes and click **OK**, or cancel to leave links unchanged. Scan again to find later episodes. **TM → Add projects…** still lets you pick individual files. Save your current project to keep the links. Only unambiguous one-to-one pairs in the active subtitle view are eligible.
- **TM → Linked projects** lets you refresh saved translations or unlink an episode without deleting its files. A warning identifies unreadable projects. Projects with no usable pairs show **No results**. Keep the linked projects, translations and originals together when moving a series. Only directly linked projects are read.
- Choose an actor next to the subtitle number. Press **F9** from the text or subtitle list, type the first letters and press **Enter** to accept the first match. **Esc** cancels the search. Both return to the text. Type directly in the actor field to enter a name without completion.
- Pass a `.vssprj` path to the executable to open that project instead of the most recent one. On Windows the installer adds VisualSubSync RS to **Open with**. Choose **Always** to make it the default.
- After timing edits, the list follows start times. Equal starts keep their relative order. The active cue and selected cues follow their new positions.
- **Alt+1** through **Alt+9** assign frequent actors to the selected subtitles. Open the actor menu to see the numbers. Existing hotkeys take priority. Save the **.vssprj** project to keep these assignments. Actors keep their numbers while they have at least one subtitle. The most frequent unassigned actor takes a vacant number. Ties are resolved by name. Opening a subtitle file alone starts a new set.
- Use the **FN** column to assign cues to regular subtitles, forced narratives or both. Use **FN · All ▾** on the upper toolbar next to the shot change menu to switch the table, waveform and player together. Right-click a table heading to export either version as SRT, TTML or IMSC. Search, replacement, delay, list and waveform edits, playback and JS error checks follow the selected version. Gap and overlap warnings, CPS, RS and reading ratings use the same cues. Keep the master file and the RS project together.
- Compare the translation with up to two reference tracks. Inspect duration, gap, reading speed, line length and balance in the subtitle table.
- ✅ In **Preferences → Subtitle**, choose Perfect (RS 20), Good (26.95), A bit fast (30.95), Fast, acceptable (34.95) or RS 23. This target guides scripts when extending subtitles. With Netflix timing off, use **Baguette** to apply one of 14 [subtitle profiles](docs/timing.md#baguette-profiles).
- Use **Preferences → Subtitle → Netflix timing** to select a language guide, audience and SDH setting. The report uses the same timing and reading limits as the grid. See [coverage and limitations](docs/timing.md).
- Right-click a Duration or Netflix timing issue and hover over a proposed interval to preview it on the waveform. For long plain text, the report can suggest a line break or a split into two cues. Signed offsets show how far each edge moves in milliseconds. Hold Ctrl to bypass shot magnets while dragging.
- Configure shortcuts by work mode in **Preferences → Hotkeys**. In **Settings → Toolbar**, click a tile to show or hide a command. Drag icons between the **Upper** and **Lower** previews or onto another icon to change the order. You can also drag **Select audio**, **All / Center**, **Filter** and **Shot changes** independently. These controls stay visible on whichever bar you choose. Drop on empty space to append an item. Click **OK** to save both bars. Long command lists and theme galleries have separate scrollbars.
- ✅ Edit all three **Shot change safety zone offsets** directly below **Minimum gap** in **Preferences → Subtitle**. Click a unit to switch between milliseconds and frames. Outside Netflix timing, the before and after values control the brown band. The filter sets the violet range on each side of the cut. **Minimum gap** controls spacing between subtitles independently.
- Use **Preferences → WAV display** to customize the waveform. Shot changes are camera cuts. Mark narrative scene changes separately for the voice-over dialogue list.
- **Preferences → JS plugins** lists scripts while their settings load. If no scripts are found, the tab shows the expected folder. Restore the complete `jsplugin` directory next to the executable and restart. Missing stock scripts can also be recovered from the packaged `licenses/jsplugin` copy.
- Inspect scripts and language restrictions in **Preferences → JS plugins**. Saved plugin choices survive switching the Netflix profile off and on. The editor loads external defaults from `jsplugin/params.json` at startup. Restart after editing that file. Preferences take priority.

## Releases

[Latest release, installation and change log](https://github.com/gru123/VisualSubSync-RS/releases/latest)

The Linux x64 Flatpak installs a 256×256 PNG launcher icon.
Open **Help → About** and click the MIT link for [component licenses](docs/licenses.md). See the [distribution review](docs/license-audit.md) before publishing binaries.

**Actions → Release packages** builds six binaries and eight distribution packages. If Apple Silicon runners are unavailable, select **Cross-compile Apple Silicon on Mac Intel**. The workflow verifies the target architecture with `lipo` before signing. Leave the tag empty to check one platform or all platforms without publishing. Windows ARM64 uses LLVM libclang to generate QuickJS bindings. Enter a fresh tag such as `v0.1.0-beta.1` to publish the selected revision, or push a version tag such as `v0.1.0`. After all builds succeed, GitHub marks the release as Latest. Hyphenated versions retain a test warning in the notes. The workflow checks eight packages, lists SHA-256 checksums in the release notes, uploads to a draft and publishes only after all uploads succeed. GitHub provides the RS source as ZIP and tar.gz. Existing releases are never overwritten. Review redistribution rights for the application, linked dependencies and bundled tools before tagging.

| System | Downloads | Runtime requirements |
|---|---|---|
| Windows x64 | Portable ZIP or per-user Inno Setup EXE | Both include libmpv, Vulkan loader and FFmpeg. See the Windows driver and runtime notes below. |
| Windows ARM64 | Portable ZIP | Native ARM64 media tools and Vulkan loader included. Install the [ARM64 Visual C++ runtime](https://aka.ms/vs/17/release/vc_redist.arm64.exe) and a current GPU driver. Automatic speech environment setup requires Windows x64. |
| macOS ARM64 | tar.gz for Apple Silicon (M1–M5) | Install Homebrew and ffmpeg-full as described below. |
| macOS x64 | tar.gz for Intel Macs | Follow the same Homebrew instructions on an Intel Mac. |
| Linux x64 and ARM64 (aarch64) | One tar.gz per architecture | FFmpeg tools are included. Use an Ubuntu 24.04-compatible desktop with Vulkan and working portal services. |
| Linux x64 | Flatpak single-file bundle | Requires Flatpak and the Freedesktop 25.08 runtime. Includes FFmpeg. |

Extract a release tarball in a new directory and run `./vss-dark` there. The launcher finds bundled tools or Homebrew's ffmpeg-full. Both macOS executables use ad hoc signatures without notarization. Windows builds are unsigned. Models and tokens are separate on all platforms.

To install the Flatpak on Ubuntu, run these commands from the download folder. The app needs access to home files for projects and sidecars, graphics, audio and network access for downloads. Host Python environments are isolated from the sandbox. Use the tarball for external speech tools.

```sh
sudo apt install flatpak
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Platform//25.08
flatpak install --user --bundle VisualSubSync-RS-linux-x64.flatpak
flatpak run io.github.gru123.VisualSubSyncRS
```

## Tester builds

In **Actions → Tester builds → Run workflow**, select a branch and start the three native release builds together. The Windows and Unix workflows also run independently. For a Mac-only build, run **Linux and macOS preview** and select **Build only the Apple Silicon package**. Regular branch pushes do not trigger builds. Download the matching artifact within 14 days. Each includes the revision, license and documentation. Keep the jsplugin folder next to the executable. It contains the stock checks, actions and shared JavaScript libraries. Interface translations, Hunspell and speech helper scripts are compiled into the editor.

Public workflow artifacts are accessible to signed-in GitHub users. Extract the entire ZIP. On Linux and macOS also extract the inner archive with `tar -xzf vss-rs-*.tar.gz` in a new directory containing only the selected archive.

### Windows x64

Download **vss-dark-windows-x64**. Keep the executable, libmpv, Vulkan loader and FFmpeg tools together. Start `vss-dark.exe`. No Rust toolchain is needed. The package includes [FFmpeg essentials](https://github.com/GyanD/codexffmpeg/releases/tag/9.1), [libmpv](https://github.com/shinchiro/mpv-winbuild-cmake/releases/tag/20261210) and the [LunarG Vulkan loader](https://vulkan.lunarg.com/sdk/home).

- Click **Copy** beside a speech error, the status message or a log entry to copy the complete message, including line breaks.
- In **Speech to text → Advanced → Device** on Windows, choose **Auto** (default), **GPU (Vulkan)** or **CPU**. RS remembers this choice for Whisper. Auto retries a failed native Vulkan run once on the CPU. GPU disables the retry. CPU bypasses Vulkan. The first retry downloads a verified 18.5 MB runtime. It reuses the same model, audio selection, silence detection and speaker data. CPU transcription can take longer.
- Install the [Microsoft Visual C++ x64 runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe) if missing. Update the graphics driver from Intel, AMD or NVIDIA for Vulkan support. The loader alone cannot provide a GPU driver.
- For speech helpers that run outside the program directory, add the extracted folder to your user PATH. For one PowerShell session, open that folder and run `$env:Path = "$PWD;$env:Path"` followed by `.\vss-dark.exe`.
- Windows uses libmpv for native playback. If initialization fails, check the DLLs and driver. FFmpeg and ffplay provide fallback playback.

### Linux x64

Download **vss-rs-linux-x64**. Use Ubuntu 24.04 x86-64 with a Vulkan-capable desktop. Install the system multimedia tools, desktop libraries and optional speech prerequisites, then start the editor from the extracted directory.

```sh
sudo apt update
sudo apt install ffmpeg libvulkan1 mesa-vulkan-drivers libxkbcommon-x11-0 libwayland-client0 libx11-xcb1 libfontconfig1 libasound2t64 xdg-desktop-portal python3.12-venv
ldd ./vss-dark | grep 'not found' || true
./vss-dark
```

For NVIDIA, install the recommended proprietary driver through **Software & Updates → Additional Drivers** and reboot. If the file picker fails, install the desktop portal backend for your desktop, for example `sudo apt install xdg-desktop-portal-gtk`. The archive contains `libraries.txt` from the build host. Older distributions may require a local build.

### macOS Apple Silicon

Download **vss-rs-macos-arm64** for an M-series Mac. Install [Homebrew](https://brew.sh/) and follow its shell setup instructions. In Terminal, from the extracted directory, run the following. Repeat the export when starting from a fresh shell. The full FFmpeg formula provides ffplay and subtitle rendering.

```sh
brew install ffmpeg-full python@3.12
export PATH="$(brew --prefix ffmpeg-full)/bin:$(brew --prefix python@3.12)/bin:$PATH"
./vss-dark
```

The executable has an ad hoc signature and is not notarized. For a trusted build blocked by Gatekeeper, use **System Settings → Privacy & Security → Open Anyway** after the first launch attempt. Keep system security enabled.

### Playback and optional downloads

Linux and macOS use FFmpeg video preview and ffplay audio. Installing mpv separately does not enable the Windows native player. Verify `ffmpeg -version`, `ffprobe -version` and `ffplay -version` in the launch shell. Check that `ffmpeg -filters` includes `ass`. Open your own two-track video and matching subtitles, switch audio tracks and check the waveform and playback.

Speech models, speaker recognition weights, language dictionaries and personal tokens are excluded. Use **Settings → Spell checking** for dictionaries. For transcription, open **Tools → Speech to text**, select a model and a writable storage folder, then allow the first download. Windows provisions its private Python runtime. Linux and macOS use Python 3.11 or 3.12 with venv for experimental CPU transcription. Integrated RoFormer and VoxRex setup requires Windows. For speaker recognition, accept the [Community-1 terms](https://huggingface.co/pyannote/speaker-diarization-community-1), create a [read token](https://huggingface.co/settings/tokens) and enter it in the setup dialog. Allow several GB of free space.

## Build and playback

Install stable Rust, Cargo and FFmpeg. Make sure `ffmpeg`, `ffprobe` and `ffplay` are on PATH. Use a complete checkout including `vendor/gpui-component`.

```sh
cargo run --locked
cargo build --release --locked --bin vss-dark
```

**Windows x64** requires the MSVC Rust toolchain, Visual Studio C++ Build Tools and Windows SDK. For playback keep the distribution's `libmpv-2.dll` and `vulkan-1.dll` beside `vss-dark.exe`.

**Linux and macOS** builds are experimental. On Debian with a Vulkan-capable graphical session install the development packages below.

```sh
sudo apt install build-essential pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libxcb1-dev libx11-xcb-dev libvulkan1 xdg-desktop-portal ffmpeg
```

## Localization

English is the source language. Keep stable keys and placeholders in `locales/en.json` and the matching language catalogs. The interface language controls plural forms in the error report, replacement summary, subtitle counts, plugin language selection and voice test results. The Netflix subtitle guide is independent of this setting.
