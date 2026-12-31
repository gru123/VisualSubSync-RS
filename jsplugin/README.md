# JavaScript plugins in VisualSubSync RS

In **Preferences → JS plugins**, enable the scripts you need and click **OK**. **Tools → Error report** runs the enabled checks and lists registered actions. You can also use the checked-page icon beside the clock or assign a shortcut in each work mode. See the [API reference](API.en.txt) for details.

Keep the **jsplugin** directory next to the executable, including inside **bin** for Unix release archives. RS reads the stock scripts once at startup. User overrides take priority. Restart after replacing stock files. Cargo builds in their original target directory can use the checkout. The Netflix check remains part of RS.

## Languages and conflicts

Select a script, including a disabled one, and click **Change…** beside **Languages**. Choose the script defaults, all languages, only selected languages or all except selected languages. Search by name or code and select multiple entries. An empty inclusion list disables the script everywhere. Confirm both dialogs. RS stores the selection by filename so it survives script updates.

Save this example as `polish.js` in the user plugin folder. No rebuild is needed.

```js
var VSSPlugin = {
  Name: "Polish quotation marks",
  Description: "Detects an English opening quotation mark.",
  Languages: ["pl"],
  ConflictsWith: ["other_quotes.js"],
  HasError: function (s) {
    return s.Text.includes("“") ? "Check the opening quotation mark" : "";
  }
};
```

For a general check, try `ExcludedLanguages: ["el", "it"]`. Missing or empty declarations allow all languages. Exclusions take precedence when both lists are present. RS compares the base language code without the region. Scripts may impose further conditions in `HasError`.

`ConflictsWith` accepts filenames ending in .js, including paths such as `user/name.js` or `general/action_name.js`. Conflicts work in both directions and apply to scripts active for the current language. Confirming a switch disables the listed plugins globally. Assign disjoint language scopes to use them in different languages. If a language change or script update introduces a conflict, resolve it in Preferences before running the report. Manual editor tests still run on a copy.

## Check compatibility

**Spell checking → Dictionary language** determines the target language returned by `VSSCore.GetTargetLanguage()`. Interface and audio languages have no effect. Grayed-out entries retain their checkmarks but the report skips them. Select a name to see why.

| Checks | Dictionary language |
|---|---|
| ITASA – Common errors and Row splitter | Italian |
| Fansubbers.gr Greek typography | Greek |
| Spelling common errors: French, Style: French and Tu / vous: French | French |
| Typography | French or English |

For Italian, ITASA – Row splitter sets the Line check's character limit (45 by default). For Greek, Greek typography sets it to 42 by default when ParamCheckLineLength is enabled. Both allow two lines with the same character limit. Row splitter handles Italian wrapping. Disable the overriding check to restore the previous Line settings.

[Baguette](https://github.com/ChippedW/VisualSubSync_Baguette/blob/b05cd33afeec8bc89d41ad3d02c615c70665ef0b/CHANGES.md#L50-L58) hides four older checks. RS keeps them available individually. Line suppresses Too long line and Too many lines, Tag suppresses Un-closed tags, and Scene change suppresses Flashing.

## Script editor

Choose **New script…** or select a plugin and click **Edit script…**. The resizable editor supports syntax highlighting, line numbers, automatic indentation, bracket completion and matching, and find and replace. Type `CurrentSub.`, `VSSCore.`, `VSSRS.Video.` or `SceneChange.` for API suggestions.

- **Test** runs the current code on a copy in a fresh QuickJS context. It displays up to 100 findings, tests `FixError` and up to eight actions, and previews changes and `ScriptLog` messages. It leaves the document and files untouched.
- **Save** or **Ctrl+S** validates the script and writes the local file independently of Preferences. Check the message and line number below the code for errors. Reopen files changed on disk before saving.
- On Windows, local overrides live in `%LOCALAPPDATA%\VisualSubSync-RS\jsplugin`, for example `case.js` or `general\action_extend.js`. They replace built-ins with the same ID and appear as modified. Restoring the default loads the embedded code into the editor. Save to remove the override. Custom `user/` scripts have no embedded version.
- **Plugin folder** opens the script directory. Use trusted UTF-8 files smaller than 1 MiB. A file matching an enabled plugin can run automatically.

## Settings and reports

Search by plugin name or filename. Search for `Spirit` to see the 14 scripts identified with that edition in Baguette. The label identifies the edition, not sole authorship. Select a script to see its description and parameters. Hover over disabled entries for explanations. Amber indicates a conflict. Hover over a JS parameter name for its description and unit, then click the value to edit it. Use **Change…** beside the color sample to choose a palette color, adjust HSL sliders or enter RGB such as `#3787FF`. Confirm Preferences. GUI settings override `params.json`.

The footer shows the current preset. Spirit, VSS 2 and Enhanced change reading speed, wheel behavior, shot change visibility and Speed parameters. Manual adjustments select Custom. Enable Speed separately.

Under **Error checking**, sort by color (default), time, plugin or message. Start time breaks ties. Resize the report by dragging an edge or corner. Preferences and the report remember their sizes independently.

Click or double-click to highlight a subtitle without closing the report. Scroll continuously and use Ctrl or Shift to select rows. Right-click to fix the selection, all errors from a plugin or all errors with the same message across the report. Checks without `FixError` require review. Clear removes report entries only. Checks run again after a fix.

Under **JS actions**, **Run** can change multiple subtitles. **Ctrl+Z** reverses the operation. Edit mode rejects timing changes and deletions. Repeat the check after editing. Messages and action names retain the author's language.

Default checks cover timing against the original, series of fast subtitles, shot changes, merge opportunities and unclosed tags. Quick stats and Extend actions are available. Enable other scripts individually, including language rules and checks that overlap with Rust features.

## Custom script

On Windows, save this UTF-8 file as `%LOCALAPPDATA%\VisualSubSync-RS\jsplugin\actor.js`. Create the folder if needed. Enable `user/actor.js` in Preferences. RS reads user scripts when opening Preferences and before checks.

```js
VSSPlugin = {
    Name: "Missing actor",
    HasError(sub, previous, next) {
        if (!VSSRS.SupportsActors || sub.Actor.trim()) return "";
        const voice = VSSRS.Speakers.find(v => v.Start < sub.Stop && v.Stop > sub.Start);
        return voice ? "Check speaker " + (voice.Name || voice.Id) : "Unassigned";
    }
};
```

QuickJS receives an isolated copy. RS validates edits after each action or fix and discards edits made during checks. Scripts have no Node.js, filesystem or network access. The JS runtime has a 96 MiB memory limit and a three-second interrupt timeout.

## VSS compatibility

- `VSSPlugin.HasError(current, previous, next)` returns an empty string or error message. Missing neighbors are `null`. Optional `FixError` takes the same arguments.
- `VSSCore` provides `GetFirst`, `GetNext`, `GetPrevious`, `GetSubCount`, `GetSubAt`, `GetFirstSelected`, `GetNextSelected`, `GetVOCount`, `GetVOAt`, `GetAudioCursorPosition`, `GetTextSelectionStart`, `GetTextSelectionLength`, `GetTargetLanguage`, `GetPluginParamValue`, `RegisterJavascriptAction` and `DeleteSubtitle`. Text positions use UTF-16 and CRLF. `MeasureStringWidth` uses the RS measurement font on Windows and an approximation elsewhere.
- `GetSubAt(0)` returns the first subtitle with `Index` 1. `DeleteSubtitle` uses one-based numbers. Properties include `Start`, `Stop`, `Text`, `StrippedText`, `Actor`, `Style` and `DurationMs`. Format and mode permitting, scripts may change text, start, end and actor.
- `SceneChange` exposes `Visible`, `StartOffset`, `StopOffset`, `FilterOffset`, `GetCount`, `GetAt`, `GetNext`, `GetPrevious` and `Contains`. Bounds are inclusive. Missing times return −1.
- `LoadScript` exposes the packaged common libraries. `ScriptLog` logs messages. Actions use `onExecute`. JS shortcuts cannot override RS bindings. Rust handles UI columns and events.

Set defaults in `params.json` beside user scripts. Match the exact plugin Name and JS parameter. This example allows a 350 ms delay against the original.

```json
{"VO timing":{"ParamMaxDelay":350}}
```

## VSSRS extensions, version 1

Times use milliseconds. VSSRS indices start at zero except for audio track numbers.

| Member | Meaning |
|---|---|
| Version, SubtitleFormat, SupportsActors, EditLocked | API version, format, actor support, timing lock |
| ActiveIndex, SelectedIndices | Current subtitle and selected indices |
| Selection | Waveform [start, end] or null |
| GetVO2Count(), GetVO2At(i) | Second original |
| Speakers | Speaker intervals with Start, Stop, Id, Name |
| Video.HasVideo, DurationMs, Width, Height, Codec, AspectRatio, TenBit | Video metadata and dimensions before rotation |
| Video.AudioTrack, Video.Channels, Video.AudioTracks | One-based number, channel count and tracks with Label, Codec, Channels, Center |
| Video.Fps, Video.FpsRatio | Frame rate and [numerator, denominator] or null |
| FrameToMs(f), MsToFrame(t) | Rounded project-rate conversions, null without FPS, approximate for variable frame rates |

## Credits

[VisualSubSync Baguette, b05cd33](https://github.com/ChippedW/VisualSubSync_Baguette/tree/b05cd33afeec8bc89d41ad3d02c615c70665ef0b/jsplugin), GPL v2. See [LICENSE](LICENSE) and individual file headers. Thanks to the VSS authors, Spirit, Nathbot, ChippedW and all script contributors.

RS changes include UTF-8 conversion of itasa.js, explicit dependencies for ITASA and Quick stats actions, optional Resync globals and use of known video FPS in common.js.
