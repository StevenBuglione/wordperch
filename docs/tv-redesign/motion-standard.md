# Motion standard: shelf, book, reader and back

Status: adopted December 14, 2026 for [#75](https://github.com/StevenBuglione/wordperch/issues/75). It covers phone, tablet, TV and web, which share the Compose screens in `ui/screens`. [Reader behavior and motion](premium-reader.md) describes the choreography. This record sets the numbers that choreography must meet, and how each one is checked.

Every rule here is enforced by a unit test or by the motion record, which fails its build when a journey breaks a limit. **Renderer observations** come from the test clock in `:ui:catalog:renderMotion`. **Device timing** needs named hardware and is listed separately below. Never mix the two.

## Rules

| # | Rule | Target | Checked by |
| --- | --- | --- | --- |
| M1 | Every duration, delay and spring in `ui/kit` and `ui/screens` comes from `wordperch.ui.tokens.Motion`. | No literal numbers in `tween`, `spring`, `snap` or `repeatable` arguments, no `Spring.*` presets and no `keyframes`. | `MotionStandardTest.animationsTakeTheirTimingFromMotion` |
| M2 | Nothing bounces. | Shared springs have a damping ratio of at least 0.82, an overshoot of no more than 1.2%. | `MotionStandardTest.sharedSpringsDoNotBounce` and M1 |
| M3 | Durations stay on the scale: an exit is quicker than its entrance, and a return quicker than an opening. | The transition scale tops out at 520 ms. Opening a book takes 490 ms and returning 390 ms. Controls leave in 135 ms. | `MotionStandardTest.durationsStayOnTheScale` |
| M4 | Reduce Motion keeps only fades. Nothing slides, scales, rises or travels. A shelf or book change crossfades with the previous screen in 180 ms, and any other screen change fades in over 180 ms. | Every file that slides, scales or springs checks `reduceMotion`. The reduced journeys meet M7 and M11. | `MotionStandardTest.everythingThatMovesHonoursReduceMotion` and the motion record |
| M5 | Opening a book from a shelf moves its cover as one element, from the tile to the cover on the book page. The return reverses it, and Back during an opening reverses from where the cover is. | If the book page doesn't place its cover within 460 ms (`BOOK_MATCH`), the move ends as a 180 ms fade instead of waiting. | The motion record (`open`, `return`, `interrupt`) and [Selecting a book](premium-reader.md#selecting-a-book) |
| M6 | The reader has no cover to receive the move, so entering and leaving it is a crossfade: the screen left fades out as the new one fades in. Screens draw without a background of their own, so holding the old one opaque would let it show through. | 180 ms crossfade (`FADE`), with or without Reduce Motion. | The motion record (`reader`, `reader-back`) |
| M7 | No flash: the screen's mean brightness never leaves the range between where it starts and where it ends. | Luminance excursion of no more than 24 (of 255). | The motion record |
| M8 | No layout jump: once motion settles, nothing on screen moves or pops in as loading finishes. | Late change of 0.00% (pixels changing in the 1.2 s after settling). | The motion record |
| M9 | Back restores the screen exactly: the same scroll, cover place and selection. | Return mismatch of 0.00% against the shelf before the journey. | The motion record (`return`, `interrupt`) |
| M10 | Every input gets a visible response in its first frame. | Renderer: within 3 frames (48 ms) of the input. Device: no more than 100 ms from input to visible change, and no missed frames during a transition at the device's refresh rate. | The motion record. Device timing is still open (below). |
| M11 | The transition is done by the time a reader can act. | Renderer settle: opening ≤ 560 ms, return ≤ 460 ms, reader in or out ≤ 240 ms, and every Reduce Motion journey ≤ 240 ms. An interrupted opening ≤ 640 ms, or 400 ms with Reduce Motion. | The motion record |

### The duration scale

| Token | ms | Use |
| --- | --- | --- |
| `MICRO` | 90 | An icon or label swap |
| `QUICK` | 145 | A small fade, or a sheet settling out of the way |
| `FADE` | 180 | Every Reduce Motion fade, and entering the reader |
| `STANDARD` | 240 | Content arriving in place, such as a card or answer |
| `EMPHASIS` | 520 | A score or progress sweep, or a slow breathing indicator |
| `SPIN` | 1400 | One turn of a busy indicator. Like a system activity indicator, it keeps turning under Reduce Motion: it shows status and moves nothing on the page. |
| `BOOK_IN` / `BOOK_OUT` | 490 / 390 | The cover moving between shelf and book |
| `BOOK_MATCH`, `PICKUP` | 460, 64 | The wait for the cover's destination, and the opening's first step |
| `TRACK_IN`, `TOOLS_DELAY`, `TOOLS_IN`, `EXIT`, `FOCUS` | 145, 78, 205, 135, 180 | Player controls and focus, as in [Motion and gestures](premium-reader.md#motion-and-gestures) |

Springs: `SETTLE` (0.92) for things coming to rest, and `RESPONSIVE` (0.82) for things following a hand or a selection. Stiffness is `SCREEN` (310), `SELECTION` (460) or `PRESS` (980). Pick the step that matches the size of the change. Add a token only when no step fits, and give it a use in this table.

## The motion record

```bash
tools/dev/gradlew :ui:catalog:renderMotion          # WP_MOTION_ONLY=phone,tv limits the frames
```

The record uses the fixture library (`design/fixtures/sample.json`) and its drawn covers. It runs each journey at phone (402 × 874), tablet (1194 × 834), TV (1920 × 1080) and web (1440 × 900), with and without Reduce Motion. It steps the test clock in 16 ms frames and keeps every frame.

The journeys:

- `open`: Library → the current book.
- `reader`: book → reader.
- `reader-back`: reader → book.
- `return`: book → Library.
- `interrupt`: open the book, then Back 160 ms in.

The record writes a contact sheet per journey to `ui/catalog/build/motion/<frame>-<mode>-<journey>.png`, with frames at 0, 16, 48, 96, 160, 240, 320, 400, 496 and 640 ms and the settled frame. It also writes the measurements to `motion.json` and prints them as a table.

### December 14, 2026: before and after

Before is `origin/main` at 763ea28. After is the #75 change. Both ran on the NixOS workstation with the same harness, renderer clock and fixture. Flash is the luminance excursion (M7). Settle is the renderer settle time (M11). Late change (M8) and return mismatch (M9) were 0.00% in every run, before and after, and every input responded in the first frame or within 48 ms.

| Frame | Mode | Journey | Settle before → after | Flash before → after | Response after |
| --- | --- | --- | --- | --- | --- |
| phone | full | open | 528 → 528 ms | 17 → 17 | 16 ms |
| phone | full | reader | 64 → 208 ms | 15 → 3 | 48 ms |
| phone | full | reader-back | 384 → 208 ms | 15 → 0 | 48 ms |
| phone | full | return | 432 → 432 ms | 12 → 12 | 16 ms |
| phone | full | interrupt | 592 → 592 ms | 12 → 12 | 16 ms |
| phone | reduced | open | 32 → 208 ms | 9 → 5 | 16 ms |
| phone | reduced | reader | 48 → 208 ms | 15 → 3 | 48 ms |
| phone | reduced | reader-back | 32 → 208 ms | 5 → 0 | 48 ms |
| phone | reduced | return | 32 → 208 ms | 29 → 1 | 16 ms |
| phone | reduced | interrupt | 192 → 336 ms | 27 → 8 | 16 ms |
| tablet | full | open | 544 → 544 ms | 22 → 22 | 16 ms |
| tablet | full | reader | 48 → 208 ms | 6 → 0 | 48 ms |
| tablet | full | reader-back | 384 → 208 ms | 6 → 0 | 48 ms |
| tablet | full | return | 448 → 432 ms | 18 → 19 | 48 ms |
| tablet | full | interrupt | 592 → 592 ms | 18 → 19 | 16 ms |
| tablet | reduced | open | 32 → 208 ms | 5 → 7 | 16 ms |
| tablet | reduced | reader | 48 → 208 ms | 6 → 0 | 48 ms |
| tablet | reduced | reader-back | 32 → 208 ms | 0 → 0 | 48 ms |
| tablet | reduced | return | 32 → 208 ms | 38 → 5 | 48 ms |
| tablet | reduced | interrupt | 192 → 336 ms | 38 → 7 | 16 ms |
| tv | full | open | 544 → 544 ms | 17 → 17 | 16 ms |
| tv | full | reader | 32 → 208 ms | 12 → 0 | 48 ms |
| tv | full | reader-back | 384 → 208 ms | 12 → 0 | 48 ms |
| tv | full | return | 448 → 432 ms | 11 → 12 | 48 ms |
| tv | full | interrupt | 592 → 592 ms | 21 → 23 | 16 ms |
| tv | reduced | open | 32 → 208 ms | 7 → 6 | 16 ms |
| tv | reduced | reader | 32 → 208 ms | 12 → 0 | 48 ms |
| tv | reduced | reader-back | 32 → 208 ms | 2 → 0 | 48 ms |
| tv | reduced | return | 48 → 208 ms | 30 → 3 | 48 ms |
| tv | reduced | interrupt | 208 → 320 ms | 40 → 16 | 16 ms |
| web | full | open | 544 → 544 ms | 17 → 17 | 16 ms |
| web | full | reader | 48 → 208 ms | 4 → 0 | 48 ms |
| web | full | reader-back | 384 → 208 ms | 4 → 0 | 48 ms |
| web | full | return | 448 → 432 ms | 14 → 14 | 48 ms |
| web | full | interrupt | 592 → 592 ms | 14 → 14 | 16 ms |
| web | reduced | open | 32 → 208 ms | 0 → 4 | 16 ms |
| web | reduced | reader | 48 → 208 ms | 4 → 0 | 48 ms |
| web | reduced | reader-back | 32 → 208 ms | 0 → 0 | 48 ms |
| web | reduced | return | 32 → 208 ms | 30 → 3 | 48 ms |
| web | reduced | interrupt | 192 → 320 ms | 30 → 4 | 16 ms |

What the record found on `main`, and what changed:

- **Reader entry was a cut**, and leaving the reader cut to the empty background before the book page rose in, a dip of up to 15. Both are now 180 ms crossfades.
- **Reduce Motion flashed on the way back.** A screen change under Reduce Motion was a cut. Returning to the shelf drew one frame of the shelf before its covers had been placed, so the screen dipped by 27–40 in mean brightness. Shelf and book changes are now crossfades. Back during one reverses it from the blend on screen. Other screen changes fade in over 180 ms without the rise or scale.
- **A return paused before moving.** On `main` the cover sat still for up to 64 ms on tablet and web while the shelf laid out, and only the tab bar popping back in showed that Back had registered. Back now lifts the cover at once, and the cover heads straight for the tile it was opened from. The measured tile refines the place when it arrives. The tab bar fades back in.
- **38 hard-coded timings** in `ui/kit` and `ui/screens` now use tokens, and M1 keeps it that way. The reader's mode marker sprang with a 0.78 damping ratio, about 2% overshoot. It now uses `RESPONSIVE`.

## Device timing (open)

The renderer can't see frame cost or input latency. M10 and the missed-frame part of M11 need a capture at the device's refresh rate, from input to settled frame, of the same journeys and fixture. Run it on these devices:

| Device | Build | Input | Target |
| --- | --- | --- | --- |
| Android TV (the paired BRAVIA) | Release APK | Remote Select and Back | ≤ 100 ms to first change, 0 missed frames at 60 Hz |
| iPhone | Release build | Tap and edge swipe | ≤ 100 ms, 0 missed frames at 120 Hz |
| Tablet | Release build | Tap | ≤ 100 ms, 0 missed frames |
| Web | Production Wasm build in Chromium and Safari | Click, Escape | ≤ 100 ms, ≤ 1 missed frame per journey |

Record the build, hardware, refresh rate and input with each capture. Report any degradation against the previous capture.

## Not yet covered

- **TV Home rows and search results** have no cover origin, so opening from them fades. See [#38](https://github.com/StevenBuglione/wordperch/issues/38).
- **Phone tab bar.** The tab bar and Now Reading strip still leave on the first frame of an opening, rather than fading with the shelf.
- **The rest of #75's checklist** is still to record:
  - slow covers;
  - missing artwork;
  - repeated taps;
  - focus after Back midway through an animation, on hardware;
  - contrast over varied covers;
  - Reduce Transparency.
