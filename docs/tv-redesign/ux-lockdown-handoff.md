# Reader and UI behaviour

This is the behaviour reference for the Flutter reader in [apps/flutter](../../apps/flutter). One app serves the browser and PWA, Android, Android TV, iPhone and iPad. Start with the [code map](../contributing/README.md#find-the-code) and the [client checks](../contributing/flutter-client.md). [Reader behavior and motion](premium-reader.md) describes the interactions in detail, and [one player](player-consistency.md) covers what Page, Focus and Listen share.

Reader screens live in `apps/flutter/lib/reader`, shared widgets in `lib/kit.dart` and `lib/ui`, and the player in `lib/reader/focus`.

## Preview a change

The [Flutter Playground](../../apps/flutter/README.md) runs the shared components on synthetic books, with a scene picker for each device. Keep real covers, notes, reader sessions and recordings out of Git. For the server-backed reader, use the [sample library](../contributing/README.md#run-a-sample-library).

## Sheets

Every sheet opens through `showReaderSheet` in `lib/ui/reader_sheet.dart`, most of them by way of a helper from the table. Don't draw a sheet's own scrim, pull, insets or Back handling.

| Sheet | Opened with | Notes |
| --- | --- | --- |
| Contents, Find in book, X-Ray, Themes & Settings | their own files in `lib/reader` | Float in one glass (`ReadingPanel`, or the same surface). At most 540 points wide |
| A question, a list of choices, print options | `showPanel` in `lib/reader/components.dart` | At most 604 points wide, or 880 on TV |
| A decision that must be read, such as a removal | `showFixedSheet` in `lib/reader/admin/fixed_sheet.dart` | |
| A chat about a book, a passage's answer | `lib/reader/chat/phone_sheet.dart`, `phone_passage.dart` | Can be pulled taller |
| A footnote, a word | `sheet` in `lib/ui/actions.dart`, `lib/reader/word_sheet.dart` | |
| A book's notes, X-Ray and study from its own page | `showBookPanel` in `lib/reader/phone_book_panel.dart` | |
| A form in a wide window | `showFormCard` in `lib/ui/form_card.dart` | A card in the middle instead of a sheet. It isn't pulled |
| Any of these on a TV | `lib/reader/tv/panel.dart`, `lib/ui/couch/panel.dart` | At the side, and closed with Back |

- **Closing.** Back, Escape, Close, a tap beside the sheet and a pull down each close it. A pull works anywhere on the sheet once its list is at the top (`lib/ui/sheet_pull.dart`). Scrolling, selecting text and a pull that is let go early leave it open.
- **A second level.** Customize in Themes, a person in X-Ray and a detail in a chat are steps inside their sheet. Back leaves one level. A pull and Close leave the whole sheet.
- **Drafts.** Wrap what is typed in `KeepsDraft` (`lib/reader/keeps_draft.dart`). Leaving asks first, in every way of closing. The words stay when the device is turned. A save in progress is never cancelled by Back. A note on the TV says on the screen that Back closes it without saving.
- **Safe area.** A sheet reaches the bottom of the screen, so nothing of the page shows below it, and keeps its last line above the home indicator. The keyboard pushes it up or shortens it.
- **Coming back.** Closing returns to the same place in the book with nothing playing, and a keyboard or remote is back on the button it used.
- **Solid controls.** With solid controls on, the scrim is opaque.

`test/reader_sheets_test.dart` checks the reading sheets over all three modes in six windows, `sheet_pull_test.dart` the pull itself, `sheet_drafts_test.dart` the drafts and `plain_sheet_test.dart` long footnotes. A new sheet with its own list or its own Back belongs in one of them.

## Going back

Back always takes one step. An open sheet, menu or panel closes first, then a step inside the screen, then the screen itself. The back button, Escape, a remote's Back and Android's system Back all use that order. `lib/reader/navigation.dart` waits for each step's `PopScope` to finish, for example while a checkpoint saves, before it takes another.

- **The reader.** One Back leaves the reader from any mode, back to the screen that opened it ([Leaving](player-consistency.md#leaving)).
- **The swipe on iPhone and iPad.** Every page opened over a tab goes back with a swipe from its first 20 points: a book, a series, an author, a list, Settings, and a chat or a book's notes inside their tabs. The page follows the finger over the one below it. Letting go after a third of the width, or with a flick of one width per second, goes back. Anything less returns. The numbers are in `lib/ui/swipe_rule.dart`, and `lib/reader/swiped_page.dart` holds the gesture for every page.
- **Android's predictive Back.** The same pages follow the system's gesture from either edge, and the system decides when it counts. With gesture navigation Android owns both edges, so our own strip steps aside there (`SwipeRule.systemHasEdges`). With three buttons it works as on an iPhone. Android 16 and later send the gesture to every app. On Android 14 and 15 an app has to ask for it in its manifest, and WordPerch doesn't: the same app runs on Android TV, where asking takes the remote's Back key away from the screens that listen for it. There Back takes the same step with the page's closing movement.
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

Tablets and wide windows turn the chapter the same way. A TV shows a page of its own for it (`lib/reader/tv/turn.dart`), also in Listen and Page. The rules are in `lib/domain/focus_turn.dart`, `book_line.dart` and `focus_surroundings.dart`. To see every case, build `lib/focus_preview.dart` for the web.

## Review the flow

1. Start in the library. Select a cover and go back. Confirm that the shelf returns to its scroll position and that keyboard or remote focus returns to the selected book.
2. Open a book. The reader waits for the user to start timed reading or speech. Check Page, Focus and Listen, the saved position, seeking, pause, interruption and direct exit to the app.
3. On a phone, open Themes & Settings and Contents, scroll to the end, change a setting and pull the sheet down. Hold a word, choose Look up and rotate both ways. Check that the sheet's buttons stay above the home indicator and inside the cutout margins. Test the keyboard, large type and reduced motion.
4. On a tablet and the web, resize with the book, navigation and notes open. Check Back, Escape, keyboard traversal and deep links. Verify the production Wasm build separately.
5. On TV, use the directional remote for pairing, book selection, playback, sheets and Back. Every action needs a visible focus target. Check that the active reader and private material stay separate across accounts.
6. Save a highlight, edit the note, leave and return to the source. Check study with sources only. Use synthetic material for [provider trials](../v2.0/intelligence/implementation.md).

## Verify and hand off

```sh
tools/dev/flutter-review check          # format, analyzer and Flutter tests
tools/dev/flutter-reader                # the production web reader
tools/dev/test-files run --pages          # the pages in Chromium and WebKit, phone and wide
```

`tools/dev/test-files run --daily` runs the longer list. Inspect the affected screens and transitions. Record the device, build, input, transport and any untested states in the handoff. Follow the [platform instructions](../contributing/README.md#choose-a-client) for device verification.
