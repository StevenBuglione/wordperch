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
| Android phone 360 × 800 | `41785677c638` | 68 entry states, 12 variants, seven journeys and held pulls. A breakpoint displaced Display and the title. On `fd5e288dd511` the corrected dock, ten related entries and seven journeys passed. |
| Portrait phone follow-up | `9d066065ce8a` | Verified the shared sample heading, drop cap and passage offsets on both phones. Read a chapter and From passage to note both passed. The selected passage carries a real sample annotation, unlike the unmarked kit. |
| Phone landscape 874 × 402 | `1c667c6f3a7a` | 68 entry states, 12 variants and 7 journeys including held pulls. The first redesign obscured the tap target for chapter one. The repeat passed after reserving dock space and moving the series link beside the cover. The rotated player retains its session, transport and three-column X-Ray. At this size the mini player uses an icon-only bar. |
| iPad portrait 834 × 1194 | `8591fe3ce15c`, `91d9ae6d3793` | 68 scenes, 12 variants and seven journeys. Revisited eight scenes and the journeys after bringing reading type to 25 logical pixels, a 650-wide column and a 90-pixel Focus word. The page and transport stay in the context of the selected book. Rotation was exercised in Flutter tests, without a physical iPad. |
| iPad landscape 1194 × 834 | `91d9ae6d3793`, `4169c996bcc1` | 68 scenes, 12 variants and seven journeys. The two-page comparison caught a collision between the back control and chapter title. A follow-up on 12 scenes and all journeys verifies the new inset, the five-column Library, shared top tabs, continuous dock, two-page Controls and transport above X-Ray. Page remains available in scrolling mode. |
| Android tablet 800 × 1280 | `4169c996bcc1` | Reviewed 68 scenes, 12 variants and seven journeys. The four-column Library and portrait book stage retain a full first shelf. The listening pull returns to the selected book, while the kit illustrates the same motion over Home. Check the tall empty space above the guide with the owner. |
| Android landscape 1280 × 800 | `4169c996bcc1` | 68 scenes, 12 variants and seven journeys. Compared the top bar, two-page layout, search shelves and transport with the kit. The held pull followed the finger. The release did not consistently show the traveling cover. |
| Small landscape 1024 × 600 | `4169c996bcc1` | 68 scenes, 12 variants and seven journeys. Chapter one remains available above the fold and the transport clears the X-Ray items. Reproduced a lost expansion animation when the dock disappeared on the first frame. |
| Small landscape motion repeat | `e5b90c6d41d7` | Reviewed the 18-stop listening journey again. The cover now moves from its dock position through the expanding surface. Tests on rotated phone and tablet check that the full player yields its cover to the transition. The release passes through the frosted dock. Timings are sampled paints, not a frame-rate measurement. |

The 1,817-test Flutter check and isolated Linux release PWA check against the sample Rust service covered the first iPhone pass. Subsequent phone fixes passed a focused 124-test batch including rotation, reader controls, lookup, navigation, search, Notebook and Studio. These checks use synthetic inputs. No private account, enrollment or release was involved.
