# The card renderer: result of the trial

This is the written result for [#312](https://github.com/StevenBuglione/wordperch/issues/312), measured on December 26, 2026, on the code that became builds 285 and 286. It is a recommendation. The owner decides. Until then both packages and the card prototype in Studio stay as they are.

## Question

The server sends cards as [A2UI](https://a2ui.org) 1.0 messages. `a2ui_flutter` 0.8.0 and `a2ui_core` 0.12.0 read those messages in the app, and WordPerch's own widgets draw the cards. Should the packages stay, or should a small drawing surface of our own replace them?

## Recommendation

**Keep both packages for now.** From the release with films on, they cost less than 2% of the app. The prototype in Studio is built on them and isn't finished. Leaving later stays cheap, because the messages and the server would not change.

Look at it again when either of these happens:

- An update of the packages breaks the cards and takes more work than a surface of our own.
- The prototype is finished and still needs only one component per card.

## What was compared

"Without" is a trial copy in which our own surface (439 lines, against 478 with the packages) draws the same five pictures. It passes the 15 card tests that existed when it was made. The later tests for the keyboard and the reading order weren't run on it. It has no Studio prototype, and it isn't meant to be merged.

### Size

| Part | With | Without | Difference |
|---|---|---|---|
| Phone app, before films | 44.15 MB | 42.77 MB | 1.38 MB (3.1%) |
| TV app, before films | 44.16 MB | 42.70 MB | 1.46 MB (3.3%) |
| Phone app, with films | 44.61 MB | 43.95 MB | 0.66 MB (1.5%) |
| TV app, with films | 44.70 MB | 43.92 MB | 0.79 MB (1.8%) |
| Web program (wasm), compressed, before films | 4.50 MB | 4.39 MB | 0.10 MB (2.3%) |
| Web program (JavaScript), compressed, before films | 3.93 MB | 3.83 MB | 0.10 MB (2.6%) |

Phone is Android arm64 and TV is Android 32-bit, both release builds. The rows with films were measured on the films branch before it was joined. A first visit in the browser downloads about 7.3 MB in all, so the packages are about 0.1 MB of that. The iPhone app wasn't measured.

### Video library

`a2ui_flutter` brings in `video_player`. Its README lists leaving that library out under "Not supported yet", so it can't be removed while the package stays. Films use the same library. With films in the app, the Android code file is the same size with and without the packages, so the library costs nothing extra.

### Start-up time

No difference could be measured. Chromium 156 opened the web reader from a local server in 12 pairs, with and without the packages in changing order, three starts each. Other work ran on the same computer, and the pairs disagree in both directions:

| Until "Start reading" shows | With, median | Without, median | Difference within a pair | Pairs slower with the packages |
|---|---|---|---|---|
| First visit | 3.5 s | 3.3 s | from 4.7 s faster to 8.1 s slower, median 0.1 s faster | 5 of 12 |
| Next visit | 3.5 s | 3.0 s | from 6.2 s faster to 4.0 s slower, median 0.3 s slower | 8 of 12 |

This doesn't show that there is no effect, only that it is smaller than the noise. An earlier run of three rounds was just as uneven. The download was the same in every round of it: about 0.1 MB less without the packages, of about 7.3 MB.

## Checks on the five pictures

Checked again on December 27, 2026, with ten samples, two for each picture, one from a novel and one from a handbook: in tests, and on Android 16 emulators of a phone and a TV with animations off. The phone ran at normal and twice the text size, the TV at normal, 1.3 and 2.0 times. No real phone, tablet or TV was used. The opened cards on the phone were drawn with Flutter's older engine, Skia: with the usual one, Impeller, the emulator's own software graphics crashed while the app kept running.

| Check | Result |
|---|---|
| TV remote | Passed at normal, 1.3 and 2.0 times the text size: the remote stops at each card, OK opens it with the focus on its words, long words scroll to their end, and Back returns to the same card |
| Keyboard | Passed: Tab, Enter and Escape on every card in tests. In a live conversation, Tab reaches every part that can be pressed and is in view, the arrows turn the book's edge and the dial, and Enter asks. Two round buttons beside the picture, seen when a keyboard or a mouse reaches them, go to the earlier and the later one |
| Large text | Passed after fixes, in the chat, opened and in a conversation, at up to 3.12 times the normal size, the largest on an iPhone. A drawing follows the reader's size up to 1.4 times. Beyond that, the opened card also writes its words out below at full size |
| Reduced motion | Passed after a fix: every picture stands still at once, and the remote scrolls without gliding |
| In a browser | Passed for the ten samples as they look in a live conversation, in Chromium 156 at 402 and 1440 wide, at normal and twice the text size set in the browser: Tab reaches the names and buttons, every word is whole, and with motion turned off in the browser no picture moves. A place that is zoomed in on leaves others at the edge or outside the picture, and Tab passes those outside by. Firefox and Safari weren't tried |
| Screen reader: names, order and actions | Passed after fixes, read from what the app hands to the screen reader. Every part has a name, says what a tap asks and asks exactly that. The book's edge turns by chapter. A name left out is never said |
| VoiceOver on an iPhone | Not checked. It needs a person with the device: [the list to listen to](../owner-checks.md#iphone) takes about five minutes |

What had to be fixed:

- At large text, words and the last step of a long chain left their card, names broke in two, and a two-line title pushed the book's edge out of its place. One label was cut at normal size.
- A name at the top or bottom of the place faded out, a little at normal size and almost completely at large text.
- On the TV, the picture outgrew the screen at twice the text size, and its words were said twice.
- With reduced motion, scrolling with the remote ran into a fault in debug builds.
- The book's edge couldn't be used with a screen reader, some areas had no name, and there was no way back to an earlier picture.
- A tap on a name left out asked about it by name, which gave it away. It now asks "What belongs here?"

`card_access_test.dart` holds these for every sample.

## Risks of keeping them

- Every release of `a2ui_flutter` from 0.4.0 to 0.8.0 had breaking changes. Both versions are pinned exactly, so an update is always a deliberate step.
- `tool/layers.dart` allows the packages only in `lib/ui/a2ui` and `lib/studio/a2ui`. The widgets that draw the cards don't import them.

## Not measured

The issue also names a middle way: `a2ui_core` with a surface of our own. It would drop `a2ui_flutter`, but the prototype uses that package too.
