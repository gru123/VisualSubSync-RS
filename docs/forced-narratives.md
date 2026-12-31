# Regular subtitles and forced narratives

A forced narrative (FN) can translate a sign, a message or dialogue in another language. In a dubbed version the audience may need that translation even when regular subtitles are off.

## Mark a cue

Open the **FN** cell in the subtitle table. If the column is hidden, right-click a column heading and enable **FN**.

| Cell | Regular export | FN export | Example |
| --- | --- | --- | --- |
| — | Yes | No | Dialogue translated for the subtitled version |
| FN | Yes | Yes | A sign both audiences need to read |
| FN* | No | Yes | A sign that overlaps essential dialogue in the regular version |

For example, keep a dialogue cue and a sign with the same timecodes in the master. Leave the dialogue as **—** and mark the sign **FN***. The two exports will each contain one cue for that interval.

## Review a version

Click **FN · All ▾** on the upper toolbar by default and choose **All**, **Regular subtitles** or **Forced narratives**. The button shows the current view. The menu shows how many cues belong to each version before any text search. A shared cue counts once in each version and once in **All**.

If the selector is hidden, open **Settings → Toolbar**, search for **FN** and enable **Subtitle view (FN)**. You can also right-click a table heading or assign a shortcut in **Preferences → Hotkeys** to cycle through the three views.

The table, waveform, player and Netflix timing check follow the selected view. Use **All** to return to the master. Find, Replace All, Go to and Delay respect the selected version. Closing search restores its full list. Go to uses the original row numbers and rejects a row hidden by the version filter.

Error report plugins receive the selected version as consecutive cues. The report maps results and fixes back to the original row numbers. Reference tracks remain complete. A text filter narrows the table without changing the scope of a report or the Delay command. Use selection delay to shift only highlighted rows.

The gap columns use the next cue in the selected version. Start-time overlap warnings use the preceding cue in that version. Reading speed and ratings also skip hidden cues. For example, an FN-only sign covering a line of dialogue will not affect the dialogue’s reading speed in **Regular subtitles**. In **All**, both cues contribute to the overlap check. A text search alone does not change the reading sequence.

## Edit the list

Insert before or after a cue to use the available time in the selected version. A new cue in the forced view gets **FN***. A new cue in the regular view gets **—**. When inserting across hidden ASS lines, the editor uses an adjacent template, preferring the same style.

**Merge with previous** and **Merge with next** skip hidden cues. For a manual merge or a dialogue, give the selected rows the same FN status first. **Merge sentences** leaves boundaries between different assignments intact. **Split all dialogues** and **Join all lines** operate on the selected version.

Shifting from the current subtitle moves only cues in the selected version, including shared cues. If the shift would move a cue past a hidden row in the master, the editor rejects the entire shift. Use **All** to move both versions together.

Deleting a shared cue removes it from both versions. To keep it in one version, change its FN status instead. Deleting the last visible cue returns to **All**.

## Edit on the waveform

Double-click a visible cue to select its interval. Dragging, overlap protection and the waveform context menu ignore cues in the other version. Previous and next subtitle playback (F5 and F6 by default) and the shortcut that sets the end and advances also skip hidden cues.

Adding a subtitle on the waveform, pasting at the cursor or copying from the original creates **FN*** in the forced view and **—** in the regular view. Choose **FN** in the table to share it. Splitting keeps the original assignment. A shared cue still changes in both versions. Deleting the last visible cue from the waveform returns to **All**.

## Save and export

Save the complete subtitle file and the matching VisualSubSync RS project. Reopen the project to recover the assignments. The project stores timing and occurrence keys for each marked cue. External retiming or reordering identical timestamps can invalidate those keys.

Right-click the table header and use **Save as…** for the required track. The suggested names end in `.full.srt` and `.fn.srt`. Change the extension to `.ttml` or `.imsc` for XML output. These commands export a copy without changing the open master. ASS formatting is removed for plain SRT delivery. Check line breaks and positioning before delivery.

A normal save always writes every cue, even in a filtered view. SRT has no standard per-cue FN flag. These exports do not set a forced-track flag in a video container.

## Forced display in XML

The editor reads and writes [IMSC forcedDisplay](https://www.w3.org/TR/ttml-imsc1.2/#itts-forcedDisplay) in text TTML and IMSC. A cue marked `true` is visible in both regular and forced playback, so it opens as **FN**. A paragraph mixing forced and regular text cannot be assigned a single status. Split it into separate paragraphs before importing.

**FN*** is a project setting. Both **FN** and **FN*** carry `forcedDisplay="true"` in the XML master. Opening that file alone will show both as **FN**. Export the regular version separately to exclude **FN***. This is a text export and does not preserve the source layout or certify IMSC compliance.

The full-screen FN form creates **FN** cues. Change the cell to **FN*** if the sign should appear only in the dubbed version.
