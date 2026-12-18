# Motion standard: shelf, book, reader and back

Status: adopted December 14, 2026 for [#75](https://github.com/StevenBuglione/wordperch/issues/75). It covers the Flutter reader on phone, tablet, TV and web. [Reader behavior and motion](premium-reader.md) describes the choreography. This record sets the rules that choreography must meet and how each one is checked.

**Browser cadence** comes from the release web reader in a test browser. **Device timing** needs named hardware and is listed separately below. Never mix the two.

## Rules

| # | Rule | How it is met |
| --- | --- | --- |
| M1 | Every animation takes its duration from `motion(context, ms)` in `lib/kit.dart`. | Review. Timers that are not animations, such as a popover's 3 seconds, use plain durations. |
| M2 | Reduce Motion keeps no movement. When the system turns animations off, `motion()` returns zero, so screens and controls change without sliding, scaling or travelling. | `motion()` reads `MediaQuery.disableAnimationsOf`. |
| M3 | Nothing bounces. Use `curve` (`Curves.easeOutCubic`) from `lib/kit.dart` for things coming to rest. | Review |
| M4 | Opening a book from a Home shelf moves its cover as one element, from the tile to the cover on the book page. The return reverses it. | A `Hero` on the cover: `lib/reader/home_hero.dart` and `lib/reader/book_header.dart` |
| M5 | No flash: the screen's brightness never leaves the range between where it starts and where it ends. | Device and browser review |
| M6 | No layout jump: once motion settles, nothing on screen moves or pops in as loading finishes. Captions and covers reserve their space. | Device and browser review |
| M7 | Back restores the screen exactly: the same scroll, cover place and selection. | `flutter_home.py --library` and the Flutter tests |
| M8 | Every input gets a visible response in its first frame. | Device timing (below) |
| M9 | Slow or missing artwork changes nothing about the motion. A cover still loading, or a book with none, moves as its typeset stand-in (`TypesetJacket`). | Review |
| M10 | A repeated tap opens a book, or its reader, once. One Back then returns to where the reader started. | Review |

## Browser cadence

```bash
python3 tests/integration/flutter_motion.py --sizes phone tablet web --runs 3
```

`flutter_motion.py` operates the release web reader against a disposable server and synthetic catalog. It counts `requestAnimationFrame` intervals while the shelf sits idle, scrolls, opens details, turns a page, plays Focus, opens the Notebook editor, types and rotates. It reports the median, p95 and maximum interval of each step, and the renderer's peak memory. These describe the browser's cadence, not presented frames or display latency.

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

- **Other origins**, such as the Library grid and search results, have no shared cover, so opening from them fades. See [#38](https://github.com/StevenBuglione/wordperch/issues/38).
- **The rest of #75's checklist needs hardware or the owner's eye:**
  - focus after Back midway through an animation, on a TV remote and a keyboard;
  - contrast over varied covers;
  - Reduce Transparency.
