# Reader and UI behaviour

This is the behaviour reference for the Flutter reader in [apps/flutter](../../apps/flutter). One app serves the browser and PWA, Android, Android TV, iPhone and iPad. Start with the [code map](../contributing/README.md#find-the-code) and the [client checks](../contributing/flutter-client.md). [Reader behavior and motion](premium-reader.md) describes the interactions in detail, and [one player](player-consistency.md) covers what Page, Focus and Listen share.

Reader screens live in `apps/flutter/lib/reader`, shared widgets in `lib/kit.dart` and `lib/ui`, and the player in `lib/reader/focus`.

## Preview a change

The [Flutter Playground](../../apps/flutter/README.md) runs the shared components on synthetic books, with a scene picker for each device. Keep real covers, notes, reader sessions and recordings out of Git. For the server-backed reader, use the [sample library](../contributing/README.md#run-a-sample-library).

## Sheets

Reader panels open with `showPanel` in `lib/reader/components.dart`: a modal bottom sheet with a drag handle. Don't draw a sheet's own scrim, insets or Back handling.

- **Dismissal.** Back, Escape, a scrim tap and a downward swipe each close the sheet.
- **Drafts.** An editor with unsaved writing guards Back with a `PopScope` and asks before it discards anything (`lib/reader/annotation_editor.dart`). A save in progress is never cancelled by Back.
- **Safe area.** The sheet keeps its controls inside the safe area and clear of the home indicator and cutouts. The keyboard pushes the sheet up.
- **Width.** A sheet is at most 604 points wide, or 880 on TV.
- **Solid controls.** With solid controls on, the scrim is opaque.

## Going back

Back always takes one step. An open sheet, menu or panel closes first, then a step inside the screen, then the screen itself. The back button, Escape, a remote's Back and Android's system Back all use that order. `lib/reader/navigation.dart` waits for each step's `PopScope` to finish, for example while a checkpoint saves, before it takes another.

- **The reader.** One Back leaves the reader from any mode, back to the screen that opened it ([Leaving](player-consistency.md#leaving)).
- **The swipe on iPhone and iPad.** Every page opened over a tab goes back with a swipe from its first 20 points: a book, a series, an author, a list, Settings, and a chat or a book's notes inside their tabs. The page follows the finger over the one below it. Letting go after a third of the width, or with a flick of one width per second, goes back. Anything less returns. The numbers are in `lib/ui/swipe_rule.dart`, and `lib/reader/swiped_page.dart` holds the gesture for every page.
- **Android's predictive Back.** The same pages follow the system's gesture from either edge, and the system decides when it counts. Android 16 and later send the gesture to every app. On Android 14 and 15 an app has to ask for it in its manifest, and WordPerch doesn't: the same app runs on Android TV, where asking takes the remote's Back key away from the screens that listen for it. There Back takes the same step with the page's closing movement.
- **What a swipe never closes.** A page with unsaved work, a page under a sheet, menu, call or the lock, and a page that slides up to be finished or cancelled, such as writing a note, don't follow the finger. System Back still takes the step the order above gives.
- **The reader has no swipe back.** Sideways movement turns pages there and text selection starts anywhere, so the reader closes only with its button, a pull down or the system's Back, which plays no preview. Outside the reader, only the 20 points at the edge count: a shelf that starts inside them scrolls from anywhere else.
- **Web.** The browser keeps its own back and forward buttons and its history (#42). The reader writes each screen to the browser history. In a browser our own swipe is off, because the browser has one, and two would take two steps. When the browser says it has already shown its swipe, our page closes without playing the movement again.
- **Reduce Motion.** With animations turned off in the system, `motion()` in `lib/kit.dart` returns zero, so screens change without movement. The swipe still works: the page stays still under the finger and goes when the finger lifts.

## Focus on a phone

- **The next chapter.** When a chapter ends, its last word fades and the next chapter's title takes its place, without a card. The chapter line zooms out to the whole book and into the next chapter. Continue fills over 8 seconds, then the chapter starts.
- **Waiting.** A tap anywhere, Pause or leaving the app stops the fill and offers Look back and Done. Swiping up goes on. VoiceOver and TalkBack never go on by themselves. After three chapters without a touch, the next one waits.
- **The title.** A heading that repeats the title just shown isn't read again. It still counts as read.
- **The last chapter.** It ends on "The End", with Finish, Look back and Done.
- **Paused.** The lines around the word appear, within its paragraph. Starting again fades them, and the first words are slower before the chosen pace returns.

Tablets and TV keep the earlier card. The rules are in `lib/domain/focus_turn.dart`, `book_line.dart` and `focus_surroundings.dart`. To see every case, build `lib/focus_preview.dart` for the web.

## Review the flow

1. Start in the library. Select a cover and go back. Confirm that the shelf returns to its scroll position and that keyboard or remote focus returns to the selected book.
2. Open a book. The reader waits for the user to start timed reading or speech. Check Page, Focus and Listen, the saved position, seeking, pause, interruption and direct exit to the app.
3. On a phone, open Display and Contents, scroll to the end, change a setting and swipe the sheet down. Long-press a word, choose Translate and rotate both ways. Check that the sheet's buttons stay above the home indicator and inside the cutout margins. Test the keyboard, large type and reduced motion.
4. On a tablet and the web, resize with the book, navigation and notes open. Check Back, Escape, keyboard traversal and deep links. Verify the production Wasm build separately.
5. On TV, use the directional remote for pairing, book selection, playback, sheets and Back. Every action needs a visible focus target. Check that the active reader and private material stay separate across accounts.
6. Save a highlight, edit the note, leave and return to the source. Check study with sources only. Use synthetic material for [provider trials](../v2.0/intelligence/implementation.md).

## Verify and hand off

```sh
tools/dev/flutter-review check          # format, analyzer and Flutter tests
tools/dev/flutter-reader                # the production web reader
python3 tests/integration/flutter_home.py --screens <empty folder> --reader
```

`flutter_home.py` also takes `--library`, `--details`, `--search`, `--notebook` and `--focus`. Inspect the affected screens and transitions. Record the device, build, input, transport and any untested states in the handoff. Follow the [platform instructions](../contributing/README.md#choose-a-client) for device verification.
