# Visual review for #288

Review one preset at a time. Use the original Navigation and Study kit for composition. Use Apple Music, Books and TV recordings for gesture direction, interruption, layering and settling. Keep private art and clips on the review workstation. Studio uses the shared reader with synthetic books and disposable roles.

## Reproduce

Build with `tools/dev/flutter-review build` and open the [Studio workspace](studio.md#review-a-change). In **Environment**, load the matching PNGs or choose **Open clip**, set in and out points and replay alongside a journey. Check the reference label. The two clocks run independently.

- **Read and listen** covers connected navigation, Search, the book, Page and Listen. Pause and take over. Pull a short distance, reverse and cancel. Minimize, scroll Home, reopen and check position. Check for jumping artwork, competing controls and flashes on return. On TV use the remote.
- **Read a chapter**, **Browse the library** and **Focus reading** cover page turns, exact shelf return, speed and explicit playback. Inspect the separate chapter, X-Ray, display, PDF, scan and comic entries.
- **Ask about a book**, **From passage to note** and **Revisit a note** cover history, an attributed source, an AppFlowy draft, saving and returning to the same chapter offset. Repeat with an unsaved draft and a canceled pull. The script supplies a known range. OS selection handles require a separate check. Model and voice output are simulated.
- Inspect recap setup, story, quiz, answer review, people, notes, sign-in, preferences and each permitted administration view directly. A shared TV omits private paths.

## Offline evidence

Use a fresh private directory outside the checkout. Run the browser check in `tests/integration/flutter_review.py` against the loopback Studio build with `--devices phone --motion --variants --output "$folder/Review"`. Each display records the engine and SHA-256 of the JavaScript served. Keep WebKit in its own directory. Retain the matching build and manifest.

Put original kit PNGs in `Kit` and optional earlier captures in `Before` under that folder. Run `tools/dev/studio-evidence "$folder"` and open the local `Review.html`. Alternatively use **Review captured frames** in Studio. Never publish the folder, HTML or recordings.

Read the caption before comparing. A related composition, earlier build, previous step or access restriction leaves a gap in direct kit coverage. Motion review shows up to four captured Flutter paints after input with elapsed times. Held 25%, 50% and 75% player pulls test geometry. The expansion and collapse guides have independent timing. Capturing frames adds overhead. Measure cadence separately on hardware.

## Review status

The catalog includes 68 entry states, seven journeys with 48 stops on a private display and 12 recovery and accessibility cases. Approval remains open for secondary screens without direct references, interrupted motion, real input, accessibility, device performance and the owner’s visual review. Browser presets cannot establish physical iPad rotation, screen reader behavior, TV remote focus or native memory pressure. Keep distribution separate.

### Evidence by display

Flutter 3.47.4 release Studio runs on loopback Chromium with CanvasKit and synthetic content. The private review host serves the same bundle. The entries below record human-visible comparisons with the original kit where available and related or earlier frames otherwise. Missing direct references remain open. There is no baseline approval.

| Preset | JS SHA-256 prefix | Review |
| --- | --- | --- |
| iPhone 402 × 874 | `41785677c638` | 68 entry states, 12 variants, seven journeys and drag phases reviewed. The player follows the dock and cancellation restores the sheet. Compare book typography and Notebook toolbar density again with the owner. Earlier WebKit run covered listening and the passage round trip. |
