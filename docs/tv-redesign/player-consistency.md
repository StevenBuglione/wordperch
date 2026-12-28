# One player for Page, Focus and Listen

Status: adopted December 14, 2026 for [#73](https://github.com/StevenBuglione/wordperch/issues/73), rewritten December 27, 2026 for the four corner buttons of [#368](https://github.com/StevenBuglione/wordperch/issues/368).

[Reader behavior and motion](premium-reader.md) describes each mode, and the [motion standard](motion-standard.md) sets how the reader comes and goes. This record covers what the three modes share: the same buttons in the same places, one way out, and sound only after Play.

## The four corners

On a phone, a tablet and the web, Page, Focus and Listen have the same four round glass buttons in the same corners (`lib/reader/corners`).

| Place | Page | Focus | Listen |
| --- | --- | --- | --- |
| Top left | **Close book** | The same | The same |
| Top centre | Title, chapter and what is left of it | The same | The same |
| Top right | **Bookmark** | The same | The same |
| Bottom left | **Reading mode** | The same | The same |
| Bottom centre | The page number | The pace | The playback speed |
| Bottom right | **More** | The same | The same |

**More** has the same rows in the same order in every mode: Ask, Talk and X-Ray at the top, then Contents, Find in book, Themes & Settings, Notebook and Music. Listen adds its own rows, such as the voice and the sleep timer, after Themes & Settings. A row that can't be used isn't shown.

- **Page** puts the buttons away while you read. A tap brings them back. With a screen reader on, they stay.
- **Focus** has no transport buttons. A tap anywhere on the word starts and pauses it. The buttons are hidden while it runs.
- **Listen** has Play, Pause and the skip buttons on the page.

The buttons and Play are at least 44 points wide and high, and nothing overlaps, in 13 window sizes at four text sizes (`test/player_same_test.dart`). The windows include a phone on its side, split view and a desktop.

## Progress

The pill at the top names the book, the chapter and what is left of the chapter. A tap opens it: the share of the book you have read, the time left in the chapter and the book, and the way to Contents. Times follow the reader's own words a minute (#181).

## Leaving

One step leaves the reader from any mode, back to the page or shelf it was opened from:

- **Close book**;
- **Escape**;
- **Back** on a remote, in the browser or in Android.

What is open inside the book closes first: a sheet, the More menu, the choice of mode, selected words with their tools. The last one opened goes first. Each registers with `lib/reader/open_over.dart` while it shows, and `back()` in `lib/reader/reading_page.dart` is the one rule that Back, Escape and the browser's Back all run. An open book turns off the iPhone's edge swipe, so a swipe can't skip a step. `test/back_over_a_book_test.dart` checks each of these upright and on its side. A book that can't be opened is also left in one step.

### Phone gestures and the mini-player

On a phone in either orientation, pull down through the middle of Focus or from the top of a Page to return to the screen you opened it from. In continuous reading, scroll back to the start before pulling on the text, or pull from the header without scrolling back. Horizontal page turns, active selections, zoomed pages and the Focus brightness and speed edges keep their own gestures. Keep the gesture wrapper mounted across phone and tablet sizes so rotating or resizing preserves the same page underneath Ask.

A short pull springs back. A committed pull follows the same pause and save path as Back. Reduce Motion keeps the gesture without moving the page under your finger. Listen can keep playing in the mini-player. Page and Focus leave a Now Reading shortcut when enabled.

Browsing a collection, author, series or book keeps the phone tabs and current book together. A listening session takes precedence over Now Reading. Full-screen readers and editors, sheets and the onscreen keyboard can temporarily cover the bar. Each book shelf remembers its horizontal position independently of the page's vertical scroll.

### Scrolling with a player on the phone

Swipe up on the page by 48 logical pixels to bring the player between Navigation and Search. Swipe down to restore the tabs, or tap Navigation. A reversal of 16 points during the same drag restores the tabs. These distances apply on every phone page that shows the player, including two-book series and authors whose books already fit. The phone in landscape brings its side-by-side player to the centre on the same gesture.

The page observes the finger independently of scroll position. Layout changes, jumps to a saved position and elastic rebound do not count as input. A horizontal shelf swipe, a second touch or gestures on the player itself do not fold the bar. Reduce Motion changes layout immediately. With accessible navigation enabled the tabs stay expanded.

Tap the bar or pull it up to reopen the reader at the saved position. The listening player keeps Play or Pause visible and gives up its skip button as space runs out.

### Pulling the player up from the bar

The card follows the finger from the bar to the full player. The bar's title and second line are the player's own, so no word changes on the way. The card pushes the tabs down and off the screen ahead of its lower edge, and its light is there in the first frame. If you let go early, the card and the tabs settle back and the book stays closed. `test/bar_rise_test.dart` checks a recording, a book and a film.

Page and Focus lift the reading surface directly, with no cover screen, minimum wait or second fade. The phone can show the last page or paused word during the gesture, from the current session or a verified local chapter. That preview doesn't run the reading clock or report progress. Reduce Motion skips the lift.

Only the current book has a warm chapter. A fresh checkpoint selects the position, including changes from another device. The reader reuses text only when the book, edition, source, text version, chapter and all block descriptors still match. Otherwise it loads the requested chapter normally. Borrowed books skip the shortcut.

## Keyboard

| Key | Page | Focus and Listen |
| --- | --- | --- |
| Space | Next page, or with Shift the previous one | Play or pause |
| Left, Right | Previous or next page | A sentence back or ahead |
| Page Up, Page Down | Previous or next page | — |
| Escape | Close what is open, then leave | The same |

In a scrolling page the arrows and Space scroll. With a corner button in use, Space presses it, and the arrows and Escape do what the table says. While a menu, the mode choice or the pill is open, the keys belong to it. Closing a sheet with Escape gives the focus back to the button that opened it.

## TV

A TV has one row of buttons instead of four corners, because a remote moves in steps.

| Key | Page | Focus and Listen |
| --- | --- | --- |
| Select | Show the row | Play or pause. Held, it changes between Focus and Listen |
| Menu | Show the row | The same |
| Down | Show the row | While Focus runs, a slower pace. While Listen speaks, show the row. After a pause, into the extras under the sentence |
| Up | — | While Focus runs, a faster pace. While Listen speaks, show the row. After a pause, back up |
| Left, Right | Previous or next page | A sentence back or ahead |
| Rewind, Fast forward | Previous or next page | A sentence back or ahead |
| Play/Pause | Read aloud from here in Listen | Play or pause |
| Up or Menu, with the row showing | Hide the row | The same |
| Back | Hide the row, then leave | See below |

With the row showing, Left and Right move along it.

- **Back after a pause.** Focus and Listen show extras beside a paused sentence for eight seconds. Back puts those away first, then leaves. After stepping to another sentence, the first Back returns to your place.
- **Back from a panel.** On Page, closing a panel returns to the button that opened it. In Focus and Listen it returns to the paused sentence instead, so one Select reads on.
- **Listen on Home or on a book's page is itself a Play.** It starts reading aloud. On every other device Listen opens paused.
- **A card in Continue Reading on the TV goes on the way the book was last read on it.** An audiobook plays at once, a book last listened to is read aloud at once, and any other book opens silently in Focus or Page. The Play key on Home and the card at the place you stopped do the same.
- **A book the TV hasn't opened before** goes on the way its last finished chapter was read on another device. Without one, it opens in the mode the reader chose for all books, or silently in Focus.
- **A card in Read next follows the book just finished.** The next book is read aloud at once only if the finished one was listened to. An audiobook always plays.
- **Text size.** The TV draws on a fixed canvas and enlarges its words by the system's text size. `test/television_text_test.dart` checks that, and `test/couch_whole_words_test.dart` that no word is cut at 1.3 times.

## Playback and place

- **Playback.** Opening a book, resuming it, changing mode, closing a sheet, returning to the app and returning from a chat never start sound. One Play does. The TV's Listen button above is a Play, and so is its card for an audiobook or a book last listened to. So are **Listen** and **Resume** with a play triangle on an audiobook and a chapter chosen on its page. Everything else that opens an audiobook or a film opens it paused at its place: the bar's title, a card in a chat, a link, a kept book without the server and a book sent to the TV to be read. If the connection drops before Play, repairing it stays silent too.
- **An audiobook started over an open book** gets its own page there, on every device, and the book under it falls silent. Back returns to that book, paused at its place.
- **Whatever plays has its controls on screen.** When an open book comes back to the front, an audiobook or film started over it pauses silently at its place and stays under Continue Reading or Continue Watching on Home, while the book's own music plays on. `test/back_at_book_test.dart` checks all three.
- **Read on your TV.** The TV carries on aloud only when the book was playing on the phone at that moment, and otherwise it opens the book paused at its place, with Play in focus when its way is Listen.
- **Continue Watching.** A tap on a film there means "go on watching" and plays it.
- **The next chapter.** After you have started a book, Focus and Listen go on into the next chapter as described under [Focus on a phone](ux-lockdown-handoff.md#focus-on-a-phone). With a screen reader on, Focus waits there on every device until someone chooses. A browser doesn't say whether a screen reader runs, so there it waits once the page's accessibility tree has been turned on. `turnWaits` decides this for the phone, the web and the TV. `test/chapter_turn_test.dart` checks it, and `flutter_focus.py` in Chromium and WebKit.
- **Place.** Changing mode keeps the exact word, and going back to Page returns to the same page. Closing a sheet, a note or an answer returns to the same place. Words that were picked stay picked behind Look up, and on a tablet behind a note, Ask and Explain too, even where the panel beside the page lays it out again. On a phone, Highlight, a note, Ask and Explain end the selection, so that one Back leaves the book.

## Interaction count

`test/player_same_test.dart` counts all but the first on every run:

| Task | Steps |
| --- | --- |
| Open a book in its chosen mode | 1 |
| Change mode | 2: Reading mode, then the mode |
| Play, and pause | 1 each |
| Open a sheet from More | 2: More, then its row |
| Close a sheet | 1 |
| Leave from any mode | 1 |
| Leave on a TV with the row showing | 2 |

## Checks

- **The three modes:** `player_same_test.dart` (places, sizes, counts, silence, less motion), `stays_paused_test.dart` (chats and calls), `tv_listen_start_test.dart` and `wide_keys_test.dart`.
- **Ways out:** `back_over_a_book_test.dart`, `reader_sheets_test.dart` and `picked_words_kept_test.dart`.
- **The production web reader:** `tests/integration/flutter_tablet.py` for the controls and turning the device, `flutter_focus.py` for the chapter boundary and `flutter_listen.py` for speech checkpoints. `study_home.py` keeps the study shortcuts and the position they return to.

Hands-on checks under #4, #5 and #6 need the owner's devices.
