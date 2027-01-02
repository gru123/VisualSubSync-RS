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

## Baguette profiles

In **Preferences → Subtitle**, turn off Netflix timing to show the Baguette menu. Choose SW2, SW3 or SW4 with UK or US timing and English or French text, ITASA IT, or VSS2 EL. Review the limits in **Error checking** and the individual checks in **JS plugins**. Click **OK** to save the resulting settings or **Cancel** to discard them. The menu applies a template once. You can edit the values afterwards.

Profiles set the spelling dictionary (French uses the bundled catalog’s French entry), minimum and maximum durations, CPS, minimum gap, shot visibility and offsets in milliseconds, and the specified plugin switches and parameters. Unspecified options keep their existing values. ITASA and VSS2 select RS 23. SW profiles preserve the current reading speed target. Keyboard shortcuts and mouse controls stay unchanged.

A plugin can intentionally use stricter or looser thresholds. For example, SW4 UK EN sets a common minimum duration of 1000 ms and a mandatory Duration check of 800 ms. The reading speed target guides extensions in scripts that use it. It does not redefine the rating scale.
