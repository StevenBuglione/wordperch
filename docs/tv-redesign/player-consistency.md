# One player for Page, Focus and Listen

Status: adopted December 14, 2026 for [#73](https://github.com/StevenBuglione/wordperch/issues/73).

[Reader behavior and motion](premium-reader.md) describes each mode, and the [motion standard](motion-standard.md) sets how the reader comes and goes. This record covers what the three modes share: one bar, one way out, one remote. Progress covers only the current chapter (#181), and finishing a chapter asks before it records anything.

## The bar

Page, Focus and Listen draw the same bar with the same controls in the same places. On touch, Page uses `PageControls` (`lib/reader/page_controls.dart`) and Focus and Listen use `FocusFrame` (`lib/reader/focus/frame.dart`). On a TV every mode uses `RemotePlayer` (`lib/reader/focus/remote.dart`).

| Place | Touch (phone, tablet, web) | TV |
| --- | --- | --- |
| Top left | **Back** | Remote Back |
| Top centre | **Page · Focus · Listen** | The mode row under the timeline |
| Top right | **More** | **More** |
| Bottom | Chapter and book, then the chapter's progress line, with no figures beside it | The same |
| Bottom centre | Back a sentence · **Play/Pause** · Ahead a sentence (Focus and Listen) | The same |
| Bottom right | Pace (Focus and Listen), then **Display** | Pace, More, then **Display** |

Display holds how the text looks, and More holds how the mode reads. Each mode fills them as follows.

| Mode | Display | More |
| --- | --- | --- |
| Page | The Display sheet: theme, size, typeface, layout | Search, bookmark, X-Ray, Notebook, About the book, notes to reattach |
| Focus | Typeface, words at once, theme | Speed, read aloud, pause at punctuation |
| Listen | Theme | Voice, speed, sleep timer |

The player has no separate Settings menu.

On a phone, Page's bottom bar has three controls with words, **Page**, **Contents** and **Ask**, above the progress. More starts with Talk, X-Ray and Display, then Find, bookmark, Music, Notebook and About. Focus's More also holds Display, Talk, X-Ray and Music, and Listen's holds Talk. At very large text the three controls drop their icons and keep their words.

After a selection, every action in the bar has a word, and the browser's bar has a named close button. Sheets in the reader close on the right, and a chosen row has its tick at the end.

## Progress

On phones, Focus shows the percentage and estimated time left just above the progress line. It stays visible during playback and follows the preview while scrubbing. The estimate uses the active RSVP speed, group size and punctuation delays. In Page mode the line is the top row of the glass dock, with the chapter's percentage beside it. Page and Focus take the percentage from `lib/domain/read_share.dart`, so they always agree. The line hides with the controls. **Settings → Reading** has independent switches for Page (off by default) and Focus (on by default). Other displays keep their previous settings.

- **A tap on the line**, or Down to it with a remote, shows a small popover for 3 seconds (`ProgressPopover` in `lib/reader/focus/progress.dart`): "Chapter 42%" over "6 min left", and "Book 31%" over "4 h 10 m left". A tap closes it sooner. A drag along the line seeks.
- **Contents** opens with the same two lines, "Chapter 42% · 6 min left" and "Book 31% · 4 h 10 m", on touch and TV.
- On larger displays, **Settings → Reading → Show progress in the player** adds a short chapter label to the line and the Page footer. It defaults to off.
- **Listen's sleep timer** keeps its label at the line's end while it runs, as a state rather than progress.
- **Large text:** where the title would break or be cut beside the bar's tools, the tools take the row below it. On a phone on its side, the popover sets the chapter and the book side by side.

Times follow the reader's own words a minute (#181).

## Leaving

One step leaves the reader from any mode, back to the book page or shelf it was opened from:

- the leading **Back**;
- **Escape**;
- **Back** on a remote, or Android's system Back.

The bar is not a menu, so it doesn't take a Back first. An open Display or More menu, sheet or panel does, and the next Back leaves.

What opens inside the page counts too: the choice of Page, Focus and Listen, and selected words with their tools. The last one opened closes first. Each registers with `lib/reader/open_over.dart` while it shows, and `back()` in `lib/reader/reading_page.dart` is the one rule that Back, Escape and the browser's Back all run. An open book turns off the iPhone's edge swipe, so a swipe can't skip a step. `test/back_over_a_book_test.dart` checks each of these upright and on its side.

### Phone gestures and the mini-player

On a phone in either orientation, pull down through the middle of Focus or from the top of a Page to return to the screen you opened it from. In continuous reading, scroll back to the start before pulling on the text, or pull from the header without scrolling back. Horizontal page turns, active selections, zoomed pages and the Focus brightness and speed edges keep their own gestures. Finish the open Ask panel before pulling the reader down. Keep the gesture wrapper mounted across phone and tablet sizes so rotating or resizing preserves the same page underneath Ask.

A short pull springs back. A committed pull follows the same pause and save path as Back. Reduce Motion keeps the gesture without moving the page under your finger. Listen can keep playing in the mini-player. Page and Focus leave a Now Reading shortcut when enabled.

Browsing a collection, author, series or book keeps the phone tabs and current book together. A listening session takes precedence over Now Reading. Full-screen readers and editors, sheets and the onscreen keyboard can temporarily cover the bar. Each book shelf remembers its horizontal position independently of the page's vertical scroll.

### Scrolling with a player on the phone

Swipe up on the page by 48 logical pixels to bring the player between Navigation and Search. Swipe down to restore the tabs, or tap Navigation. A reversal of 16 points during the same drag restores the tabs. These distances apply on every phone page that shows the player, including two-book series and authors whose books already fit. The phone in landscape brings its side-by-side player to the centre on the same gesture.

The page observes the finger independently of scroll position. Layout changes, jumps to a saved position and elastic rebound do not count as input. A horizontal shelf swipe, a second touch or gestures on the player itself do not fold the bar. Reduce Motion changes layout immediately. With accessible navigation enabled the tabs stay expanded.

Now Reading always shows an upward chevron. Tap anywhere on the book or swipe up to reopen the reader at the saved position. The mode label fades as the player narrows. The accessible label still includes the mode and position at larger text sizes. The listening player keeps Play or Pause visible and retracts Next sentence as space runs out. During the next-chapter countdown the same Pause symbol cancels the countdown in both the player and the guide.

### Reopening Page or Focus

The glass panel follows an upward drag using the same geometry as Listen. The opening animation starts at the panel's last position, including when the mini-player is folded between the tabs. The panel stays in place for the first frame while Flutter lays out the new route offstage. A cancelled drag settles back without opening the book. A downward swipe dismisses the shortcut.

The cover stays in the collapsed bar. Page and Focus lift the reading surface directly, with no cover screen, minimum wait or second fade. Reduce Motion skips the lift. The phone can show the last page or paused word during the gesture from the current session or an existing verified local chapter. The preview does not run the reading clock or report progress. Close remains available while the reader checks the current edition and position. Without a local chapter the reader uses the opening surface until the content arrives.

Only the current book has a warm chapter. A fresh checkpoint selects the position, including changes from another device. The reader reuses text only when the book, edition, source, text version, chapter and all block descriptors still match. Otherwise it loads the requested chapter normally. Borrowed books skip the shortcut. See `phone_reading_lift_test.dart` and `saved_books_test.dart` for gesture, latency and chapter validation checks.

## The remote

| Key | Page | Focus | Listen |
| --- | --- | --- | --- |
| Back | Leave | Leave | Leave |
| Down | Show the bar | Pause, which shows the bar | Show the bar |
| Select | Show the bar | Play or pause | Play or pause |
| Left, Right | Previous or next page | A sentence back or ahead | A sentence back or ahead |
| Play/Pause | — | Play or pause | Play or pause |

Left and Right step through the text only while the bar is hidden. With the bar showing, they move between its controls. Page also turns with Page Up and Page Down, and with fast-forward and rewind (`lib/reader/tv_page.dart`). Listen skips a sentence with the track keys (`lib/reader/focus/listen_transport.dart`). Focus's pace is on the bar.

## Playback and place

- **Playback.** Entering Focus or Listen never starts playback, and neither does opening the book, resuming it, returning from setup or closing a sheet. One Play does.
- **Place.** Switching mode keeps the exact word, and switching back to Page returns to the same page.

## Interaction count

These are the action counts the player keeps:

| Task | Actions |
| --- | --- |
| Open a book in its chosen mode | 1 |
| Change mode | 1 or 2 |
| Play, and pause | 1 each |
| Leave from any mode, with or without the bar | 1 |
| Open and close Display over a paused player | 1 each |
| Bring the bar on the TV in Page or Focus | 1 (Select or Down) |
| Step a sentence in the TV's Listen with the bar hidden | 1 (Left or Right) |
| Reach a playback option, such as Focus's speed, on a TV | More, then the row |

## Checks

- **Flutter tests** (`tools/dev/flutter-review check`): `listen_test.dart` checks that Listen stays paused until Play on each display. `focus_remote_test.dart` covers the TV Focus remote, and `reader_controls_test.dart` the bar's controls. `reader_test.dart` checks that remote keys and returning to the foreground keep playback paused.
- **The production web reader:** `tests/integration/flutter_home.py --reader` and `--focus` check the revealed controls, Focus playback and rotation. `tests/integration/flutter_focus.py` checks the chapter boundary against a real disposable server, and `tests/integration/flutter_listen.py` the speech checkpoints.
- **`tests/integration/study_home.py`** keeps the study shortcuts and the reading position they return to working.

Hands-on checks under #4, #5 and #6 need the owner's devices.
