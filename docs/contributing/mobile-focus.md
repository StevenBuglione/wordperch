# Review mobile Focus

Open **Focus** in WordPerch Studio on iPhone (402 × 874), Android phone (360 × 800) or Phone landscape (874 × 402). Select **Customize Focus** and press **Play** for a walkthrough, or use the controls yourself. The iPhone also keeps its existing reading mode walkthrough. Use a sample book. Studio mounts the reader with disposable preferences. Resetting Studio creates a new sample session.

## Try it

1. Pause on a recognizable word and tap **Aa**. Switch between Pure, Night, Graphite, Paper, Sepia and Midnight. The preview uses the current passage. Try the size buttons and the moon, slider and sun. The sun restores 100% in the reader.
2. Choose **Customize**, or the sliders in the landscape header. Minimal centers a plain word. Pivot holds a recognition letter at the center. Guided adds two lines. Turn either line off independently. Test a different typeface, size, weight, spacing and vertical position. Adjust the line length, thickness, opacity and gap.
3. Under Colors try an accent and a progress color. Choose **Match theme** to remove the override. A custom color with inadequate contrast is adjusted for rendering. Brightness is a separate final adjustment, so very low values will intentionally reduce contrast.
4. Use **Save a Copy** to keep a named variation. Further edits apply to the selected theme. Reset restores the preset values and keeps the name. Delete is available only for named copies. It returns to the underlying preset.
5. Close the sheet. Confirm that playback stays paused on the same word. Tap to play. Slide up or down near the left edge for brightness or the right edge for speed. Swipe horizontally for a sentence. Pause, choose two or three words at once and resume. Pairs remain centered. Triples can highlight and anchor the middle word. Read aloud continues to use one word.
6. Open **Settings → Reading → Focus Appearance** outside the book. It uses the same controls with a sample passage. Check large type, high contrast, reduced motion, rotation and swipe dismissal. Check that the Page theme and Listen controls remain unchanged.

## Ownership and boundaries

- The mobile branch of [ReadingFrame](../../apps/flutter/lib/reader/reading_frame.dart) installs the rendering scope. [FocusFrame](../../apps/flutter/lib/reader/focus/frame.dart) owns transport. [FocusStage](../../apps/flutter/lib/reader/focus/stage.dart) retains the playback line and sentence boundaries. A visual adjustment never seeks, changes speed or starts the clock.
- [FocusAppearance](../../apps/flutter/lib/reader/focus/appearance.dart) and the active reader use the same word renderer. The editor scales a sample down when needed to keep it visible. Punctuation is excluded from single-word recognition and composed letters stay intact.
- [FocusProfile](../../apps/flutter/lib/reader/focus/profile.dart) belongs to the signed-in library session. [FocusStore](../../apps/flutter/lib/data/focus_store.dart) uses the existing device preference bridge with a key scoped to the server and reader. Appearance, copies and brightness are local. Closing the editor, backgrounding the app and ending a dimming drag flush pending edits. If the store is unavailable, the sheet reports that changes are temporary.
- Extra dimming shades the reading surface from 100% down to 12%. It leaves system brightness alone and keeps the controls legible. Pure uses the book's colors only while paused. The other presets keep their selected background.
- This is the mobile Focus portion of [#114](https://github.com/StevenBuglione/wordperch/issues/114). Cross-device sync, other reading modes and other display families are separate work.

Run the [mobile Focus tests](../../apps/flutter/test/mobile_focus_test.dart) with the Flutter checks. For a browser replay, run the Studio verification tool against a loopback build with `--devices phone small landscape --scenes focus --journeys 'Focus reading' --motion`. A simulated screen cannot establish panel brightness, real touch sensitivity or platform screen-reader behavior.
