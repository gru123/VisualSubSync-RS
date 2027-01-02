# Timing and quality control

## Select a guide

In **Preferences → Subtitle**, enable **Netflix timing**. Choose the subtitle language and region. The initial suggestion comes from the dictionary. Select **General** to use your own CPS and line limits. The arrow beside the selector opens the corresponding Netflix guide.

Choose **Children’s program** for a younger audience and **SDH** for subtitles for deaf and hard-of-hearing audiences. For example, Polish translations use 17 CPS for adults and 13 for children. Polish SDH uses 20 and 17 respectively. Both use a 42-character line limit.

## Read the results

The profile replaces conflicting built-in checks while keeping unrelated plugins available. Red cells flag duration and gap issues. Amber timecodes indicate shot boundaries that need human review. A blue scene marker belongs to the voice-over dialogue list.

The [general requirements](https://partnerhelp.netflixstudios.com/hc/en-us/articles/215758617) specify 5/6 second minimum and 7 seconds maximum. The [timing guide](https://partnerhelp.netflixstudios.com/hc/en-us/articles/360051554394) also says 4/5 second. RS uses 5/6 rounded up to whole frames, giving 20 frames at 24 fps and 21 at 25 fps. The Japanese translation guide specifies 500 ms. Missing frame rates default to 24 fps.

Keep two frames between consecutive cues or leave at least half a second. Automatic gap closing requires visible shot data. RS skips extensions that cross a cut, exceed the maximum duration or introduce another cut warning.

## Coverage

The [53 language guides](https://partnerhelp.netflixstudios.com/hc/en-us/sections/22463232153235-Timed-Text-Style-Guides) supply reading speeds, horizontal line limits and selected punctuation and dual-speaker checks. Japanese and Korean width estimates use half-character units. Thai tone marks and combining vowels are excluded. Review vertical Japanese, complex scripts, creative exceptions, speaker intent, sound cues, placement and translation quality manually. The report cannot certify delivery compliance.

## Compare timing suggestions

Right-click a Netflix result. When a local timing adjustment is possible, the menu offers up to four start/end pairs, ordered by total movement. Each changed time shows its offset in milliseconds. A plus sign means later and a minus sign means earlier. For example, if moving the start to a cut would leave too little reading time, the report can also suggest moving the end. The menu excludes changes that would reorder the master, even when reviewing only forced narratives.

Hover over a pair to preview its interval on the waveform. Click to commit one undoable change and rescan. Dismiss the menu to leave the cue untouched.

Suggestions check adjacent gaps, visible cuts, duration and CPS, moving each edge by at most one second. They cannot decide whether a voice continues across a cut. Listen before accepting. A text error or a very tight interval may have no timing solution.

## Other report suggestions

With Netflix timing off, right-click a Duration result to compare nearby changes based on the configured duration, gap and reading limits. A change can move either edge by up to one second.

For long plain text, right-click a Line, Too long line, Too many lines, Duration or Netflix result. **Word wrap** changes the line break. **1 → 2** creates two cues, retaining the actor and FN status. The arrow shows the words on either side of the proposed break. The second cue does not inherit a scene marker. Both changes support Undo and trigger a new check.

The suggestions use word boundaries and character limits. They skip marked-up text and dialogue lines starting with a dash. Splitting requires enough time and space in the master sequence. Check the phrasing, pixel width and speech alignment before delivery.

## Waveform magnets

For other presets, enable safety zones in **Preferences → WAV display**. In **Preferences → Subtitle**, edit **Shot change safety zone offsets** below **Minimum gap**. Click each unit to switch between milliseconds and frames. Choose **OK** to save or **Cancel** to discard changes. The first two values set the brown band before and after each cut. **Filter inside subtitle** sets the violet range on each side. Zero hides the violet band. For example, 83/0/501 ms draws brown from 83 ms before the cut to the cut itself and violet from 501 ms before to 501 ms after it. **Minimum gap** remains independent. Changing the violet range does not change snapping. The optional six-pixel magnet extends the reach. Hold Ctrl to bypass snapping.

For Netflix, brown marks the two frames before a cut. Pale violet marks the surrounding half-second review window. With Netflix timing enabled, starts snap to the cut and ends snap two frames before it. Both edges can also snap to the outer limits, rounded outward to whole frames. Hold Ctrl while dragging and releasing to bypass shot magnets. Frame alignment and overlap protection still apply. Other profiles retain their configured snap radius and safety zones.

## Preset editor

Open **Preferences → Preset** at the bottom left of any tab. Select one entry. Choosing another entry before confirming replaces the preview. **None** keeps the values you had when you opened the editor. It does not reset preferences.

- **Spirit**, **VSS 2** and **Enhanced** set the mouse wheel, shot visibility, speed check and reading speed target. They leave timing limits and the dictionary alone.
- **SW2**, **SW3** and **SW4** offer UK and US timing with English or French text. These profiles preserve the reading speed target. **ITASA IT** and **VSS2 EL** select RS 23. These 14 profiles set the dictionary, duration and CPS limits, gap, shot visibility, offsets and specified plugin settings. They leave the mouse alone.
- **Custom presets** store those timing values, the units for each offset, the dictionary, reading speed, shot visibility, mouse wheel, plugin selection and parameter overrides. Saving or replacing a custom preset captures the current Normal, Timing and Edit shortcuts, including cleared bindings. Loading it restores that snapshot without changing the named layouts in Hotkeys. Built-ins and older presets without a snapshot keep your current shortcuts. Netflix timing keeps its own rules. Turn it off to access subtitle and custom profiles.

The reading speed target guides scripts when extending subtitles. Choose Perfect (20), Good (26.95), A bit fast (30.95), Fast, acceptable (34.95) or RS 23. The rating scale stays the same.

Edit values and choose **Save as** to create a named copy. To include plugin changes, first apply a template with **OK**, adjust **JS plugins**, then reopen **Preset** and save. **Replace** updates a personal preset and **Delete** removes it after confirmation. Built-ins are read-only. Confirm the outer Preferences window to persist changes or cancel it to discard them. The button shows the last selected template. Reopening it does not reapply the template over your edits.

A plugin can intentionally use stricter or looser thresholds. For example, SW4 UK EN sets a common minimum duration of 1000 ms and a mandatory Duration check of 800 ms. The reading speed target guides extensions in scripts that use it. It does not redefine the rating scale.
