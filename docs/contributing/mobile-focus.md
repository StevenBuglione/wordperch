# Review mobile Focus

Open **Focus** in WordPerch Studio on iPhone (402 × 874), Android phone (360 × 800) or Phone landscape (874 × 402). Select **Long words and speed** or **Customize Focus** and press **Play**. You can also use the controls yourself. The iPhone also keeps its existing reading mode walkthrough. Use a sample book. Studio mounts the reader with disposable preferences. Resetting Studio creates a new sample session.

## Long words and speed

1. Open Studio’s **Long words and speed** walkthrough. The sample includes “extraordinary”, “Conversation”, “Responsibility” and “Unexpectedly,”. Each fits on one line at the default settings. The same letter position stays under the guide marks as the word changes.
2. Watch the highlighted letter. It sits 38% across the text area in portrait and 46% in landscape, and the guide lines mark the same place.
3. Pause and tap the speed next to the chapter title. Pick a grade, drag or tap its ruler, or use minus and plus to move by 10 words per minute. While the picker is open, switching back to a grade restores the last speed you tried in that grade. Dismiss it by tapping outside or swiping down. Your chosen speed persists in the existing device preference.
4. For a small change, slide vertically on the speed label. During playback, slide along the right edge instead. Moving up speeds up and moving down slows down. The next word uses the new interval without resetting the current word’s timer. Release to save. If the system cancels the gesture, the previous speed is restored.

| Grade | Ruler range in WPM | First selection |
| --- | ---: | ---: |
| Beginner | 150–300 | 250 |
| Intermediate | 300–600 | 350 |
| Expert | 600–1,200 | 750 |

Grades set the ruler range only. The default is still 350 WPM. The endpoints meet so a small adjustment can cross a boundary without skipping a speed. An explicit **Settings → Accessibility → Top speed** limit, set on a tablet or the web, shortens the ruler and removes unavailable grades. Read aloud retains its existing ceiling. At 1,200 WPM, a single ordinary word has a 50 ms interval. Existing options for punctuation pauses and multiword phrases still apply.

## Themes & Settings

One sheet serves Focus, Listen and Page. Open **More → Themes & Settings** in each.

1. Pause Focus on a word you know and open the sheet. The word moves up and stays in view. Try the two **A** buttons, the brightness slider and light, dark or match device. Choose each of the six themes: Perch, Mist, Parchment, Moss, Ink and Harbor.
2. Choose **Customize**. Try the font, bold and letter spacing. The Focus group has four rows: Letter color, Lines around the word, Read aloud and Pause at punctuation. **Reset theme** appears once something differs from the theme.
3. Close the sheet. Playback stays paused on the same word.
4. Open the sheet in Page. It adds the page turn, and Customize adds justified text and spacing for lines, words and margins. The page changes behind the sheet.
5. Open it in Listen. It shows only brightness, light or dark, and the themes, because nothing else changes there.
6. Check the largest text, high contrast, reduced motion, rotation and swipe dismissal.

Looks saved in the earlier Focus editor appear under the themes in Focus. New ones can't be made. Colors, guide lines and positions set in the earlier editor stay until a theme is chosen.

## Ownership and boundaries

- The mobile branch of [ReadingFrame](../../apps/flutter/lib/reader/reading_frame.dart) installs the rendering scope. [FocusFrame](../../apps/flutter/lib/reader/focus/frame.dart) owns transport. [FocusStage](../../apps/flutter/lib/reader/focus/stage.dart) retains the playback line and sentence boundaries. A visual adjustment never seeks, changes speed or starts the clock.
- [showThemes](../../apps/flutter/lib/reader/themes/sheet.dart) opens the sheet and [ThemeEditor](../../apps/flutter/lib/reader/themes/editor.dart) makes its changes. The themes and the mapping from earlier settings are in [page_theme.dart](../../apps/flutter/lib/domain/page_theme.dart). Punctuation is excluded from single-word recognition and composed letters stay intact.
- [FocusProfile](../../apps/flutter/lib/reader/focus/profile.dart) belongs to the signed-in library session. [FocusStore](../../apps/flutter/lib/data/focus_store.dart) uses the existing device preference bridge with a key scoped to the server and reader. Brightness, guide choices and saved looks are local. Closing the sheet, backgrounding the app and ending a dimming drag flush pending edits. If the store is unavailable, changes last until the app closes.
- Brightness shades the page inside the app from 100% down to 12%, in all three views. It leaves the phone's own brightness alone.
- This is the mobile Focus portion of [#114](https://github.com/StevenBuglione/wordperch/issues/114). Cross-device sync, other reading modes and other display families are separate work.

The Focus screen has no automated appearance, speed or alignment tests since the screen tests were removed on December 22, 2026. Look at it in a browser replay: run the Studio verification tool against a loopback build with `--devices phone small landscape --scenes focus --journeys 'Focus reading' --motion`. A simulated screen cannot establish panel brightness, real touch sensitivity, haptics or platform screen-reader behavior.
