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

"Without" is a trial copy in which our own surface (439 lines, against 478 with the packages) draws the same five pictures. It passes the same card tests. It has no Studio prototype, and it isn't meant to be merged.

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

Not measured yet.

## Checks on the five pictures

| Check | Result |
|---|---|
| TV remote | Passed in `story_cards_test.dart`: a key opens every card and Back returns to it |
| Keyboard | Passed: Tab, Enter and Escape on every card |
| Screen reader order | Passed in the test: words above, card, words below. An opened card reads from top to bottom |
| Large text and reduced motion | Passed |
| VoiceOver on an iPhone | Not checked. It needs a person with the device |

## Risks of keeping them

- Every release of `a2ui_flutter` from 0.4.0 to 0.8.0 had breaking changes. Both versions are pinned exactly, so an update is always a deliberate step.
- `tool/layers.dart` allows the packages only in `lib/ui/a2ui` and `lib/studio/a2ui`. The widgets that draw the cards don't import them.

## Not measured

The issue also names a middle way: `a2ui_core` with a surface of our own. It would drop `a2ui_flutter`, but the prototype uses that package too.
