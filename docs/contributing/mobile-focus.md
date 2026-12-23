# Review mobile Focus

Open **Focus** in WordPerch Studio on iPhone (402 × 874), Android phone (360 × 800) or Phone landscape (874 × 402). Select **Long words and speed** or **Customize Focus** and press **Play**. You can also use the controls yourself. The iPhone also keeps its existing reading mode walkthrough. Use a sample book. Studio mounts the reader with disposable preferences. Resetting Studio creates a new sample session.

## Long words and speed

1. Open Studio’s **Long words and speed** walkthrough. The sample includes “extraordinary”, “Conversation”, “Responsibility” and “Unexpectedly,”. Each fits on one line at the default settings. The same letter position stays under the guide marks as the word changes.
2. In **Aa → Customize**, choose **Guided**. Use **Horizontal position** to move the recognition letter and both guide marks together. The starting point is 38% across the text area in portrait and 46% in landscape. Each theme stores the two positions separately. Turn off **Keep letter in place** to center whole words instead.
3. Pause and tap the speed next to the chapter title. Pick a grade, drag or tap its ruler, or use minus and plus to move by 10 words per minute. While the picker is open, switching back to a grade restores the last speed you tried in that grade. Dismiss it by tapping outside or swiping down. Your chosen speed persists in the existing device preference.
4. For a small change, slide vertically on the speed label. During playback, slide along the right edge instead. Moving up speeds up and moving down slows down. The next word uses the new interval without resetting the current word’s timer. Release to save. If the system cancels the gesture, the previous speed is restored.

| Grade | Ruler range in WPM | First selection |
| --- | ---: | ---: |
| Beginner | 150–300 | 250 |
| Intermediate | 300–600 | 350 |
| Expert | 600–1,200 | 750 |

Grades set the ruler range only. The default is still 350 WPM. The endpoints meet so a small adjustment can cross a boundary without skipping a speed. An explicit **Settings → Accessibility → Top speed** limit, set on a tablet or the web, shortens the ruler and removes unavailable grades. Read aloud retains its existing ceiling. At 1,200 WPM, a single ordinary word has a 50 ms interval. Existing options for punctuation pauses and multiword phrases still apply.

## Themes and guides

1. Pause on a recognizable word and tap **Aa**. Switch between Pure, Night, Graphite, Paper, Sepia and Midnight. The preview uses the current passage. Try the size buttons and the moon, slider and sun. The sun restores 100% in the reader.
2. Choose **Customize**, or the sliders in the landscape header. Minimal uses plain text. Pivot highlights a recognition letter. Guided adds two lines. Turn either line off independently. Test a different typeface, size, weight, spacing and vertical position. Adjust the line length, thickness, opacity and gap.
3. Under Colors try an accent and a progress color. Choose **Match theme** to remove the override. A custom color with inadequate contrast is adjusted for rendering. Brightness is a separate final adjustment, so very low values will intentionally reduce contrast.
4. Use **Save a Copy** to keep a named variation. Further edits apply to the selected theme. Reset restores the preset values and keeps the name. Delete is available only for named copies. It returns to the underlying preset.
5. Close the sheet. Confirm that playback stays paused on the same word. Tap to play. Slide up or down near the left edge for brightness or the right edge for speed. Swipe horizontally for a sentence. Pause, choose two or three words at once and resume. Pairs remain centered. Triples can highlight and anchor the middle word. Read aloud continues to use one word.
6. Open **Settings → Theme & text → Focus theme** outside the book. It uses the same controls with a sample passage. Check large type, high contrast, reduced motion, rotation and swipe dismissal. Check that the Page theme and Listen controls remain unchanged.

## Ownership and boundaries

- The mobile branch of [ReadingFrame](../../apps/flutter/lib/reader/reading_frame.dart) installs the rendering scope. [FocusFrame](../../apps/flutter/lib/reader/focus/frame.dart) owns transport. [FocusStage](../../apps/flutter/lib/reader/focus/stage.dart) retains the playback line and sentence boundaries. A visual adjustment never seeks, changes speed or starts the clock.
- [FocusAppearance](../../apps/flutter/lib/reader/focus/appearance.dart) and the active reader use the same word renderer. The editor scales a sample down when needed to keep it visible. Punctuation is excluded from single-word recognition and composed letters stay intact.
- [FocusProfile](../../apps/flutter/lib/reader/focus/profile.dart) belongs to the signed-in library session. [FocusStore](../../apps/flutter/lib/data/focus_store.dart) uses the existing device preference bridge with a key scoped to the server and reader. Appearance, copies and brightness are local. Closing the editor, backgrounding the app and ending a dimming drag flush pending edits. If the store is unavailable, the sheet reports that changes are temporary.
- Extra dimming shades the reading surface from 100% down to 12%. It leaves system brightness alone and keeps the controls legible. Pure uses the book's colors only while paused. The other presets keep their selected background.
- This is the mobile Focus portion of [#114](https://github.com/StevenBuglione/wordperch/issues/114). Cross-device sync, other reading modes and other display families are separate work.

Run the [appearance tests](../../apps/flutter/test/mobile_focus_test.dart) and [speed and alignment tests](../../apps/flutter/test/mobile_pace_test.dart) with the Flutter checks. For a browser replay, run the Studio verification tool against a loopback build with `--devices phone small landscape --scenes focus --journeys 'Focus reading' --motion`. A simulated screen cannot establish panel brightness, real touch sensitivity, haptics or platform screen-reader behavior.
