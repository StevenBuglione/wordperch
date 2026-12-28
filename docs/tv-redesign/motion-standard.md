# Motion standard: shelf, book, reader and back

Status: adopted December 14, 2026 for [#75](https://github.com/StevenBuglione/wordperch/issues/75). It covers the Flutter reader on phone, tablet, TV and web. [Reader behavior and motion](premium-reader.md) describes the choreography. This record sets the rules that choreography must meet and how each one is checked.

**Browser cadence** comes from the release web reader in a test browser. **Device timing** needs named hardware and is listed separately below. Never mix the two.

## Rules

The numbers live next to the checks, in `MotionLimit` at the top of `apps/flutter/test/motion_standard_test.dart`. Change one there and here together.

| # | Rule | Number | Check |
| --- | --- | --- | --- |
| M1 | Every animation takes its duration from `motion(context, ms)` in `lib/kit.dart`, or from a route that is `still`. | With Reduce Motion the page is complete within two frames. | `motion_standard_test.dart`, `swipe_back_test.dart` |
| M2 | Reduce Motion keeps no movement. Screens and controls change without sliding, scaling or travelling. | No cover in flight, and the same places in the first frame and after it settles. | `motion_standard_test.dart`, `wide_linked_cover_test.dart`, `couch_linked_cover_test.dart` |
| M3 | Nothing bounces. | A cover never moves back by more than half a pixel or grows past its end. | `motion_standard_test.dart` |
| M4 | Opening a book moves its cover as one element, from the tile to the cover on the book page. The return reverses it. | One cover in flight, and no frame covers more than a fifth of the way. | `motion_standard_test.dart` on phone, tablet and web, `couch_linked_cover_test.dart` on TV, `phone_linked_cover_test.dart` for search |
| M5 | No flash. The screen's brightness stays in the range between where it starts and where it ends. | At most 5% of full brightness outside that range, 8% while late covers arrive, and at most 8% from one frame to the next. | `motion_standard_test.dart`, in the dark and light themes, for the book page and the reader |
| M6 | No layout jump. Once motion settles, nothing on screen moves or pops in as loading finishes. | After 560 ms no line moves by half a pixel when covers come 3 seconds late. | `motion_standard_test.dart` |
| M7 | Back restores the screen exactly: the same scroll, cover place, selection and focus, even when it comes halfway. | The same place to the pixel. | `motion_standard_test.dart`, `couch_linked_cover_test.dart`, `tab_places_test.dart`, `flutter_large_library.py` |
| M8 | Every input gets a visible response at once. | A change in the first or second frame, and at most 100 ms on a device. | `motion_standard_test.dart` counts the frames. Device timing (below) measures the time. |
| M9 | Slow or missing artwork changes nothing about the motion. A cover still loading, or a book with none, moves as its typeset stand-in. | The limits of M3 to M8. | `motion_standard_test.dart` with covers that are 3 seconds late and with none, `couch_linked_cover_test.dart` with none and with covers 12 seconds late. A TV shows no tile picture until the cover is there, so a late cover has no flight. |
| M10 | A repeated tap opens a book once. One Back then returns to where the reader started. | One page after two taps in the same frame or 40 ms apart, and on TV after Select twice within 0, 40 or 120 ms. | `motion_standard_test.dart`, `couch_linked_cover_test.dart` |

The page behind a book that opens is dimmed by a tenth at most, whatever the theme. It was 43% until December 27, 2026, which showed as a dark blink in the light theme.

## Browser cadence

```bash
python3 tests/integration/flutter_motion.py --sizes phone tablet web --runs 3
```

`flutter_motion.py` operates the release web reader against a disposable server and synthetic catalog. It counts `requestAnimationFrame` intervals while the shelf sits idle, scrolls, opens details, turns a page, plays Focus, opens the Notebook editor, types and rotates. It reports the median, p95 and maximum interval of each step, and the renderer's peak memory. These describe the browser's cadence, not presented frames or display latency.

## How soon the browser answers

```bash
python3 tests/integration/flutter_answer.py --web now=apps/flutter/build/reader --sizes phone web --runs 3
```

`flutter_answer.py` opens a book, goes back with the Back button and, on a wide page, with Escape, and starts reading. For each step it measures from the browser's own time of the click or key to the first frame in which the reader's canvas looks different. It counts missed frames until 900 ms after that. It names the renderer with every line. A software renderer's times say nothing about a real device, and WebKit always calls itself "Apple GPU".

The times are measured **without the screen reader's tree**. With it on, Flutter's web engine keeps a press back for up to 200 ms.

`--web` takes several builds and measures them in turn, for a comparison before and after a change. `--chromium-flag=--use-angle=vulkan --chromium-flag=--enable-gpu` draws with the graphics card.

### Measured on December 27, 2026

Before is `b887d345f`, the commit right before the covers stopped jumping and the screen stopped blinking. After is `20d521ac4`, build 294. Other changes lie between them too. Both are production Wasm builds, against a disposable server with 61 synthetic books. The computer has an NVIDIA GeForce RTX 3070 and runs Linux. The browsers were headless at 60 frames a second, and nothing else ran in a browser. The load stayed below 7.

Each cell gives the median and the largest value, before → after.

| Browser and size | Step | Times measured per build | First change, ms | Missed frames |
| --- | --- | --- | --- | --- |
| Chromium 156, graphics card, 402 × 874 | Open a book | 9 | 26, 48 → 26, 44 | 0, 0 → 0, 0 |
| | Back | 6 | 27, 31 → 26, 30 | 0, 0 → 0, 0 |
| | Start reading | 3 | 46, 47 → 42, 48 | 17, 17 → 17, 17 |
| Chromium 156, graphics card, 1440 × 900 | Open a book | 12 | 55, 109 → 53, 76 | 0, 7 → 0, 8 |
| | Back | 6 | 43, 53 → 44, 52 | 1, 3 → 0.5, 2 |
| | Escape | 3 | 48, 61 → 50, 53 | 0, 0 → 0, 0 |
| | Start reading | 3 | 49, 54 → 46, 48 | 3, 4 → 3, 4 |
| WebKit 27.2 on Linux, 402 × 874 | Open a book | 6 | 31, 49 → 33, 58 | 0, 2 → 0, 2 |
| | Back | 4 | 27, 55 → 24, 33 | 0.5, 1 → 0, 0 |
| | Start reading | 2 | 42, 44 → 38, 39 | 15, 15 → 17.5, 20 |

- **Nothing got slower to answer.** Every first change in build 294 came within 76 ms, under the 100 ms target. One of the 54 earlier ones took 109 ms.
- **Start reading misses the target for frames**, in both builds. At phone size one gap lasts about 300 ms, at 1440 × 900 up to 83 ms. The test chapter is a single paragraph of about 10,000 letters, which makes this gap longer than in an ordinary book.
- **The first book opened after the page loads** misses 6 to 8 frames at 1440 × 900, in both builds. Later ones miss none in build 294.

This is a desktop browser, not a phone, a tablet, a TV or Safari.

### Start of reading, build 298

Build 298 lays out a chapter in smaller steps. Measured before it joined, on the same computer in Chromium 156, with 20 openings per version and size at the start of a chapter. Each cell gives the median and the largest value.

| Size | Words after the tap, build 296 | Words after the tap, with the change | Longest pause, both versions |
| --- | --- | --- | --- |
| Phone | 188, 217 ms | 176, 194 ms | median 67 ms |
| Computer | 213, 245 ms | 206, 234 ms | median 83 ms |

With the change no pause was longer than 83 ms. The first book opened after the page loads still misses 6 to 8 frames at 1440 × 900. That is the book page being built and laid out for the first time, not the reader.

## Device timing (open)

A browser run can't see frame cost or input latency. M8 and missed frames need a capture at the device's refresh rate, from input to settled frame. Run it on these devices:

| Device | Build | Input | Target |
| --- | --- | --- | --- |
| Android TV (the paired BRAVIA) | Release APK | Remote Select and Back | ≤ 100 ms to first change, 0 missed frames at 60 Hz |
| iPhone | Release build | Tap and Back | ≤ 100 ms, 0 missed frames at 120 Hz |
| Tablet | Release build | Tap | ≤ 100 ms, 0 missed frames |
| Web | Production Wasm build in Chromium and Safari | Click, Escape | ≤ 100 ms, ≤ 1 missed frame per journey |

Record the build, hardware, refresh rate and input with each capture. Report any degradation against the previous capture.

## Not yet covered

- **A book opened without its cover**, such as from a button or a line of text, has nothing to move, so its page grows or fades in.
- **Reading what the owner sees.** Focus bounds, contrast and Reduce Transparency have checks of their own: `couch_linked_cover_test.dart` and `motion_standard_test.dart` for where the focus is, `light_behind_words_test.dart` and `bar_title_contrast_test.dart` for words over any cover, and `system_solid_glass_test.dart` for solid glass. Whether it feels right on a real TV, iPhone and iPad is the owner's to say, in [Owner checks](../v2.0/owner-checks.md).
