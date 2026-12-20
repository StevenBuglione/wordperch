# Visual review for #288

Review one preset at a time. Use the original Navigation and Study kit for composition. Use Apple Music, Books and TV recordings for gesture direction, interruption, layering and settling. Keep private art and clips on the review workstation. Studio uses the shared reader with synthetic books and disposable roles.

## 402 × 874 phone surfaces and motion

The [mobile review sequence](mobile-design-review.md) is the current plan for #288 and #289–#294. Keep the phone fixed until the owner has reviewed this pair of phases. Older display records below are history. They do not approve this build.

Start on **Home** with Play off. Hold the selected symbol before moving. Slide across two adjacent labels, then reverse and release. Check that the accent follows the glass and the buttons remain where they started. Tap Notebook and then Home. While the selection is returning, tap Library. Watch the edge of a jacket through the selection. The artwork should enlarge inside the lens, move with it and return to its original size on release. The lens should turn from its current position. Compare with the held slide and tap in Apple Music’s Tabs recording. Reduced motion keeps the selection on a whole tab.

For the cover and player, open **Book details → Explore the book**. Scroll into the chapters, reverse, open the author, inspect the series and follow a note back to its passage. Then use **Home → Read from Home**. Start playback, pull down, scroll until the dock contracts and reopen it. Pause the tour to slide across the tab bar, reverse and cancel. Check that the original tab stays selected until release.

In **Read from Home**, pause at step 10, still on Book details. Drag up through the chapters. Watch the labels fade, Search separate and the player move between the buttons. Drag down before it lands. Try tapping Navigation once the player settles. The chapter should stay where it was. Repeat at step 11 on Home. Compare the same movement in Music Center around 6.4–6.94 seconds and the two settled states in the kit.

With the player docked, pause the Home walkthrough at step 11 and again at 12. In **Environment → Player pull**, compare 25%, 50% and 75% with the kit. Reverse to 25%, choose **Rest** and check that the book is still playing. Repeat by hand. Watch for one title, a centered transport and continuous artwork as the player opens. Compare these moments with Music Center around 10.15–10.8 seconds. At step 13 check the downward pull against the earlier movement around 3.9–4.9 seconds.

In **Search → Find a book by author**, try scrolling before pressing Play. The title and account circle leave with the page. The field stays in reach while cover colors move behind it. Start at the bottom, tap the field, clear the query and scroll back. With a book playing, scroll down until the player contracts. Reverse slightly. The last action should stay clear of the expanded player. Check the same movement with large text and without artwork.

In **PDF** and **Scan**, drag a page under the top controls and reverse. Paper should continue under the thumbnail strip to the bottom edge. The gap between sheets travels with the paper. Check the strip again after zooming and hiding the controls.

Compare the same gestures with the Navigation and Study kit, Apple Music Bar, Search, Results, Detail, Live and Center recordings, Apple Books reading and PDF controls, and Apple TV Details. Music supplies the player and material references. Books and TV inform edge treatment and hierarchy. Their content, system chrome and aspect ratios differ. The Flutter Studio uses Inter and simulated insets. The glass filters the live backdrop, adjusts luminance and chroma and paints an edge highlight that responds to touch. It does not reproduce system optical refraction. Solid and high contrast controls skip backdrop sampling.

| Check | Evidence on the phone preset |
| --- | --- |
| Initial sweep | Chromium and CanvasKit build `4ab6bb4d53e3` covered 68 entry screens, 13 variations and 48 journey stops. Reviewing the frames exposed a safe-area mismatch in account routes and a player overlap. |
| Continuity | On `03a3aee626c2`, touch replay covered five destinations, held tab selection, reversal and cancellation. Timed replay covered both scroll directions and the player. The running player briefly crossed its title during expansion. The root surface correction on `676e6b311097` passed 25 targeted entries including sign-in and administration. |
| Corrected build | `cbba2d75e905` passed the Home, chapter, Book details and Ask scripts in Chromium, 19 supporting entries and 13 variants. Replayed expansion at 16 controlled times and compared the title position with the earlier overlap. The 13 stops in Explore the book also passed in Linux WebKit through the Studio shell. |
| Search and player | On `51d3ccffbf73`, Chromium covered the 16 Home steps, 36 chapter steps, 13 Search steps and the 18-step Read and listen round trip. Replayed scrolling in dark, paper, solid, contrast, double type, missing artwork and reduced motion. Compared Apple Music Search and Results against the original kit. Slow replay showed a clipped avatar at the start of editing. |
| Search correction | On `1fe6e7a7f573`, compared the changed title fade at 36 ms and six further samples. The heading and avatar now fade together above the same input. The player stayed active through collapse and reversal. Double type reached the last action. All 13 Search steps passed in Linux WebKit through Studio. The 68 entry screens and 13 variants on this build exposed a charcoal strip beneath PDFs and scans. |
| Fixed pages | On `c6e8c157932a`, replayed Search and the PDF, scan and comic page controls in Chromium and Linux WebKit. The earlier PDF and scan captures failed a new check at rows 839 and 840. The new captures pass. A separate Chromium touch replay checked both edges during a held scroll and after reversal. The Search and single comic entry frames matched the previous build within Chromium. |
| Tab and player glass | On `c9775ab3e769` compared the Music Tabs clip at 15 fps with a stationary hold, ten drag positions, reversal, cancellation and eight samples of a Home to Notebook tap. The first trial jumped straight to the new selection. Keeping the dock mounted restored the movement. Compared the result with the original kit, Music Center, Books controls and TV Details. The lens enlarges the foreground. Background distortion and device frame pacing remain different review questions. |
| Motion replay | On the same build, Chromium covered 16 Home, 36 chapter, 13 Search and 13 Book details stops, plus 13 access and recovery variants. Inspected 60 timed player frames and Search during playback. Replayed both scroll directions on Home, Library, Book details, Search and a short static Notebook list. Linux WebKit followed six direct taps across all five destinations. |
| Held player | On `c9775ab3e769` the jacket stopped short, and mini controls stayed at the right edge until release. Compared Music Center, the original kit and the actual upward and downward gestures. An intermediate crossfade doubled the title. A later trial clipped the transport at 75% from the compact dock. On `27dbbcd10449` the jacket keeps growing, the single heading moves into place and each row enters as space opens up. Bookmark state appears when the reader takes over. |
| Interaction evidence | On `27dbbcd10449` Chromium covered 16 Home, 36 chapter and 11 Listen stops, three compact lift positions and 49 controlled touch captures including reversal, cancellation and release. Linux WebKit paired the wide dock with the three expansion guides, reversed the lift and restored playback before a downward pull. The 36-step Studio slow replay exceeded 15 seconds under load and ran in about 13 seconds on repeat. Chromium reported software rendering and video frame cleanup warnings. The percentage of finger travel differs from elapsed time in the kit animation. |
| Screen inventory | On `27dbbcd10449` the phone sweep produced 68 entry screens and 13 variants. The first process ended early. Three batches captured the remaining 48 entries with the same build stamp. The offline viewer paired 11 entries with the kit, 13 with Books, four with Music and one with TV. The remaining 39 used earlier Studio frames to check for regressions. Apple guides show related interactions. They cannot approve the content of WordPerch screens. |
| Moving glass | On `8e3dae425c4b`, compare the Tabs recording in Music around 4.4–5 s with a hold, ten drag positions, a cancellation and eight samples of a tap. At 3× pixel density the first trial softened the cover into a wash. The revised dock retains fine detail and the moving selection magnifies the art as well as the symbols. Compare both sizes of the player with Music Center and the original kit. The lens still differs from the curved light and fine color separation in the recording. |
| Scroll and return | On the same build Chromium captured 45 touch states across Home, Library, Book details, Search and Notebook. The short Notebook list stays still. The replay also covered 16 Home stops, 36 chapter stops, three lifts and 13 variants. Linux WebKit followed six taps through all five destinations and back to Home. The 3× crops use simulated Chromium density. |
| Updated inventory | On `8e3dae425c4b`, all 68 phone entries, 13 variants, three lifts and the chapter journey entry opened in the private Studio comparison. The screen sweep resumed from saved frames after a process ended early. The 68 entries have 11 kit frames, 17 Books guides, five Music guides, two TV guides and 33 earlier Studio images. Among the 85 pairs, 54 current frames exactly match `27dbbcd10449`. On Home and Book details the changed pixels are confined to the dock. The additional interaction guides do not supply missing designs for the conversation, writing or administration flows. |
| Additional guides | In the private Studio comparison use Books 11 Modes → Turn for the mode picker, 14 Themes → Customize for reading preferences, 15 Type → Layout for accessibility and 22 Actions → Actions for Add Note from a selected source. Compare Music 29 Music → Top with the full settings list. The original Settings kit image shows only the quick popover. TV 11 Options → Speed illustrates a checked choice above playback for Voice. It does not demonstrate voice behavior. |
| Compact playback | On `8e3dae425c4b` Search appeared twice while the mini player crossed the end controls. The first trial on `94cea3501afb` left Book details expanded on scroll and some shelf text was visible through the caption. Compare Music Center at 6.4–6.94 seconds with the 13 stages on `2b233eb86eed`. The end controls now separate before the player descends. The caption uses a slightly stronger blur. The private comparison pairs both screens with the original clip and earlier builds. The preview aligns corresponding stages for inspection. It does not measure native timing. |
| Navigation checks | On `2b233eb86eed`, Chromium replayed 16 Home stops, 36 chapter stops, 13 Book details stops and three player lifts. Touch checks covered both directions on Home and Book details, a reversal before landing, cancellation and Search with playback active. Linux WebKit opened the kit beside Studio, sampled lifts at 25%, 50% and 75%, reversed to 25%, restored the player and checked a downward pull at 50%. The full entry inventory above is for the preceding build. |
| Collection captions | The same player acquired a yellow double underline on the author and series routes in `2b233eb86eed`. The overlay sat outside the page's normal text styling. On `b7debd5a6f6f` Chromium repeated both directions on Home and Book details and followed a playing book through a 58-book author, a six-book series and back to the filtered results. The mini player kept the same typography at both sizes and the filter survived the return. The private comparison has 13 positions each for Home and Book details, with earlier builds and the Music clip. |
| Regression checks | The Flutter check passed 2,095 tests. The caption regression compares the rendered title and chapter styles on both collection routes with Book details. Widget tests sample the two 48-point targets during contraction, reversal and expansion in both writing directions. Restoring navigation on Book details preserves the chapter location and playback session. Pixel tests cover a bright background, alternating bands, local magnification and clipping at the left, middle and right tabs. At standard and double text size the fully lifted jacket, heading and play target meet the open stage within half a logical pixel in widget tests. Tests measure selection position and size after a hold, interrupted tap, reversal and cancellation, including reduced motion and right-to-left travel. Search tests cover a focused field with a simulated 320-point keyboard inset and the last action with the player restored. A held pointer can outlive the mini player. Verify that cancellation and release are harmless after its removal. Check the moving jacket against the controls in both dock positions. The browser guard samples both margins and the interior for broad black strips and checks account boundaries separately. Intentional black Focus playback remains available. |

The private comparison includes the original references, timed strips, earlier and corrected frames, and build identifiers. The tests used synthetic content and loopback HTTP. The private Studio host was checked against the compiled assets. There was no phone installation, real account, inference, device recording or household update. These checks do not measure iOS frame pacing. Keyboard insets were simulated in widget tests. Native keyboard, physical gestures, VoiceOver and owner approval are open. Leave the other display presets and generated answer work for their scheduled reviews.

## Reproduce

Build with `tools/dev/flutter-review build` and open the [Studio workspace](studio.md#review-a-change). In **Environment**, load the matching PNGs or choose **Open clip**, set in and out points and replay alongside a journey. Check the reference label. The two clocks run independently.

- **Read and listen** covers connected navigation, Search, the book, Page and Listen. Pause and take over. Pull a short distance, reverse and cancel. Minimize, scroll Home, reopen and check position. Check for jumping artwork, competing controls and flashes on return. On TV use the remote.
- **Read a chapter**, **Browse the library** and **Focus reading** cover page turns, exact shelf return, speed and explicit playback. Inspect the separate chapter, X-Ray, display, PDF, scan and comic entries.
- **Ask about a book**, **From passage to note** and **Revisit a note** cover history, an attributed source, an AppFlowy draft, saving and returning to the same chapter offset. Repeat with an unsaved draft and a canceled pull. The script supplies a known range. OS selection handles require a separate check. Model and voice output are simulated.
- Inspect recap setup, story, quiz, answer review, people, notes, sign-in, preferences and each permitted administration view directly. A shared TV omits private paths.

## Offline evidence

Use a fresh private directory outside the checkout. Run the browser check in `tests/integration/flutter_review.py` against the loopback Studio build with `--devices phone --motion --variants --output "$folder/Review"`. Each display records the engine and SHA-256 of the JavaScript served. Keep WebKit in its own directory. Retain the matching build and manifest.

Put original kit PNGs in `Kit` and optional earlier captures in `Before` under that folder. Run `tools/dev/studio-evidence "$folder"` and open the local `Review.html`. Alternatively use **Review captured frames** in Studio. Never publish the folder, HTML or recordings.

To revisit a subset on a newer build, capture into a fresh subdirectory such as `"$folder/Repeat/Review"`. Add `--follow-up Repeat` when indexing the original folder. List repeated runs oldest first. Each repeated scene replaces its entire sample sequence and carries its own build stamp. Other scenes retain their original evidence. Compare the stamp above the images before judging a change.

For an entry without a kit counterpart, optionally add a local PNG to `Guides`, for example `Books-iPad-chapters.png`. The name uses the source app (Books, Music or TV), capture device (iPad or iPhone) and scene identifier. Rebuild the offline index. The original kit takes precedence. Phone layouts use iPhone guides, while the other layouts use iPad guides as interaction references only. Private TV paths and remote alternatives retain their own labels. Keep the entire evidence directory private.

Read the caption before comparing. A related composition, earlier build, previous step or access restriction leaves a gap in direct kit coverage. Motion review shows up to four captured Flutter paints after input with elapsed times. Held 25%, 50% and 75% player pulls test geometry. The expansion and collapse guides have independent timing. Capturing frames adds overhead. Measure cadence separately on hardware.

## Review status

The catalog includes 68 entry states, seven journeys with 48 stops on a private display and 13 recovery and accessibility cases. Approval remains open for secondary screens without direct references, interrupted motion, real input, accessibility, device performance and the owner’s visual review. Browser presets cannot establish physical iPad rotation, screen reader behavior, TV remote focus or native memory pressure. Keep distribution separate.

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
| Large landscape 1366 × 1024 | `e5b90c6d41d7` | 68 scenes, 12 variants and seven journeys. The initial expansion sample missed the middle of the transition. Repeated Read and listen in isolation and compared the rising cover, the larger title area and final player. Expansion was visible at 88, 267, 364 and 477 ms. These are capture times only. |
| Web 1440 × 900 | `e5b90c6d41d7`, `d9d005b18eae`, `3de937d81bac` | 68 scenes, 12 variants and seven journeys. Compared Library against full-width kit art and changed the number of covers from six to seven. Revisited the dock, shelf return, grid spacing and title placement. |
| Tablet and web Library repeat | `3de937d81bac` | The full-width originals show six covers on all four landscape tablets, superseding the earlier five-column assessment. Repeated Library and Browse the library in each landscape size and web. The web grid has seven covers. The test also verifies resize at 1000 pixels, and the landscape phone search check follows a result below the fold and verifies the restored query and scroll. |
| Narrow web 600 × 760 | `3de937d81bac`, `68a240b8346e` | Reviewed 68 scenes, 12 variants and seven journeys. Revisited Home, Details, listening X-Ray, chapter and Library navigation. Added space between the top tabs and the cover and aligned three X-Ray entries in the standard text setting. Larger type retains a vertical list. |
| TV 1920 × 1080 | `17ecf54d15b4`, `a18bb42c6234`, `a30012f4aded` | 68 entries including 19 restricted routes and seven remote substitutions. 12 variants and six journeys. Added focus contrast, tabs on details and centered remote controls. Repeated captures after awaiting the artwork and correcting safe areas. |

The 1,817-test Flutter check and isolated Linux release PWA check against the sample Rust service covered the first iPhone pass. Subsequent phone fixes passed a focused 124-test batch including rotation, reader controls, lookup, navigation, search, Notebook and Studio. These checks use synthetic inputs. No private account, enrollment or release was involved.

## Coverage and acceptance limits

The combined private review holds 816 scene entries, 144 state variants and 569 stops from 83 journeys across the twelve sizes. Another 44 touch captures cover partial pulls and cancellation. The viewer distinguishes 131 directly mapped kit scenes, 187 Apple interaction guides, 331 related layouts, 141 previous app captures, 19 restricted TV routes and seven TV remote equivalents. A related layout can guide spacing without establishing how a specific screen should look. A restricted route proves the boundary only. Review the revision shown for each capture. Repeats replace individual frames and retain the earlier versions for comparison.

The BRAVIA ran a separate synthetic Studio debug build over wireless ADB. The first launch capture was black before rendering settled. Subsequent remote key events moved focus on Home, opened Library, traversed the grid and went back to Home. The temporary package was uninstalled and the TV returned to sleep. Debug memory was about 333 MiB PSS. Only one graphics frame was reported, insufficient to evaluate cadence. This check exposed compounded safe margins. The subsequent change applies a single minimum inset in the logical TV canvas and keeps larger system insets. Flutter tests at 1× and 2× and another Studio capture pass verified the correction. Rechecking the correction on hardware and checking physical iPad rotation and accessibility remain open.

The TV revision passed 1,821 Flutter tests and the isolated release PWA check against the Linux sample service. Studio presets establish visual evidence at their configured size, not real-device performance, direct design approval or complete equivalence to the private Apple recordings.

### Turning pages

The Apple Books iPad Fade reference shows stationary text changing over a short interval. The reader uses a 210 ms crossfade. Reduced motion replaces the page immediately. Only the incoming spread is interactive or exposed to accessibility. A touch swipe competes with text selection before it starts. A long press or an active selection keeps control of the text. Mouse selection, keyboard turns and continuous scrolling remain separate. This implements the fade treatment, without simulating a paper curl.

On `d29e802cf0b7`, the Chromium motion check for **Page controls** exercises touch over selectable text. It cancels a pull, reverses another, turns slowly, then turns back. Reviewed the iPad landscape samples first, followed by Android landscape, small landscape, large landscape and web. The two intermediate screenshot times vary. Some captures skip the blend. Inspect the current page, the four samples and the original clip independently. Eleven non-TV widget layouts exercise reversal, pointer cancellation, a slow release, an active selection and a fast return. Additional checks cover desktop mouse selection, reduced motion and revisiting the chapter end during a fade.

The Studio workspace check passed, including comparison, replay and takeover. Linux WebKit exercised the phone layout on **Read and listen** and **From passage to note**. The isolated release PWA passed again against the sample service. The offline viewer resolved all 1,573 screen, case, journey and pull entries across the twelve sizes.

### Phone shelf edges

A full-size comparison with the kit showed a hard cutoff at the home indicator. On `4f64c5677f38`, Home and Library paint beneath the glass bar through the safe area. The buttons keep their inset and the keyboard still takes precedence. Compared the bottom edge against both the original and earlier build on the iPhone, smaller Android phone and landscape phone, then inspected the docked player and return. The phone WebKit check covered Home, Library, Browse the library and Read and listen. Three geometry tests check the end of the shelf and the bottom of the buttons separately.

The final local Flutter check passed 1,838 tests. The release PWA isolation check preceded the last phone shelf adjustment. The revised three phone comparisons passed the offline viewer replay check.

### Phone page appearance

On `04d27ef64261`, **Page display** opens over the current text. Compare the iPhone against the Apple Books Themes and Type recordings. The smaller portrait preset uses the same controls. Landscape puts the two groups side by side. WordPerch keeps its four actual paper choices and text size control. Page layout opens in place with a preview from the visible text when available. The deeper settings scroll independently. A drag on the handle dismisses the tray.

Checked the header during expansion, theme change, return, dismissal and reopening on each phone size in Chromium, and on the iPhone preset in Linux WebKit. The offline review includes 31 images per size with a separate interaction reference for Page layout. These are sampled frames with elapsed times, not cadence measurements. The browser checks preserve the chapter and text offset. Widget checks also cover cancelling a swipe on the mode control, font choice, custom spacing, 200% type, restoring defaults and returning to the book. The Flutter check passed 1,842 tests and both review host tests passed separately. Tablet, desktop, TV and Focus settings remain separate reviews.

### Phone contents and bookmarks

On `a71672e2337e`, **Contents** opens a sheet headed by the book and reading position. Compare the iPhone sheet, tab switch, empty state and dismissal against the Apple Books Contents recording. A short index starts partway up the page. Pull the list up to expand it, down to restore the smaller sheet and down again to dismiss. Long books and short screens start expanded. The selected chapter is shaded, while completion is a separate check. Rows use the existing title and reading time when available. WordPerch has no reliable page number for every reflowable chapter. The sheet keeps the two available destinations.

Chromium captured the iPhone first, then the smaller phone and landscape. Each private replay contains 26 images including the quiet return to the text and the tap that reveals the dock again. The Bookmarks step uses its own Apple interaction guide. Linux WebKit repeated both Contents and Display at iPhone size. To reproduce, include `--scenes chapters display --motion --journeys` and select the device. Optional guide filenames for the two deeper views are `Books-iPhone-indexMarks.png` and `Books-iPhone-displayLayout.png`.

The widget checks use a separate 122-chapter fixture. They exercise opening around chapter 83, preserving scroll through a tab switch, selecting a chapter, navigating by bookmark offset, disabling earlier-edition entries, large text, expanding, collapsing and dismissing. The Flutter check passed 1,849 tests. Two host tests passed separately. No hardware latency or owner acceptance is implied.

The release PWA build with Wasm and JavaScript fallback passed the isolated sample-service check against the local Rust server on Linux amd64. Progress readback and cross-account isolation passed. No installed service or device was changed.

### Phone Notebook

On `d4db59248d73`, compare **Notebook** with the original Recent Notes composition. Apple Music Library informed the glass actions beside the title. Apple Books Collections, from about 2.06 s in the iPhone recording, shows the menu opening from the options button with its labels appearing second. The optional local guide is `Books-iPhone-noteTools.png`. The Highlights example is an interaction reference. It depicts an empty list in one book, whereas WordPerch also searches across books.

**Organize notes** exercises the shared Flutter list, selection, Highlights, search and return. Try holding a note, then tap another. The check marks appear over the covers. The close button stays at the trailing edge. The list extends behind the glass with enough room to scroll the last entry above it. Compact changes the cover size and vertical spacing. The two longer journeys still cover reading a citation and revisiting a note.

Run the browser check with `--devices phone --scenes notes highlights --motion --journeys "Revisit a note" "From passage to note"` and a private output directory. Repeat with `small` and `landscape`. Chromium adds a separate touch replay after the eight live actions. This taps the menu and the surrounding page in the standard layout. The four positions in each direction use a controlled browser clock at 48, 112, 192 and 288 ms after each tap. They are labelled separately in the offline viewer. They establish shape, direction and label visibility only. Real-time frame readback sometimes skipped most of the opening. A first open on software rendering also showed uneven spacing without image capture. Keep device performance open.

Inspected iPhone first, then small phone and phone landscape in Chromium. Ran Notebook and Highlights on all three, plus the eight live actions, the menu replay and Revisit a note. Linux WebKit repeated Notebook and Highlights on iPhone size and both longer journeys also passed on that preset in each engine. Studio checked single-step, reload, completion and switching back to tablet. The full Flutter check passed 1,860 tests. After keeping the menu blur constant during expansion, 23 focused tests and analyzer checks passed. The Wasm release with JavaScript fallback passed the isolated Linux amd64 check against the sample Rust server, including progress readback and account isolation. No physical phone, installed reader or private account was involved.

### Opening a phone note and checking the source

**Open a note** selects **Review and trace a note**. The nine actions cover Practice, answer reveal, retry, switching back, opening the cited chapter, returning, filtering by a tag, clearing the filter and reopening the note. The offline comparison uses the earlier Studio screen because the kit has a list, but no dedicated note detail. Use the Apple Books reader guide at the passage step. Inspect the source visually even after the chapter and text offset match.

The first iPhone pass opened at the correct offset and clipped the top of the highlighted sentence. The continuous reader now brings a little preceding text into view for an explicit phone link. The reader keeps the linked character offset, reports no user scroll for the reveal and leaves paginated reading unchanged. The test fixture exercises several positions including a link beyond the first screen. The practice answer grows under a stable prompt. Splitting the heading from a following paragraph affects presentation only.

For a direct repeat, add `--scenes note --motion --journeys "Revisit a note"` to the browser check for each phone size. The gesture test also verifies cancellation between the note and practice tabs, the prompt's position after reveal, 200% type, the tag filter and a return to Recent Notes.

A return sample on `2323020db239` showed the book and note text blended at 57 ms. Phone links now use Flutter’s Cupertino page transition, with the opaque page moving off the note. Reduced motion bypasses it. The existing reader still handles Back, unfinished saves and the listening pull. This transition alone does not provide an interactive iOS edge swipe. Small phone labels, landscape actions and the distinction between clearing a search and closing it were revised after comparing the phone frames.

The full Flutter check passed 1,870 tests. The subsequent search and page transition changes passed targeted checks of 81 and 59 tests respectively. The fixture parity command passed all 276 selected vectors. The isolated Linux amd64 Wasm release and JavaScript fallback build passed the sample Rust service check after the passage placement fix, before the final search and transition adjustments.

On `0e462dcb1670`, inspected the note, the list and the nine actions in Chromium with CanvasKit at 402 × 874, then 360 × 800, then 874 × 402. Repeated at 402 × 874 on Linux WebKit. The source opened at the linked offset with the first highlighted line visible. The sampled return showed a clean moving edge between the pages. Revisit a note passed in each run. Play also completed on the small and landscape presets inside a 390 × 844 Studio window. The offline viewer decoded all 47 note and 52 list comparisons per phone size, including the Books guide beside the source. The private Studio bundle matched the local build. These are simulated checks. Physical cadence, assistive technology and owner approval remain open.

### Phone Ask and the book chooser

On `3a56c87f9bb9`, use **Ask** in the standard sample. The original Study screen determines the size and placement of the cover, question, field and navigation. The book is initially a suggestion. Selecting the cover or a book in the plus sheet attaches the title and its chapter limit. The general placeholder and visible model label deliberately distinguish that state from the kit's book-specific prompt. The waveform invokes existing dictation only when available. It does not grant a provider access to the microphone.

The first comparison showed two selected rows for one model, a crowded row of suggestions, and the landscape composer too wide and close to the navigation bar. A small single-account list now shows each model once. The book and model sheets use the same handle, close placement and motion. Recap and character shortcuts accompany the proposed book and only stage text in an empty draft. With a draft, the chooser continues to change books without replacing the writing. On landscape phones the composer is centered with the greeting when there is room.

**Prepare a question** checks six actions without sending a message. The separate **Ask about a book** journey reopens a cited conversation. The widget tests cover keyboard focus and selection, 200% type, a downward sheet dismissal and held, cancelled and completed history swipes. A landscape test with a 284-point keyboard exposed a 23-point overflow. The outer scaffold had consumed the keyboard inset before the workspace could hide its bottom bar. The mobile workspace now receives that signal without adding a second inset.

Run `--scenes ask picker models chats --motion --journeys "Ask about a book"` for each phone. Inspected the iPhone, small phone and phone landscape layouts separately in Chromium with CanvasKit. Rechecked landscape after changing the width. Linux WebKit repeated the iPhone preset. From passage to note also passed on the iPhone preset in Chromium. Only the opening composition has a direct Ask kit frame. Use the chooser, draft, models and history sequence to compare interactions. All 42 Ask frames per size decoded in the offline viewer. A first chooser capture jumped from 58 to 817 ms on the software renderer. A separate touch replay uses the test clock at 48, 112, 192 and 288 ms for opening and dismissal. This verifies intermediate geometry. Frame pacing on hardware remains open.

The Flutter check passed 1,887 tests. The isolated Linux amd64 release check initially found an obsolete cached server, then a missing browser dependency. The sealed check passed with the matching Rust source build and browser environment. It exercised the release PWA against a disposable library and verified progress readback and access boundaries. No household service was changed.

The Studio shell passed comparison, gallery, reload and resume, takeover, player inspection and the five phone tours. A separate 390 × 844 browser window completed Prepare a question on each phone preset with the same Flutter frame still mounted and Send available at the end. The private host matched the reviewed JavaScript and shell files.

### Phone Account and Settings

Build `4e75a44e3ef3` uses the Navigation kit's Account and Settings frames for the two levels of the phone menu. Compare the popover with Apple TV on iPhone, recording 15 (Account, 1.92–2.57 s) and recording 20 (Preferences, 4.78–5.42 s and 7.50–7.80 s). The first transition dismisses the compact menu as a sheet rises. The next slides a preference page into the sheet. Apple Music 28 (Settings) informed the fixed dismissal control and grouping. Apple Books 09 (Reading Settings) and 14 (Themes) informed the selection controls. Full preferences have no exact kit frame. The offline viewer labels earlier reader screens separately.

The kit shows Saved. The existing offline collection is device downloads, so this menu retains Recent Notes and Reading activity and uses a bell for Inbox. The sliders open Reading, Voice and Account. Sign out stays beside the current reader's name. The full Settings row opens one destination across its entire width. Settings groups by purpose even when a service is unavailable. Server permissions still determine whether Administration appears. Reading shows the pace used for remaining time, independently of the Focus player speed.

Use `--scenes profile quick settings readingPrefs accessibility --motion --journeys` with one phone preset per run. The original seven steps left the sample unchanged. The current 15-step tour is described below. For gestures, compare both a cancelled and a committed swipe inside Quick settings, from the Reading edge and down on the Settings header. Touch replay opens the menu and taps the scrim. Pointer drags under the browser clock show intermediate geometry. Widget checks cover touch cancellation, scroll restoration, 200% text and reduced motion. Compare sample timestamps before judging a transition. A software-rendered recording can skip intermediate frames.

Reviewed the 402 × 874 menu, then 360 × 800 and 874 × 402 in Chromium. Moving Inbox into the header kept the smaller phone's book title visible. The landscape menu opens beneath its trigger. The first recording of the shortcut slide jumped from 66 to 676 ms during software readback. A separate touch replay captured 48, 112, 192 and 288 ms in both directions on all three sizes. The viewer resolved 87 positions per size, including the opening menu repeated at the end. Linux WebKit repeated the iPhone tour. Studio restored the tour after reload. All 1,895 Flutter tests passed. The release web client passed the disposable Chromium and WebKit reader, preferences, notification cleanup and sign-out checks. These checks cover simulated layouts. Physical timing, owner approval and the remaining tablet, desktop and TV review are open.

### Phone X-Ray while listening

Build `1d41ab6f3e97` follows the Study kit's listening X-Ray screen. Compare the compact artwork, serif title, centered play control and three rows or landscape columns. The cover and accent come from the synthetic book. The kit's examples include objects and events. The current index supplies people and places. Preserve the server's reading limit and counts. The menu changes between page, chapter and book. Character detail borrows space from the artwork area and returns it to the list on Back.

Apple Music on iPhone, recording 18 (Queue, 1.55–1.98 s and 3.42–3.92 s), shows the artwork moving before the list fills in. Music moves it to the leading edge. WordPerch keeps it centered to match the kit. The first replay showed the departing tools menu and new entries over each other. The player now waits for the sheet to leave, moves the existing cover, then reveals the controls and list. Studio samples the longer two-part transition separately. The scope menu, character and player tools have no exact kit equivalent. The offline viewer identifies prior builds for these interactions.

Use `--scenes listenXray --motion --journeys` with one phone per run. Play changes scope, opens a person and returns through the player. The Chromium repeat also taps the menu and scrim and compares a short pull to a committed dismissal. The timed tap frames use 48, 112, 192 and 288 ms. One real-time small-phone sample jumped from 59 to 548 ms during readback. Keep the real and clock-controlled sequences separate. Neither qualifies hardware cadence.

Compared 402 × 874 against the kit first, then 360 × 800 and 874 × 402. The small phone keeps connections above the bottom inset at standard text size. In landscape the gradient now passes behind the controls. All 57 positions per phone decoded in the offline viewer. Linux WebKit repeated the iPhone tour. The Flutter check passed 1,899 tests including drag cancellation, 200% text, motion disabled and access limits.

Studio reload initially replayed More on the outgoing player before X-Ray had settled. Build `2e59d65c3740` changes the Studio driver only. It waits for the guide route to become current and finish opening. Repeated direct entry, step one, reload and Play to completion on each phone in a 390 × 844 Chromium window. The private host served the checked bundle. Physical gesture timing, the other display families and owner review are separate.

### Phone color, type and cover transitions

Use the Navigation and Study kit for the page layouts. In the iPhone captures compare Apple Music `06-Search/Categories.png` and `06-Search/Film.mp4` at 3.06–3.56 s for the title, account control and field as a tab changes. Compare Apple Books `30-Details/Film.mp4` at 2.58–3.00 s for the expanding result. The reader keeps the kit’s centered cover and persistent navigation. The reference illustrates continuity, not a target playback duration.

The five phone titles now share weight, optical sizing and alignment. At 402 × 874, the tops of the bright title pixels fall at y 69–70 across tabs. The corresponding kit titles start at 69. At the same width the Music Search title measures about 120 × 27 starting at (21, 71). Studio measures 114 × 28 at (21, 70). The remaining width difference matters when comparing browser and native builds.

- Native iOS and macOS request Flutter’s Cupertino system text face below 20 points and display face above or at 20. No Apple font files ship. Browser and other targets use bundled Inter. Passages use Newsreader. The optical size ranges are 14–32 and 6–72 respectively.
- The dark phone palette pairs white on black with raised surfaces at `#1C1C1F`, secondary text at `#A3A3AB` and a `#29ACFF` selection tint. The secondary label is lighter than the sampled Music gray for readability. Warm warnings and the reading focus retain separate colors. Check Paper, increased contrast, bold type and reduced transparency independently.
- From Library tap a visible jacket, then return. The jacket should travel back to its own slot. Look for duplicated covers, metadata crossing the artwork or tabs moving with the route. Check with motion disabled. From Search check the clear and back actions separately. Compact prompts keep the full accessible name.

Inspected 68 entry states at each size in order. Chromium release Studio with CanvasKit used synthetic books. Earlier frames stand in where the kit has no match. In particular, compare the kit’s playing Focus state separately from the paused controls, and the listening guide separately from the text X-Ray sheet.

| Preset | First pass JS SHA-256 prefix | Follow-up |
| --- | --- | --- |
| 402 × 874 | `bf1c1af10868` | Rechecked cover movement on `447ff2aed7c3`. Chromium and Linux WebKit repeated Home, Library, Details, Search, results, Highlights and Browse the library on `46c1f079218b`. |
| 360 × 800 | `447ff2aed7c3` | Repeated Search, results and Highlights on `46c1f079218b` after tuning compact field copy, size and color. |
| 874 × 402 | `46c1f079218b` | Checked the short title row, landscape controls, jacket and return with the bottom bar present. Some study and administration views still feel dense. |

For each size a separate Chromium touch replay sampled cover movement every 48 ms through 480 ms in both directions. The private viewer retains 96, 144, 192 and 288 ms on each leg, plus the start and settled frames. Verified both images decoded at all 18 positions per preset across the six stills and two transitions. These clock-controlled frames show geometry only. Native font rendering, physical touch timing, accessibility and owner review remain open. The full Flutter check passed 1,904 tests. Analysis and 80 targeted tests passed after the final hint style change.

The final Studio workspace check covered comparison, gallery, replay, takeover, restore, player and phone tours. The isolated reader check used the matching Rust build with stock Kavita. It passed account separation and the Chromium page turn and bookmark followed by WebKit resume and removal. An earlier cached server executable required an obsolete Kotlin launcher and failed before that run. No installed service, user account or data was used.

Keep the palette consistent before login, in the reader and on the Studio board. Sample the jacket once, with the color fading before the first shelf. Only opt into shared cover motion when the source is unambiguous. Home and Search can repeat one title. Reuse the same destination while details load and delay the metadata until the cover clears the title. Let content scroll under floating controls. Measure compact search copy in scaled em units and preserve the full label for accessibility.

### Phone settings and preference controls

The Navigation kit’s Settings image shows the Quick settings popover. Keep that as the reference for the shortcuts. Use the iPhone Apple Music captures for the full sheet and its detail pages. These are interaction and appearance guides. Keep the source material in the private reference library.

| Reference | What to compare in Studio |
| --- | --- |
| 28-Settings, Top and Options | Look for the title and icon at the leading edge, the close control at the trailing edge, lighter groups on the sheet and a header that stays in reach. |
| 29-Music, Top and Audio | Check the 16-point insets, rounded groups, roughly 60-point rows, quiet dividers, right-aligned values and switches. Long values can move below a label. |
| 30-Audio, Quality and Sound | Inspect the centered page title, back control, secondary labels and explanations outside groups. Words remain the primary cue for each category. |
| 30-Audio, Film at 5.29–5.96 s and 15.22–15.60 s | Scroll the list under the header. Push a second preference page. The circular back button should hold its position while both the page title and the options move. |

In **Account menu**, play **Explore settings**. Look at the change from the short menu to the taller sheet. Check Reading → Reading speed, Accessibility → Text size and Personalize. Use Back without selecting a value, then try a different text size manually. Reading and Accessibility share the same size and line spacing. Standard choices have a checkmark. Custom spacing keeps the fine adjustment. The tour does not write changes. A short swipe should settle back onto the same page. A long swipe from the screen edge returns to the parent and preserves the scroll offset. Drag the sheet heading down to close.

The sheet uses the phone palette with a second raised level for grouped rows. Text follows the reader’s type, contrast and appearance preferences. Switches use Flutter’s Cupertino control. The first pass moved the back button ten points vertically between two detail pages. A common sheet route corrected the endpoints. Frame comparison then showed the back button traveling with the page during the push. Both pages now share a single back button in flight. Check its center partway through the push and during a cancelled edge swipe, including the landscape safe area.

Reviewed Studio build `1497b6208465` with synthetic books. In order, the 402 × 874, 360 × 800 and 874 × 402 presets each passed seven entry checks and the 15 actions in Chromium with CanvasKit. Reviewed representative push, return, cancellation and dismissal frames. Linux WebKit also passed the 15 actions at 402 × 874. The private comparison index decoded 127 Account frames per phone preset, including the touch and interrupted gestures. Decoding checks availability only. The browser uses Inter. System font rendering, physical gesture timing, VoiceOver and owner acceptance remain open.

The full Flutter run passed 1,908 tests before the last change to keep Back stationary. Analysis, dependency checks and 52 focused tests passed after it. The release web reader built both Wasm and JavaScript. Isolated checks with the Rust server and stock Kavita covered account separation, Chromium page turn and bookmark, then WebKit resume and removal. No installed reader, household server or personal provider was used.

## Mobile settings and owner navigation

For #293 in the #294 review branch, start in **Account menu** and play **Explore settings**. Then switch to **Sample owner** and play **Review administration** on **Administration**. The two entry points exercise different roles. The Settings menu also links to Administration when the session has owner access.

| Check | Review target |
| --- | --- |
| Type and color | Compare iPhone Music 28-Settings Top and 29-Music Top with the sheet and full-page groups. Compare the text below a switch with 30-Audio Quality. Check wrapping at larger type. |
| Switches | The iPhone capture shows a wider and lower track than Flutter’s default Cupertino switch. The phone now draws a 64 × 28 track with a 37 × 24 thumb and keeps the whole row tappable. Try both tapping and dragging. |
| Navigation | Use the leading-edge swipe from Libraries to Administration and again to Settings. Press Back without selecting a new value in Expires or Offline copies. Check the selected value and the previous scroll position. |
| Forms | In Readers and devices, open Invite reader. The empty form keeps Create invitation disabled. Cancel or drag the sheet down. No progress indicator should run behind a form waiting for input. |
| Access | Refresh or return after the owner role is removed. The old overview must disappear. A standard reader cannot acquire the role by opening a Studio route. |

The private viewer pairs owner pages with earlier Studio captures. No matching owner pages exist in the Navigation or Study kit. Use the Music recordings for the interaction patterns, including 30-Audio at 15.22–15.60 s for nested navigation. A previous Studio image only shows what changed. It cannot establish visual acceptance.

The first phone comparison showed undersized secondary text, an older switch silhouette and a small close glyph. The updated phone uses a 21-point row label, 20-point section headings and 17.5-point help text before scaling. This first round used a scaled Cupertino switch. The next comparison below replaces that control. Web Studio uses bundled Inter. Native iOS uses system typography. Long values wrap beneath the label on a narrow phone. Two concise labels keep Chapter progress and Sign-in covers clear of the switch.

The invitation sheet initially showed an activity bar behind it while waiting for input. Busy state now starts only when submitting the invitation. The overview rechecks owner access on return. An isolated test cancels removal, revokes access and verifies that the overview no longer displays private content. Another opens an empty invitation on a 360-point phone, simulates a 360-point keyboard and verifies the action stays above it. The tests also cover the Settings entry point, two consecutive back swipes and all eleven owner pages at 200% text.

The Flutter check passed 1,912 tests before the last wording and icon changes. After those changes, analysis, dependency checks, the catalog check and 66 focused tests passed. Regenerating the pseudo-locale also synchronized its existing missing and stale labels. The release web build produced Wasm and JavaScript. With the isolated Rust server, Chromium desktop and Linux WebKit phone exercised owner navigation, permission changes, Home, offline storage and guest restrictions. The plugin checks used disposable fixtures and verified installation, archive rejection, title privacy, navigation and reload. The Studio shell check covered Play, pause, saved steps, replay, switching roles and the absence of the owner tour for a standard reader.

Studio build `5a596a4b610c` was reviewed in order at 402 × 874, 360 × 800 and 874 × 402. Each Chromium preset passed seven account and preference entries, eleven owner entries, the 15-step Settings tour, the 26-step Administration tour and the account touch checks. Linux WebKit also passed both tours at 402 × 874. The narrow portrait layout wrapped the speed below Reading. In landscape the header respected the side insets and the invitation sheet fit above the bottom inset. Reviewed the stills and samples of pushes, choices, cancellations and dismissals. The local index now includes the earlier owner detail captures needed for the left side. Both sides decoded at 127 Account and 132 Administration positions per preset. These are sampled CanvasKit frames, not a timing benchmark. Hardware keyboards, VoiceOver, physical swipe response and design approval remain open.

## Phone preference pages and switch interaction

For #293 on the #294 branch, use the standard sample reader and choose **Settings → Review preferences**. The kit's Settings reference covers Quick settings. There is no corresponding original kit screen for the ten destinations in this walkthrough. In the private viewer each destination uses its own earlier Studio capture. Those pairs show the effect of the changes. Timing between builds is independent.

| Reference | What to compare |
| --- | --- |
| iPhone Music 28-Settings Top and Options | The elevated account sheet, profile hierarchy and leading inset. Status text is subdued. Actions use blue. |
| iPhone Music 29-Music Top and 30-Audio Quality | The black canvas, type hierarchy, gray groups, switch ends and help text under the group. |
| iPhone TV 22-Settings Top and Middle | Short values stay on the right. Longer values can wrap under the label. Groups stay clear of the header and safe area. |
| Earlier Studio preferences | Inspect each destination and its return. In Privacy, history controls precede data export. Profile deletion has its own final group. In Your reading, the timeline uses synthetic daily totals and a sliding period selector. |

The first comparison revealed a distorted oval thumb and dense Material rows on secondary screens. Switches now have a pill thumb, a 44-point gesture target and one accessible row. A canceled drag used to commit at pointer release during development. The regression test reverses and cancels a drag in each text direction. Additional checks cover vertical scrolling, taps, disabled state and reduced motion. The shape is based on the reference still. Press and release are Flutter animations and still need physical comparison.

Build `d4bbb5f2a3fa` used Flutter web with CanvasKit. I reviewed 402 × 874, 360 × 800 and 874 × 402 in order. Chromium captured all 24 steps on each phone at 144, 208, 288 and 400 ms from the Studio command on the test clock. This produced 288 intermediate images and 72 settled states. The switch replay shows Bold text changing on release and returning to its original setting. The offline viewer decoded 122 Settings positions, 12 Accessibility positions and 127 Account menu positions for each size. Replays are samples and cannot establish display refresh performance.

The 360-point widget check opened and returned from 15 Settings entries at double text size with high contrast and motion disabled. Linux WebKit ran both standard reader tours at 402 × 874. The Wasm and JavaScript reader build passed the isolated Chromium and WebKit owner checks. No personal credentials or hardware were used. Deeper screens such as the export form, reading goals editor and library credential details still require independent visual review. Keep the design review open.

The final Flutter check passed analysis, dependency checks and 1,915 tests. The landscape archive test now scrolls back up from profile deletion to the book-specific controls. It verifies cancellation sends no deletion and confirms the selected book alone is forgotten. The Studio shell passed playback, reload, takeover, gallery and comparison checks.

## Phone Settings forms

This follow-up to #293 stays on the #294 review branch. Start with the standard reader and open **Settings → Review forms**. **Review preferences** remains available separately. Neither tour needs a real account. Reusing the sample for both tours could leave Settings scrolled down to About. Each tour now starts with a fresh reader at the top of the sheet.

| Private iPhone reference | Design decision and review boundary |
| --- | --- |
| Books 40-Preferences Account, Notifications and Goals | Center the title and keep the close control at the trailing edge of the root sheet. Keep the same charcoal surface through the next push. The sheet and its grouped rows use the measured dark colors `#1C1C1E` and `#2C2C2E`. |
| Music 27-Setup Notifications, 28-Settings Top and 30-Audio Quality | Distinguish an elevated sheet from a standalone page. Use a lighter row within each sheet, inset separators, quieter group headings and explanatory text outside the selection list. |
| Books 38-Goals Goals, Year and Film | Around 4.96–5.25 s the arc finishes over a numeric total. Around 5.44–6.10 s the number yields to the completion disc and check. Compare the annual summary after scrolling at 10.70–12.07 s. WordPerch preserves its existing 14-day activity history, yearly count and period metrics. A reader without a daily target sees time without a completion indicator. |
| Navigation and Study kit, earlier Studio captures | The kit covers Quick settings. For the deeper controls use the independent captures of the old Flutter forms. The Books clip guides the sequence of the goal animation. It does not establish the exact timing of the Flutter animation or provide a matching goal editor, export form or credential screen. |

The reader and Studio share the routes, controls and validation. The standard sample already has 18 minutes read and a 15-minute target. Only the sample responds to the synthetic goal update. The tour never enters a credential, creates a download or confirms deletion. The linked account replacement path remains covered by synthetic widget tests.

The first iteration let the keyboard push Save out of reach in landscape. At double text size the same happened to Cancel. Both controls now stay in the sheet header and keep their accessible names. A second iteration clipped the edge used to go back. The regression checks exercise canceled and completed swipes, including the landscape safe area. Keep all three phone presets in this review whenever changing route clipping.

The 360 × 800 pass showed part of the Ask history switch disappearing behind Download. The phone layout moves the ZIP explanation below its switches when space is short. In landscape the format and contents sit side by side, and the daily goal shares the available width with the last two weeks. Large type returns to one column. The export test loads the bundled typefaces, checks that all three switches are tappable and measures their separation from Download.

For Chromium motion samples, **Review preferences** records the route into Reading activity at 144, 208, 288 and 400 ms after the command. **Review forms** visits the same page with a second series at 350, 710, 945 and 1190 ms to show goal completion. Both wait for the check to settle. Other forms use the earlier four samples. Test-clock offsets describe the replay, not hardware latency. WebKit uses independent real-time samples. The viewer pairs old and new frames by step, so an earlier frame may represent a different instant.

The phone sample in the browser uses Inter and Newsreader. A browser preset cannot validate Apple's native fonts, physical input, on-device safe areas or system compositing. The finish-date wheel was exercised by a widget test. Real credential replacement and physical-device use remain outside this review.

The 402 × 874 iPhone and 360 × 800 small-phone captures use Studio build `df35d30cf172` in Chromium with CanvasKit. The smaller preset exposes all three switches above Download. The two Settings tours, totaling 45 steps, also ran on Linux WebKit at 402 × 874, including a separate direct-link check that tapped Play in the Studio shell and completed the 21-step tour. The reader build with Wasm and JavaScript fallback passed the isolated Chromium and WebKit owner smoke checks. The complete Flutter run passed 1,923 tests.

The landscape pass at 874 × 402 uses Studio build `3bc8e17b4c87`. Its final change softens the scroll edge behind the fixed export footer in the two-column layout. It leaves the portrait layout alone and adds space to scroll the final line clear. Increased contrast, reduced transparency and an open keyboard skip that fade. Static analysis, layer checks and 55 focused tests passed after this visual adjustment. The earlier incomplete landscape trace was excluded.

The combined private viewer decoded all 227 Settings positions per phone, including the 45 actions with four intermediate frames each, plus the opening and closing views. It also decoded all 12 Accessibility positions per phone and 125, 127 and 127 Account menu positions respectively. The full Flutter suite, device presets and image decoding do not establish physical-device acceptance.

## Phone notifications and feedback

For #293 on the #294 branch, choose the standard reader in **Settings → Review preferences**. At step 13 open Notifications, at step 18 check Inbox and at step 29 inspect Feedback. The walkthrough marks only the synthetic messages as read. It leaves the feedback form empty. Outside playback, try pulling down to refresh, changing an alert destination, editing a message and canceling Discard. In the shared reader, Send really does send the message to the administrator. Use Studio with sample text for design review.

| Private source | What to inspect |
| --- | --- |
| iPhone Music 27-Setup Notifications and Books 40-Preferences Notifications | Sheet elevation, space around the Back button, subdued help, switch proportions and the connection between device alerts and the inbox. Keep the four delivery destinations selectable. A switch fits the separate option to silence alerts while reading. |
| iPhone Music 30-Audio Film, 15.13–15.73 s | As Audio Quality opens, Back holds its position while the page moves. Compare the push from Notifications into New books. The first Flutter replay let the outgoing title slide behind Back. The new title fade follows the route animation, including a canceled swipe. |
| Earlier Studio, Navigation and Study kit | The kit covers Quick settings. It has no exact screens for delivery, the inbox state change or messaging the administrator. The local comparisons use previous Studio captures. The new transitions into Inbox, marking read, returning to alerts, changing the message type and leaving Feedback use an intermediate build for comparison. No Apple artwork or account information is bundled with Studio. |

Phone lists for reading activity, voice and Ask, notifications, Inbox, account data and forgetting a book use pull to refresh. The title stays pinned and the edge blurs as content moves under it. Increased contrast and reduced transparency keep the background solid. Accessible navigation retains the explicit refresh button. The missing-volume preference is under Library and server on phones.

A landscape test found that the fixed header's overlap flag stayed false even with rows sliding beneath it. The header now uses its scroll offset as well. The return test checks the title position and the list offset after visiting Inbox. A separate replay found Studio could still target controls in an inactive layer of a stack. The driver now follows only the displayed child. The unread action disappears without shifting the messages or showing a protected reply early.

The feedback form keeps the original book identifier for a report, provides a choice of Idea or Problem for general feedback, disables empty or duplicate sends and asks before discarding text. The phone checks simulate keyboard insets and exercise the cancellation and discard paths.

Studio build `00f0c707de65` ran 32 preference and 21 form steps in Chromium with CanvasKit on the 402 × 874, 360 × 800 and 874 × 402 phone presets. Each step has four intermediate samples, for 636 frames across those presets. Both sides of the private viewer decoded all 267 Settings positions and the standalone Inbox per preset. Visual review focused on the new screens, the scroll edge, pull to refresh, the nested title transition and the return path. Decoding establishes coverage only. Linux WebKit also replayed both tours at 402 × 874. The Flutter check passed 1,934 tests. The reader web build passed the isolated Chromium and WebKit owner checks. Physical input, VoiceOver, system type and compositing on an iPhone remain unverified.

## iPhone reading and listening

Review the 402 × 874 phone first. Start **Read and listen** from Home. Open the reading controls, expand Page and switch to Listen. Minimize during playback, change to Home, scroll until the tabs collapse and reopen the player. Use **Focus reading** to check the paused state, pace change and first word. Compare **Read a chapter** for Back and **From passage to note** for the saved selection on return.

| Private reference | What to check |
| --- | --- |
| Navigation and Study kit, phone reader and Focus | Night paper, even line spacing, centered title, space above the controls, chapter track and playing word. The synthetic book includes a saved highlight. The RSVP pivot stays colored. |
| iPhone Books, 03-Open, 8.40–8.97 s and 13.98–14.50 s, plus 09-ReadingSettings Controls | Follow the cover and the transition into type. Check the column and Display preview against the same passage. Opening the WordPerch chapter still uses a page transition. The kit has no exact expanded mode control. |
| iPhone Music, 24-Live, 6.22–7.15 s and 8.51–9.20 s, and 25-Center, 3.91–4.87 s | Pull, release, reopen, then scroll between the two-tier and compact players. Compare the kit's phone mini, compact bar, pull, collapse and expand frames. The kit plays a different title from the featured book. The walkthrough exercises the same title. |

The phone uses Newsreader for Focus when no typeface is saved. A stored choice still wins. Page and Focus share an expanding control. The labels arrive after the bar has room for them. Changing mode keeps playback paused. Canceling a horizontal drag restores the selection. The type preview and the chapter share the same font, spacing and palette.

When the mini player already opens the featured title, the phone omits duplicate playback buttons. Home links the cover and title to Details. Other books retain their own actions. During the first replay, scrolling moved the cover into its title and changing tabs exposed two sets of titles and navigation. The cover now scales from its lower edge. Selecting a tab from Details switches directly. Back retains the cover transition.

Build `0ae71ef95fd0` uses synthetic data. Chromium with CanvasKit covered eight direct entries, 12 variants and all seven journeys at 402 × 874. The private PhoneReading folder holds 267 images including 190 intermediate samples. Both sides of 310 review positions decoded in the standalone and combined viewers. The private Tab-return comparison shows the Details to Home switch at 81 ms beside the earlier overlapping labels. Linux WebKit replayed Read and listen, Read a chapter and Focus reading, plus the controls and mode entries. The shared Flutter check passed 1,937 tests. The separate release reader web build passed the isolated Chromium and WebKit owner checks.

The moving jacket still passes in front of the same cover in Details when minimizing. The kit shows a different title behind it. The early expansion samples also show a smaller cover than in the kit. Browser samples record elapsed time and cannot establish equal phase, smoothness or physical touch response. Retain these as review items with actual iPhone input, font rendering, VoiceOver and the other presets.

## iPhone player motion

For #289 and #291 in the #294 review, open **Read and listen** at 402 × 874. Watch the jacket when minimizing over Details, opening the compact player on Home and closing playback. In **Listen**, drag the cover down a third of the screen and reverse direction before release. Repeat and release while holding still, then swipe up from the mini player. Playback should stay paused in this exercise.

| Private source | Comparison |
| --- | --- |
| Navigation and Study, phone pull 25/50/75, collapse 25/50/75, mini, expand 25/50/75/100 | Compare jacket size and position within the moving surface and when the title and transport become legible. The phases in the kit and the browser clock are independent. |
| iPhone Music, 24-Live, 6.22–7.15 s and 8.51–9.20 s, 25-Center, 3.91–4.87 s | Follow the release into the small player and the reverse movement. Music has square art. The WordPerch kit sets portrait jacket geometry. |
| Earlier Studio and the first timed pass | The first replay showed a cover jumping up on release. At 96 ms into reopening, the controls still sat below the screen. The background could also gain a duplicate Resume button while the mini player was leaving. |

The portrait phone uses the release position and a shared curve for the cover and the sheet. The same listening session moves immediately, while the backdrop retains the mini player's layout through expansion. Closing a session without minimizing slides the sheet away. Reduce Motion skips the transition.

Run the Studio browser review with `--devices phone --scenes listen --motion --journeys "Read and listen"`. In the private PhonePlayer review, Listen adds six Chromium touch sequences with four clock samples each. They cover reversing, system cancellation, release, tap to expand, tap to minimize and swipe up. The driver checks the actual pull distance, the resting surface, reading offset and paused state. The walkthrough also has elapsed-time samples, which can vary with browser load.

Studio `2424177c3905` ran Read and listen in Chromium and Linux WebKit with CanvasKit. The first Chromium walkthrough under load missed five intermediate samples. The repeat captured 125 images including 96 intermediate samples. The 24 clocked gesture frames matched byte for byte across runs. Both sides of 144 positions decoded in each offline viewer. The 360 × 800 Android preset separately passed the six gesture checks. The first assertion excluded a real 26 percent pull on that preset. The check now allows a quarter to two fifths of the viewport, above the 21 percent commit threshold. The full Flutter check passed 1,939 tests. The separate release web reader passed the isolated Chromium and WebKit checks.

The 96 ms expansion comparison now shows the controls with the jacket. The kit has a slightly larger jacket early in the transition. The synthetic title can still be visible twice as the sheet moves over Home or Details. The walkthrough uses Details behind the held pulls and the kit uses Home. No exact cancel sequence exists in the kit. Leave these differences, physical smoothness and real touch response open for review.

## iPhone Home to playback and return

Start with **Read from Home** in the 402 × 874 standard phone scene. The 16 stops follow one book from Home through Details and Notes, a chapter, the mode control and Listen. Start playback, minimize, switch to Home, scroll, reopen, reverse a pull, pause and return. Compare the first visible shelf immediately before reopening and after closing. The Resume action can return without moving the books. **Explore the book** in Book details adds an 11-stop path through author, series, a note and its source, then back to the same panel and chapters.

| Private reference | Check on the phone |
| --- | --- |
| Navigation and Study kit, Home, Details, reader, playing, mini and compact | Check title baselines, jacket proportions, glyph strokes and when the dock gives way to the tabs. The synthetic book has a synopsis, a highlighted passage and an available listening session. |
| iPhone Books 03-Open, 8.44–8.97 s | Follow the selected cover into Details and the reading column. Toggle the controls without moving the chapter heading or the Back target. |
| iPhone TV 05-Details, 2.45–2.97 s | Compare the sheet edge and handle. Switch Notes and Details with a tap and a drag, open the passage, go back and pull down to dismiss. |
| iPhone Music 25-Center, 1.53–2.00 s, 3.93–4.87 s and around 6.45 s | Compare playing, minimizing and browsing. Reopen the compact player and reverse a pull. Verify the settled player still has the same passage and playback state. |

The first pass moved the first shelf about 70 logical pixels when the main action returned. The new scroll anchor holds that row steady. The two sheet segments previously showed overlapping text during a switch. The settled reader controls also moved the title and Back target down nine logical pixels. Both header states now center at 92 on this preset. The regression check waits for the transition to finish.

Studio build `b2b8e35be71d` ran on Chromium with CanvasKit across Home, Library, Details, reader, controls and Listen. Linux WebKit replayed both new journeys and Read a chapter. A sample during expansion can include the outgoing dock. Check the settled state separately from the recorded motion. Chromium also replayed the Studio Play control, reloaded at the final stop and completed the second tour. The private PhoneBooks viewer resolved both columns of 307 positions across 33 entries. The separate 36-second recording shows the first tour at normal speed.

The Flutter check passed 1,946 tests before the last header correction. The final focused run passed 99 tests and analysis passed. The release web reader passed the isolated Chromium and WebKit checks. These are browser and widget results. The kit and the walkthrough use different books and backgrounds during some pulls. Web typography, glass, touch response and frame pacing still need human review. Keep physical iPhone qualification and the other displays open.

## iPhone search, author and series

At 402 × 874, enter **Mae** in Search. The author should lead, with both titles below. Choose Books, return to Top results, open the author and select the series heading. The active jacket should match Home when that book is in progress. The series recommendation takes precedence when supplied by the server. Try a short swipe from the leading edge and reverse it, then swipe all the way back. The previous query and shelf should survive.

Compare the private Books phone recordings 35-Author at 3.60–4.58 s and 36-Series at 7.71–9.30 s and 11.21–13.90 s. The author leads with the catalogue grouped into shelves. The series centers the current book and layers nearby volumes behind it. The two-book sample only has one adjacent jacket. WordPerch retains its reading position and ownership labels and links each title to its details. An unavailable image falls back to type or a category glyph.

The earlier Studio recording showed two problems. Author picked the first unfinished book in catalogue order even when Home featured the second one. The first motion sample also showed the book sheet through Author and Series. Studio now uses the current session’s Home order when available and pushes an opaque page with an interactive back gesture. Reduce Motion uses an immediate change. A filtered author shelf retains its link to the complete series.

Studio build `12a18c79db71` passed both phone tours in Chromium and Linux WebKit with CanvasKit. The private PhoneDiscovery viewer resolved both columns of 137 positions for Home, Details, Search, results, Author and Series. Compare the earlier and settled search frames separately. One jacket was still loading in the early Chromium capture. A delayed capture confirmed both books. A cold entry can still show the background colour arriving after the titles. Review that timing, especially on device.

The full Flutter check passed 1,950 tests, including the 65-book filter, ambiguous names, exact title, two unfinished volumes and interrupted and completed edge swipes. The browser pass also checked long titles, missing art, 200 percent type and reduced motion at this size. The separate web reader passed isolated Chromium and WebKit checks before the final change to keep series links during filtering. These checks do not qualify physical input or another display.

### Page, X-Ray and Focus on the 402 × 874 phone

In Studio choose **Page controls → Read with X-Ray** and press Play. The 18 steps start and end in the same chapter. Watch the More menu open from its button, check Mara under Chapter and Book, then return to the page. Switch to Focus and change the pace in both directions. Opening X-Ray again should keep the word paused. Only Play starts the stream. Pause and return to Page. The line containing the last word should be visible with context above it. This changes the viewport only. The saved offset remains the word the reader paused on.

Compare the original phone Page and playing Focus frames with the corresponding steps. The private Apple Books 04-Contents recording at 1.65–4.32 s shows how the menu opens at its source. WordPerch puts that source at the top to match the reading kit. The X-Ray sheet borrows the chapter sheet’s header and scope selector. The listening X-Ray composition applies to the audio player only. Compare Page and Focus lookups with earlier Studio captures and identify them as such.

Try dragging down on More, dismissing the index from its handle, and using Back from a character. The last action should return to the same scope. At 200 percent text size, the paused heading moves above the word and the pace control stays below it. Repeat with Reduce Motion and solid surfaces. A warm author or series transition should have the jacket lighting on its first visible frame. A previously unseen cover still has to load.

The first pass, Studio build `44418f1be231`, covered 14 scenes and 214 positions in the private PhonePassage viewer. The recording exposed a dark frame on entry to Focus. Build `055b11eb611c` brings in the word at full contrast. In the second recording, check the switch around 19.65 s, the first moving words at 28.19 s and the return to Page at 33.30 s. These times refer to the private Read with X-Ray recording, including its startup.

### Fixed pages on the 402 × 874 phone

Choose PDF, Comic or Scan and play **Inspect original pages**. Each run advances to page two, zooms, returns to the first page, hides the controls and brings them back. Watch the page edges when hiding and showing the tools. The paper should stay still. Drag across the page strip to preview a number and release to turn. A cancelled touch should leave the current page unchanged. Try both reading directions. Thumbnails reuse recently loaded pages within a memory limit. Other positions show numbers and incur no extra fetches.

Use the private Apple Books iPhone 41-PDF Controls and 42b-Comic Comic captures for the toolbar groups, page count and strip. The scan uses the PDF as a related reference. There is no exact fixed-page composition in the original kit. WordPerch retains its existing controls, including previous and next page buttons. The normal-speed comic recording shows the controls leaving at 9.75 s and returning at 11.54 s.

Studio build `055b11eb611c` passed both new tours in Chromium and Linux WebKit with CanvasKit. The private PhoneFormats viewer decoded both columns at 171 positions across Page controls, Focus and the three fixed formats. Review used the settled states, intermediate samples and normal-speed recordings. Samples taken during compilation missed parts of short transitions, so the viewer uses a separate Chromium capture after compilation. Decoding checks file coverage only.

The Flutter check passed 1,956 tests. The isolated web reader passed its Chromium and WebKit checks against the sample server. The page strip tests cover the memory bound, release, cancellation, arrow keys and right-to-left order. Physical input, iPhone WebKit compositing and assistive technology remain unverified. Continue at 402 × 874 with Ask, study and Notebook.

### Passage questions on the 402 × 874 phone

Open Explain selection in Studio and play **Keep a question open**. Inspect the quotation in the answer, write a follow-up, expand, shrink and minimize. Reopen the draft, use the original selection to start a linked note, save and return to the same reading position. Outside the tour, try cancelling a pull, tapping the book with an unsent question and opening Ask from the reader controls.

The direct visual reference is the private kit’s Ask screen. Study describes continuity between the passage and the thread. Apple Music iPhone 11-Description About and 18-Queue Queue informed the sheet controls and separation of content from tools. Neither shows a passage conversation. The comparison uses the preceding reader for the thread, quotation, note and draft, and the kit reader for returning to the page. Review the book limit, model label, visible reader controls and the distinction between a quotation and a selection with a known range.

When the reader removes the book before sending a first question, both thread creation and the first prompt omit the book and passage. Restoring the book before sending restores the selection. Removing context does not delete earlier messages. A supplied quotation can be inspected. A label alone remains text. Only a selection tied to a verified range offers Add note.

Studio build `b3331cb32f45` completed the twelve-step tour in Chromium and Linux WebKit with CanvasKit, and the Chromium Studio shell restored the completed tour after reload. The private PhoneQuestion and aggregate viewers each decoded both columns at 109 positions across nine scenes. The private folder also includes normal and slow playback, the cancelled pull and the reduced-motion alternative. Simulated Chromium touch input returned an interrupted drag to the sheet and recovered a follow-up by tapping Open after a full expansion, contraction and minimize. The page and offset matched.

The Flutter check passed 1,962 tests including simulated keyboard insets, selection retention, context removal and cancelled drawer gestures. The packaged reader on an isolated sample server passed Chromium and WebKit checks, including typing before and after opening chat history on the phone. The reader retains its own dark chrome. At double text size the chapter number can wrap onto another line. Check the brief overlap of text layers moving into and out of the editor in the Notebook pass. This is a simulated review. Native keyboards, assistive technology on hardware, physical motion performance and live voice remain unqualified.

### Study and character connections on the 402 × 874 phone

In **Ask about a book**, play **Recap and test yourself**. Choose this chapter, follow the second moment to the highlighted line and return. Miss the first question, check its source, finish the round and use Done. The original moment, the incorrect choice and the correct one should all survive their respective trips to the book. The sample is source-only. Its prepared material, answers and reading positions belong to the synthetic Studio session.

In **Character**, play **Follow a connection**. Follow Mara to Jory, go back to Mara, then reopen Jory and read their exchange. A shared passage count means the two names appear in the same passages. It makes no claim about a family tie or motive. The reader verifies the book, anchor, text and range before painting a temporary highlight. Returning to a review uses its existing identifiers and rechecks access.

For manual review, swipe the story both ways, try a short pull and cancel a longer one. Compare Brief, Story and Detailed with the chapter text. Open Timeline, change the character perspective in setup and try the question count in Quick quiz before grading. Check a larger text size and reduced motion. Long passages and large controls should scroll. The verdict should come into view when there is too little room below the choices.

The private Study kit describes the pacing, quiz and connection tasks. It has no exact composition for a graded answer or a shared passage. Compare with earlier Studio frames and the kit's reading page. The iPhone Books references are 04-Contents Chapters and Highlights for grouping, 30-Details Book for the jacket and 38-Goals Goals for the progress treatment. They are related visual references. A matching screen in the Apple apps was not available for these study interactions.

Studio build `c99b7df3f664` completed the sixteen-step study tour and four-step character tour in Chromium and Linux WebKit using CanvasKit. Both restored their completed state after a Chromium shell reload. The private PhoneStudy and aggregate viewers each decoded both columns at 111 positions across nine scenes. Normal-speed playback, a slow study recording, before and after comparisons and drag captures are stored separately. In the study recording the second moment opens at about 9.3 seconds, the wrong answer grades at 14.4 seconds and the review appears at 26.5 seconds. The timings are from a simulated browser session.

Review found an overlapping loading message on citation entry, a cancelled swipe advancing the story and a verdict below the fold at double text size. Recheck the page slide, the unchanged moment after cancellation and the verdict scrolling into view. Short extracts can truncate with larger text. Read passage opens the cited text. Chromium touch simulation also covered the ends of the story, the character filter, Timeline and the ten-question menu. The Flutter check passed 1,967 tests. The packaged web reader passed its isolated Chromium and WebKit checks. Real voice, physical iPhone motion, keyboard and assistive technology remain unverified. Continue on the same phone with Notebook, including the editor transition.

### Writing and revision on the 402 × 874 phone

In **Edit a note**, play **Edit and revisit a note**. The ten steps revise the body, undo, redo, save, compare versions, open and cancel a restore, return to the note, check the exact cited passage and go back. To restore a revision for real in the sample, choose Restore instead of Cancel. Reopen the editor and compare the body and tags. Reloading a link to a tour step reconstructs the synthetic session. It does not save a personal draft in the link.

For a direct check, select several paragraphs in the editor, replace them, undo and redo, then close and choose Keep writing. Change a flashcard question and make sure undo preserves the answer. Check the same controls at twice the normal text size with a simulated keyboard. Reverse a swipe out of history, then complete it. On a saved note, Explain and Practice stay alongside Note. While writing, only the format choices stay above the text. Check the passage question route separately by playing **Keep a question open** and compare the selected words and draft before and after the editor slides away.

The Study kit supplies Notebook and Page. The iPhone Books 04-Contents Highlights and 21-Selection Text captures guide the controls and passage treatment. They do not specify a note editor or version history. Compare those with the earlier Studio frames. The writing sheet now covers the text behind it throughout entry and dismissal. The AppFlowy field follows the phone's text scale. A return to a placement uses the existing citation check against the actual chapter. A mismatch must never paint a guessed range.

Studio build `9210c31f845c` replayed eight scenes including the ten writing steps in Chromium and Linux WebKit with CanvasKit. Both the private PhoneWriting viewer and the combined viewer decoded both columns at 217 positions. Inspect the normal and slow recordings separately. A direct Chromium pass replaced a multi-paragraph selection, undid and redid the change, kept the draft and saved. A separate touch replay reversed and completed the edge swipe from history. The walkthrough waits for the annotation field and its route, including after reloading a saved link. The packaged reader passed the isolated two-browser handoff, conflict and session checks before the final Studio timing and large-label padding adjustments. Keyboard events, insets, touch and reduced motion were simulated. Physical iPhone input, VoiceOver and native animation timing remain unqualified.

### Passage voice on the 402 × 874 phone

In Studio, open **Voice preview** and play **Talk about the crossing**. Check text-only answers, interruption, restoring spoken answers, a simulated question, drafting and sending a follow-up, then returning to the same passage. The cover, chapter and scope stay in view. A short downward pull can be reversed. A completed dismissal ends the session. The Studio adapter uses silent audio and marks simulated speech explicitly. No microphone or provider is involved.

The study kit has no exact passage voice frame. Compare the opening and transcript against the previous panel, the return against the reader frame, and the sheet motion against the Apple Music iPhone queue sequence 18. Studio build `fc06eb6faf63` replayed seven steps in Chromium and Linux WebKit with CanvasKit. Each run includes 28 motion samples. The private PhoneVoice review also includes a normal and slow recording, direct touch and keyboard input, a cancelled and completed pull, reduced motion, light, paper, opaque high contrast and double text size. Verify the stopped label, turn order and the same chapter after closing. Audio, hardware microphone permission, live interruptions, VoiceOver and device timing require separate qualification.

### Account access and recovery on the 402 × 874 phone

Use **Environment** to compare an empty library, no shared library, unavailable server with retry, offline library with books, and a restricted reader. The first two can check again without a new login. A failed request has a separate recovery action. Studio credentials are synthetic. The sign-in sample can demonstrate rejection, changing method, removing an invitation and returning from owner sign-in. It cannot authenticate anyone. Sample owner is a separate disposable environment. Administration remains gated by the server response. Choose Account or Quick settings directly in these samples to check that the expected menu opens.

The original kit has an account menu but no exact enrollment or failure screens. Compare directory spacing to Music iPhone 05-Library and TV iPhone 16-Library. Use the earlier Studio frames for access, owner and failure states. Build `df184d2726da` replayed the phone account and administration tours, including a cancelled invitation and navigation through all ten owner areas. Chromium captured 204 intermediate samples across 51 actions. Linux WebKit captured 164 across 41 actions. Additional timed touch gestures ran only in Chromium.

On `5d26aab93120`, the sign-in links and the owner Back button measured at least 44 logical pixels in both browsers. Check that removing the invitation clears its field while retaining the chosen sign-in method. The double-size title stays on a single line in Administration. Flutter tests covered recovery after books appear, invitation removal above the keyboard and account restrictions. All 1,978 tests passed. The separately packaged reader passed the two-browser loopback sign-in, handoff, conflict, recovery and sign-out checks. No account, provider, device or household data was changed.

### 402 × 874 review decision

Start with **Home → Read from Home**. Keep the same title in view through Details, Chapter 1 and Listen. The first entry into Listen is paused. After Play, minimize, scroll until the dock contracts, reopen, reverse a short pull, pause and close. The first visible shelf frame should show Continue listening for the same book. Changing the mode of one book must leave another book's actions alone.

| Private evidence | Scope | Limits |
| --- | --- | --- |
| Phone402, `5d26aab93120` | 68 Chromium scenes, 13 environment cases, all seven standard journeys with 48 stops, three held pulls and a cancelled pull. Both images decoded for all 341 comparison positions. | 11 direct entries have named kit comparisons, 16 have Apple interaction guides, 35 have earlier Studio views and six use a related kit layout. A guide can illustrate one control without specifying the full composition. |
| PhoneReturn, `ee5012043ea6` | The 16-step Home route, normal and reduced-motion recordings, a cancelled player dismissal and 62 timed samples. The earlier reduced-motion recording showed Resume and a duplicate listening action before the saved mode loaded. Both replays now show the right first action. | The first book opening yielded two samples. Use the recording for continuity. Neither sampling nor browser capture measures native frame pacing. |
| Combined phone viewer | 133 selectable entries with both columns available at 1,700 positions across the recorded builds. Each follow-up keeps its own build stamp. | 402 positions use kit frames, 23 use kit motion guides and 243 use Apple captures. The rest use related layouts, earlier Studio, Home or a preceding step. Counts describe available comparisons, not approvals. |

The visual review keeps one prominent cover on Home and Details, the compact reading bar and the book-linked voice sheet. Studio reserves system insets without drawing a pretend status bar. The synthetic library has different jackets and fewer categories than the private kit. Book information and chapter access move some content below the fold. The author and series layouts, short listening menus, interactive study answers and account recovery are adaptations. They still need design review. No physical iPhone timing, screen reader, device keyboard or real audio qualification is implied. Keep this phone open until the whole journey has been reviewed. Give the 360 × 800 phone a separate pass afterward.

### iPhone navigation and chapter scrubbing

On the 402 × 874 iPhone, compare **Read from Home** and **Read and listen** with the Navigation kit. In the Music recordings, check 04-Navigation, 05-Bar around 3.35–4.28 s, 24-Live around 6.12–7.15 s and 8.53–9.20 s, and the compact and restored views in 25-Center. The jacket proportions and transport spacing come from the WordPerch kit.

- The 362-point bar follows the 20-point side margins. A drag previews the nearest tab, with a small stretch and lift. Cancelling returns to the original tab. Reduce Motion keeps the preview without the stretch. Studio retains the simulated 34-point bottom inset even though the kit draws its bar closer to the bottom.
- During playback the 48-point mini player settles between two 48-point controls. Only the active destination uses the selection tint. The chapter label stays legible. The outgoing navigation and skip glyph shrink and fade as complete shapes. The first attempt clipped their text and symbols during restoration.
- On the full player, the play symbol has more visual weight, the portrait cover grows from its paused size and the time readouts use tabular figures. Dragging the chapter track previews time. Cancelling leaves the playback position alone. Releasing seeks once, keeping the prior playback state. The mock speaker test counts requests while dragging and releasing.
- The automated upward swipe now decelerates before release. The first repeatable stop exposed a partially clipped title after the main action reappeared. The final tour keeps the title visible and Continue Reading in place through that change. Manual shelf scrolling still uses the reader's own physics.

The private PhoneDock viewer compares the original kit, Apple guides and earlier Studio views. The immediate baseline was `ecb277e86508`. The restored dock on `1910442c41aa` showed the clipped controls. On `8758c19f43be` the phone review covers 68 scene entries, 13 environment cases and all 48 stops in seven standard journeys. Chromium touch replay also covered a cancelled and a committed tab drag, a cancelled and a committed seek, contraction, restoration and interrupted player gestures. The final change on `4c93f8814033` only adjusted the scripted swipe. Both Chromium and Linux WebKit repeated the 16-step Home journey. Chromium repeated the 18-step listening journey. The viewer decoded both columns at 357 positions. These include earlier Studio screens and related layouts where no direct kit counterpart exists. Normal and reduced-motion recordings are private.

The full Flutter check passed 2,035 tests before the last animation adjustment. Analysis and 71 focused tests passed after it. The script-only adjustment passed analysis and browser replay. These runs used synthetic books and simulated speech. Browser timing, physical input, VoiceOver and headset playback need separate device checks. Search results, author and series views and the study tools still need design judgment on the phone. Keep #289 open.

#### Portrait listening menus

Compare the iPhone Music 31-Options recording at 1.75–2.13 s with the More reveal. Compare Books 34-Timer at 5.22 s and 11.73 s with playback speed and the checked timer list. The existing five narration speeds stay directly selectable. At large text sizes they become rows. Voice and chapter selection keep a scrolling sheet.

The first build placed the speed menu across part of Play and opened a second layer over the closing actions. On `90019d8ee355` each short menu opens eight points above its control. The timer replaces the contents of More and has a back arrow. The active timer button stays on the centerline as the speed label changes. Tapping the dimmed player dismisses the menu without forwarding the tap.

On that build, Chromium and Linux WebKit selected 1.5×, entered and backed out of the timer, set 15 minutes, checked the selection and turned the timer off. The chapter offset stayed at zero and narration stayed paused. The private PhoneDock viewer uses `--follow-up Framing --follow-up Choices`. Select Listen and compare the touch samples with the corresponding Music and Books captures. Both columns loaded at 436 positions across the recorded builds. Chromium captured four intermediate samples for each of five short menu actions. The captures illustrate control placement. They do not establish identical frame timing.

The 16-step Home journey completed in Chromium and Linux WebKit on the menu build. The full Flutter check passed all 2,037 tests. Two host and gallery checks also passed. Keep the 402 × 874 review open for Search results, the author and series screens and study tools.

#### iPhone discovery and return

Run **Search → Find a book by author** on the 402 × 874 iPhone with the standard sample. In the private PhoneDock viewer use `--follow-up Framing --follow-up Choices --follow-up Discovery`. Compare the resting search field with Navigation and the selected book with Details. The remaining frames use interaction references. Music 07-Results at 1.65–2.03 s shows the title folding away and the trailing close control. Books 35-Author at 3.75–4.32 s and 36-Series at 8.18–8.71 s and 11.61–14.06 s show the incoming page, scrolling header and book stack.

The baseline `90019d8ee355` repeated a jacket for the author and the first title. The new row uses up to three distinct matching books. Result counts remain in the accessible filter labels. On this phone the query stays aligned with the left edge as the field narrows. Clear keeps the field active. Closing returns to the previous destination.

The first replay showed two docks and several jackets crossing the screen together. Build `56e2c7f24f76` kept the tabs still and tied the returning jacket to its own shelf. Opening a collection from the book information sheet still lost navigation. Build `62fe49822bfa` carries the dock through that sheet too. A long author name can use the wider heading below the toolbar. The current read takes precedence in the series header. Another suggested volume stays available in the list.

On `62fe49822bfa` the 11 discovery steps, 11 book steps and 16 Home steps passed in Chromium and Linux WebKit. WebKit also replayed discovery with Reduce Motion. Chromium returned to byte-identical results after changing the filter and after visiting the author, series and book. An independent touch replay checked reversing and completing the left-edge swipe. The Flutter check passed 2,041 tests, including the two entry points, a 65-book catalogue, a retained filter, and scroll restoration at double text size. The two host and gallery tests passed.

The private viewer loaded both images at 544 positions across builds. Search accounts for 55 positions, including 42 transition samples. The focus animation yielded only two timed samples under load. Inspect the separate six-frame touch sequence for the field and trailing close button. Use the 402 × 874 recording for continuity. These are simulated displays with synthetic jackets. Keyboard animation on iOS, physical interaction and frame pacing remain unqualified. Keep this phone open for study interactions and owner review.

#### iPhone recap and quiz

For #292 and #294 choose **Ask about a book → Recap and test yourself** on the 402 × 874 iPhone. Use the standard synthetic library. Include `--follow-up Studying` after Discovery in the private PhoneDock viewer. Start with the Study kit’s reading and study guidance, then compare the jacket, passage controls and result with Books iPhone 30-Details Book, 04-Contents Highlights and 38-Goals Goals. These references inform hierarchy, grouping and progress. The interactive quiz and recap have no exact Apple counterpart.

On `62fe49822bfa` the heading repeated the reading scope, the story began with two labels for the book and Quiz me sat between the player and its source. The portrait reader now keeps the jacket and title at the top. The scope remains beside the model control. Check that the passage under the recap has the same inset as the quote explaining a missed answer. The controls stay centered through the three sample moments. Longer passages and enlarged text can still push controls down the scroll view.

The recording on `d558a7b1a32a` exposed a fade across the whole quiz when advancing. On `9f01cd8fc357` compare the second question at 66, 132, 259 and 401 ms after input. The question and choices appear under a stationary title. The meter advances one segment. Check the transition into the result ring, then press Done. A separate touch pass covers a cancelled drag, a forward swipe and a reverse swipe. A committed swipe brings in text from the opposite edge. Reduce Motion skips the travel.

Chromium recorded 64 timed samples across 16 steps and another 16 samples across the four connection steps. The second moment matched byte for byte after visiting its passage and after the quiz. The graded question also matched after reading its source. Linux WebKit ran the 16 steps with standard and reduced motion. The Flutter check passed 2,043 tests. The offline viewer decoded both sides at 646 positions across builds. The 27-second silent recording and the private comparisons are for design review. Physical iPhone input, speech and performance remain unverified. Keep the review on this phone through the passage, Ask and Notebook handoff.

#### iPhone passage and note

For #292 and #294, choose **Explain selection → Keep a question open** on the standard 402 × 874 iPhone. Add `--follow-up Passage` after Studying in the private PhoneDock viewer. Compare Page, Ask and Notebook with the Study kit. Books iPhone 21-Selection Text shows the selection treatment. Music iPhone 11-Description About and 18-Queue Queue guide the header, contrast and pull gesture. The combined Ask sheet and editor are WordPerch adaptations. The kit and Apple captures have no exact screen for this handoff.

The earlier sheet hid the selected text below an unrelated highlight. The book now moves with the sheet to uncover a lower selection while reading progress stays fixed. Check the original text against the quote in Ask and in the editor. Use the title to inspect the source or the pencil to write directly. A cited answer alone has no editing action. With a draft in progress, Close parks the question for later.

Also test a partial scroll before opening Ask. On the first revision the passage shifted 70 points when the note saved. Refreshing marks now keeps the measured lines if only highlights changed. The regression checks the rendered text bounds before opening, after cancelling a pull, under a simulated keyboard inset, after Save and after minimizing. It covers scrolling with AppFlowy and paging with the accessible text field. A separate layout check places the selection after an illustration.

On `5f4cc8947897`, Chromium recorded 192 timed samples across 49 steps from eight entries. In the 12-step passage sequence, the draft matched byte for byte after reducing the full-screen view, restoring the minimized question and saving the linked note. The minimized and final reader frames also matched. A separate touch pass selected a single word inside an older highlight and a word farther down the page. The cancelled pull restored the open sheet exactly. A completed pull left the page and an Open button. The synthetic explanation stays fixed even when you select a different word.

Linux WebKit played the 12 steps with standard and reduced motion. All 2,047 Flutter tests passed. Both images decoded at 892 positions in the combined private viewer, including the earlier writing step from `5d26aab93120`. Check the 21-second recording for the sheet expansion. Its first timed sample only arrived at 196 ms. A separate Notebook return exposed placeholder jackets at 70 ms. The next build addresses this. These checks use simulated displays. Physical iPhone input, VoiceOver and frame pacing remain open.

#### iPhone Notebook covers

Choose **Notebook → Organize notes**. At step six, compare the first visible covers after leaving Highlights with the five covers on Recent Notes. On `e26d20c1ce48`, all five were present at 69, 131, 264 and 397 ms. The first sample on the earlier build showed five gray placeholders. Notebook now uses the same image widget as the library. It can show a previously displayed jacket from the same session and book while the request resolves. Missing or unreadable covers retain the title treatment. The widget test verifies the first frame after remount, a different book and a different reader using the same book ID. The existing session limit and eviction rules still apply.

Append `--follow-up Jackets` to the private comparison command. The 892 positions across builds decoded on both sides. Chromium recorded 296 timed frames across 76 steps from eight entries, including **Read from Home** and **Keep a question open**. All 13 settled passage screens matched the previous build. A separate touch replay captured eight phases each of expand, reduce, minimize and restore. Inspect the sheet corners and the position of the quote during the pull. The restored draft matched the first image. Linux WebKit played **Organize notes** and **Keep a question open**. The analyzer and dependency checks passed. The full command stopped after 2,046 passing tests. Both remaining Ask tests and the jacket test passed in a focused run.

#### iPhone voice and return

Use **Voice preview → Talk about the crossing** to check a seven-step silent conversation. Compare the controls, cover and pull gesture with the Apple Music iPhone queue recording 18. Compare the quote and reading position with the Study kit’s Ask and Page views. Voice is a WordPerch adaptation without a direct kit match.

For the handoff from reading, open **Explain selection**, type a follow-up and leave it unsent. Tap **Selected passage → Talk**. Check the quote under the jacket. Tap the microphone and tap the same spot to interrupt. Repeat and let the sample finish. Try a partial pull, reverse it and release, then dismiss the sheet. The original question, quote and draft should be in the same place. Minimize and reopen Ask to check again.

Only a valid selection with a voice account can offer this shortcut. Opening the selection starts no conversation. On Talk the reader checks the source again and uses the selected start offset with the existing book and chapter. The excerpt identifies the reading location. The server still determines which nearby passages are eligible. The separate voice session clears on dismissal. The text draft stays in Ask. Studio uses fixed replies and never opens a microphone.

On `f3e678e75d98` the draft screenshot matched byte for byte before voice, after dismissal and after minimizing and reopening in each of Chromium and Linux WebKit. Chromium also reversed a drag and returned to the four-turn transcript. Linux WebKit closed with the button and replayed the seven steps with standard and reduced motion. The first outgoing frame at 67 ms retained the composer. The regression checks that audio shuts down before the outgoing view disappears.

The full Flutter run passed 2,050 tests before the final dismissal and text-size adjustments. The analyzer, dependency checks and 44 targeted tests passed after those changes. On `2f5d4069351a` check the sample title, chapter number, excerpt and privacy message at double text size. The larger layout gives the excerpt more lines and keeps the microphone notice below the controls. Longer text can still truncate. Use the source sheet for the full selection.

Append `--follow-up Voice` after Jackets in the private PhoneDock viewer. Both columns loaded at 928 positions across builds. In the latest run, Chromium captured 76 timed frames across 19 steps, and all 22 standard-size stills matched the earlier handoff build. Other checks covered the larger source menu, Paper, opaque high contrast, reduced motion and a restricted reader. The 17-second recording shows the handoff build.

The captures use synthetic speech and samples. Hardware voice, physical iPhone input, VoiceOver and device performance remain unverified.

#### iPhone sign-in and search return

On build `3d8f65e91d23`, open **Sign in** at 402 × 874. The kit has no sign-in frame. Music iPhone 27-Setup informed the grouped fields and primary button. Compare the previous Studio in Dark and Paper and at double text size. The covers now fade into the selected background, and at double size the form takes priority over decorative artwork. Sign-in keeps the host and inputs in place while checking credentials. Owner sign-in clears the reader inputs before opening. Cancelling the untouched recovery flow keeps the original route alive so the interactive edge swipe can finish.

**Recover sign-in** uses an empty request against the synthetic client. It switches to a key, adds and removes an invitation, switches back, inspects the owner form and returns. Chromium and Linux WebKit captured 28 intermediate samples each. An initial Chromium capture still had both routes mounted at the owner check. The replay now waits for the departing form to leave. A second Chromium run passed on the same build. The WebKit shell played all seven steps. The separate Chromium touch recording shows reversal and completion of the left-edge swipe. Dark, Paper, opaque high contrast and double size were inspected separately. The review used no real credentials, server commands or accounts.

On an earlier build, **Read and listen** returned to a blank jacket after switching to Home from Details. A loaded cover took part in the opening animation, but tab navigation removed Details without a reverse animation. The source for that title is now rebuilt when the route is removed. The regression test primes the jacket first. Compare the first and last appearance of Search results, steps 4 and 18. Each browser returned pixel-identical results within that engine. Chromium captured 64 transition samples and WebKit captured 68 for the 18-step journey. Chromium captured only two frames each for the first Library and Details transitions. Capture timings do not measure device frame rates.

Append `--follow-up Return` after Voice in the private PhoneDock comparison. Both columns decoded at 960 positions across builds. Analysis, dependency boundaries and 2,053 Flutter tests passed. Keep visual acceptance open for a continuous review of this phone, especially transitions between reading, study and listening. Physical input, VoiceOver, real audio and hardware performance remain separate.

#### iPhone chapter continuity

For #289, #291, #292 and #294, choose **Home → Study one chapter** on the 402 × 874 iPhone. Open the standard sample with no personal credentials. Follow the river passage into Ask, Talk, X-Ray, Focus, Listen and a linked note. This is a continuous session. The original tours still let you start at individual screens.

Compare the jacket, transport and dock with the Navigation kit. The Study kit supplies the page and reading controls. Books iPhone 33-Player at 8.40–9.23 s shows the player coming up over the current page. Music iPhone 24-Live at 6.12–7.15 s and 8.53–9.20 s shows the live collapse and expansion. The source apps use different proportions. No single reference includes a question carried from a page into a listening session. For those stops, inspect the labeled earlier Studio frames and the selected text itself.

| Steps | What to watch |
| --- | --- |
| 1–9 | The sample chapter estimate comes from the text. Compare the quote and unsent follow-up before and after the simulated voice conversation. |
| 10–19 | Follow Mara in X-Ray. Switch to paused Focus and back. The page returns to the same chapter and offset. The outgoing text clears before the first word appears. |
| 20–28 | Listen opens paused. The new question control appears once the player covers the old one. Start playback, minimize over Details, scroll Home, reopen the compact player and reverse the drag. |
| 29–36 | Opening the question pauses narration. Check the original quote, save a linked note, compare the unsent draft and dismiss it. Look for Continue listening on the same shelf. |

Previously docking the player disposed the only copy of the unsent question. The active player now keeps a minimized question in memory for the same reader, connection and book. Opening it does not resend the question. Changing books or accounts, losing access or ending the session discards it. The original text must still match before a note or voice action can use the selection. Studio voice, replies and narration remain simulated.

The private PhoneJourney viewer combines the initial `e1831b31792a` pass with `--follow-up Continuity` on `a080289a2996`. An interrupted capture was resumed in batches. Together the two builds cover 68 entry screens, 13 environment cases, the seven standard journeys, held pulls, cancellation and the new chapter walkthrough. Both images decoded at 1,995 positions. The 479 kit comparisons, 30 kit motion guides and 324 Apple comparisons have distinct captions. The remaining positions use earlier Studio frames or preceding steps. Decoding measures availability only.

I reviewed the entry screens, the seven standard journeys and the 36 chapter stops with 142 transition samples. The first book opening returned two samples. A separate replay captured 104 frames at fixed intervals for eight actions. The first pass showed Open twice during the rise and a fading line behind the Focus word. On the follow-up the incoming control waits for the outgoing control to leave, and the two text layers fade in sequence. Play in the Linux WebKit shell completed the chapter. Chromium also repeated it with nine simulated touch inputs among the scripted actions. A separate Linux WebKit recording covered reduced motion. The Flutter check passed 2,058 tests, including session boundaries and the paused return.

#### iPhone book opening and return

Stay on the 402 × 874 iPhone for #289, #290, #291 and #294. Use Studio `886e6b3a2107` with the standard synthetic sample. Start at Home after a reload. Then do these checks with the tour stopped before running **Study one chapter**.

| Interaction | Compare with | What changed |
| --- | --- | --- |
| Open the featured jacket, go back, then open the first jacket on Continue Reading | Navigation Home and Details. Books iPhone 30-Details around 2.29 s and TV iPhone 04-Show around 2.15 s | The library holds a typeset cover until the first decoded frame. The page opens from the selected jacket. Title, actions and background move with it. A visible jacket supplies the first backdrop from the same session. The tabs hold their position. |
| Start a short back swipe, reverse it, then complete a second swipe | Same book opening, played back in reverse | Interactive progress follows the finger. Cancel leaves Details usable. Completing it restores the original shelf. Unmatched covers use a dissolve and reduced motion skips the flight. |
| Minimize Listen, scroll down and then back up | Navigation Mini and Compact Bar. Music iPhone 05-Bar around 3.35 s and 25-Center | The compact transport is 236 points wide with 8 points to either button. Both buttons retain 48-point targets. The dock picks up the cover colors. Solid material and increased contrast skip the color filter. |
| Choose Selected passage, then Add note, Save and return to the draft | Study selection and Notebook. Books iPhone 21-Selection and 22-Actions | The editor rises from the measured top of the source sheet. Check the quote and unsent draft after saving. The Apple captures cover selection and the action menu. The transition into the full editor is a WordPerch adaptation. |

The first review showed a jacket alone above empty space. The next showed an interim title in place of a cached image, a delayed response to the back swipe and clipped header tools. Real-time playback also exposed a second decode before the shelf backdrop appeared. Checked the corrections with clocked Chromium frames, simulated touch, ordinary-speed Chromium and Linux WebKit recordings, and a reduced-motion WebKit pass. The WebKit Studio shell completed all 36 steps.

The release CanvasKit Studio review used smaller batches after an interrupted run. The final set contains 663 captures from one build, covering 68 entry screens, 13 environment cases, seven standard journeys and the Home, Details, Search and chapter sequences. The 455 transition samples include 142 from the continuous chapter. The Flutter check passed 2,063 tests before the final backdrop and glass adjustment. Analysis, dependency boundaries and 81 targeted tests passed after it.

Open the private PhoneJourney viewer with `--follow-up Continuity --follow-up Arrival`. All 709 positions in this index loaded both sides. I reviewed the paired contact sheets and enlarged the changing areas. There are 243 kit comparisons, 14 kit guides and 137 Apple comparisons. The rest use earlier Studio captures, other sample states or adjacent steps. The prior 1,995-position index remains available as `Continuity.html` because the viewer keeps a motion sequence only with the matching still build.

Keep the phone open for the remaining visual differences. In particular, compare the shelf clearance at larger type, the long title wrapping, and the compact controls against pale artwork. Library only shows the available categories. The two X-Ray layouts need separate references for Page and Listen. Browser samples cannot establish physical cadence, VoiceOver or keyboard behavior. The installed reader and real accounts were untouched.

#### iPhone titles and reading controls

On the 402 × 874 phone in Studio `7f5583f0b644`, choose **Home** and try the long sample title, then double the type size. Open the jacket and return. The title gets the full column when it wraps and the sample now takes four lines at standard size. The first review left a word alone on line five. Home summarizes long titles at larger sizes so Resume and Continue Reading stay above the tabs. Details keeps the whole title in the scroll view, which can put Resume below the fold. Notes and its count move as a unit beside or below Chapters. Check the abbreviated title and the full title with VoiceOver on hardware.

- Compare the Navigation kit's mini player and compact bar with the two Home states during **Study one chapter**. A separate white-cover stress test checked the contrast of both players and the selected icon. The white tiles are test inputs only.
- For Page, use Books iPhone 04-Contents, Index as a guide for the selector. The app's Page, Chapter and Book choices retain a 44-point touch area around a 32-point rail at standard size. Tap near the top of Book, then drag back to Page. For Listen, use the Navigation kit's X-Ray frame and check the player, scope menu, detail, canceled pull and dismissal. The Books index illustrates the controls. It has no direct equivalent for the character lookup.
- Keep the reading controls open for the next comparison with Books iPhone 09-ReadingSettings, Style and the Customize Theme guide. The quick Display panel sits higher above the bottom edge. Page layout still has a leading title and the bottom action can sit partly below the first viewport.

Chromium and Linux WebKit completed all 36 chapter steps and the six Home and Details comparisons, including long titles at double size. The full Flutter check passed 2,066 tests. Add `--follow-up Type` after Arrival in the private viewer. The new batch contains 101 stills and 292 transition samples. I surveyed the paired sheets and enlarged the changed screens. Both sides loaded at all 708 positions across builds. The prior review is saved as `Arrival.html`. These are browser simulations with synthetic covers. Physical input, frame pacing and assistive technology still need separate review.

#### iPhone page display and layout

In 402 × 874 Studio `578b38af275f`, open **Page display → Adjust the page** on the standard sample. Press **Play**. At step 3 compare the typefaces, then at 6 check the new leading. Watch the visible passage at step 10 as the lower controls scroll. **Done** at step 12 returns directly to the chapter. The final step reopens Display. Back or pulling down on Page layout returns to the quick controls. Both keep the changes.

| Private guide | What to compare |
| --- | --- |
| Navigation and Study, phone reader | Preserve the same passage, highlight, font and type size when returning to the book. The kit has no dedicated Page layout frame. |
| Books iPhone 09-ReadingSettings, Style, 5.58–6.18 s | Watch the page dim and the inset panel rise. The 8-point bottom margin belongs outside the glass. WordPerch has four paper tones, a text-size slider and Scroll or Pages. |
| Books iPhone 14-Themes, Customize, 17.05–17.77 s | A second sheet rises from below. At rest the top edge is at 62 points and the 44-point buttons begin at 78. The sample reflects the chosen paper. Back replaces Cancel since changes apply immediately. |
| Books iPhone 15-Type, Top, Lower and Fonts, 4.78–7.04 s and 8.45–9.62 s | The sample stays above the scrolling options. Expand the typefaces in place. WordPerch retains presets and a Custom slider for each spacing control. The Books sliders are a related interaction guide. |

The first comparison exposed a pale Back arrow on Sepia, white size controls over Paper, a clipped Custom choice at double text size and an animated layout error with Reduce Motion. Check the solid and contrast variants for complete sample lines. The preview uses the reader's paragraph formatter and can show a drop cap where the source has one. A short visible sample may have no paragraph break.

Chromium checked the same chapter and offset through 13 steps, including the selected font and spacing before and after reset. Linux WebKit completed the Studio Play sequence. The private viewer adds `--follow-up Display` after Type. The new batch has 14 stills and 52 timed samples. Both sides loaded at 746 positions across builds. I inspected the sequences and separate Chromium views at standard and double scale, Paper, solid, high contrast and reduced motion. The full Flutter run passed 2,068 tests before the last accessibility and tour adjustments. Analysis, the dependency check, seven targeted Flutter tests and two host checks passed afterward. Browser recordings do not establish physical frame timing, touch feel or VoiceOver behavior.

#### iPhone cover color and playback

Use **Home → Read from Home** in dark appearance with the glass material on the 402 × 874 iPhone. The same Flutter backdrop appears in the reader and Studio. It samples a small copy of the jacket once per cached image. A deep color anchors the controls and a second color lights the opposite edge of the blurred artwork. Pale jackets stay muted. The light under a monochrome cover stays neutral.

| Private reference | Review in Studio |
| --- | --- |
| Navigation and Study, phone Home, Details, Listen and Playing | Check the jacket edges, text contrast and falloff. The original jackets differ from the synthetic sample. Look for the same warm and cool sides as the book opens. The player carries the color down behind the controls. |
| Music iPhone 24-Live, 2.5–5 s | Stop the tour after step 9 and let narration run. The background should move slowly while the title and transport stay still. Step 15 freezes it. |
| Music iPhone 24-Live, 6.12–7.15 s and 8.53–9.20 s, and 25-Center | Follow the dismissal at step 10, reopen at 13 and reverse the pull at 14. The jacket remains the focal point. Music uses a square sleeve. The portrait jacket, light placement and 26-second cycle are WordPerch choices. |

The original blur turned blue and gold into olive. The first correction missed Listen because the reader uses its own dark theme. Direct entry also reversed the two colors at some image sizes. The revised palette favors a deeper anchor when two colors have similar coverage. In the chapter itself, the timeline and expanding mode controls fade into the chosen paper. Check Sepia and Paper for black bands. Focus still goes black during playback.

Chromium Studio `e263da3275ee` covered Home, Details, Page controls, Page display and Listen, including the menu and gesture sequences. I checked the standard jacket, three Continue Reading covers and a white test image. The 402 × 874 review also covered all four paper tones with controls hidden, open and expanded. Opening the mode picker kept the chapter and offset.

After changing the ticker visibility check to the current Flutter API, Chromium Studio `8cd00754cd34` repeated the 16-step **Read from Home** and 36-step **Study one chapter** paths and Listen gestures. Both builds produced identical starting screenshots for Home and Listen. In Chromium on the first build and Linux WebKit on the second, the leftmost 24 × 535 pixels changed over roughly four seconds of narration. They stayed identical across two paused samples and during the same interval with Reduce Motion. The private comparison adds `--follow-up Lustre --follow-up FinalColor` after Display. Both images decoded at 940 positions across builds, including 317 with the second build on the right.

The Linux WebKit Studio Play walkthrough completed all 36 steps on the second build after two earlier capture processes were interrupted. The Flutter check passed analysis, layer rules and 2,074 tests. Both Studio host tests passed. The local recording follows Home, Play, minimize, reopen and pause with simulated narration. The comparisons establish placement, palette and motion states in Studio. Frame pacing, power use and display color on an actual iPhone remain open.

#### iPhone Book Details and Mini Player

Choose **Book details → Explore the book** in Dark with glass on the 402 × 874 iPhone. Use the original Navigation and Study kit for placement and the private iPhone Music captures for the way the light changes. Studio uses synthetic jackets. The comparison checks the direction and depth of the tint across covers with different palettes.

| Reference | What to look for |
| --- | --- |
| Navigation and Study, phone Details. Music 10-Detail, Detail and Tracks, 3.5–9.5 s | Step 1 scrolls from the jacket to the chapter list. Light from the cover softens into a darker version of the same color behind the synopsis, chapters and series. Scrolling content should blur behind the top controls without a black line at the safe area. |
| Music 10-Detail, 13.5–14.5 s | Step 2 returns to the jacket. The colors should move back into place with the cover. Reduce Motion removes the difference in travel and the tour moves directly to the destination. |
| Navigation Mini, Expand and Listen. Music 24-Live, 6.12–7.15 s and 8.53–9.20 s | Step 12 opens Listen paused. Step 13 returns to Details with the Mini Player. Pull the player up slowly and reverse. The jacket should grow above the title, with the player covering the tabs. Release halfway to open Listen without starting narration or changing position. |

The first scroll test exposed a sharp edge below the safe area and a title drawn over unblurred text. The first player pull from Details exposed tabs painted over the transport. Home painted the player last and hid that problem. The shared portrait dock now paints the player above the tabs on Details and collection pages.

Studio `a18c9ae380a2` covered four jackets in Linux WebKit and seven Chromium variants including missing art, long titles, double type, Paper, solid controls, contrast and reduced motion. After the dock correction, Studio `f602b09cda89` completed the 13-step book tour in Chromium and Linux WebKit. Chromium also repeated the 16-step Home and 36-step chapter tours, the Listen gestures and a separate 43-frame touch sequence that started on Details. Reversing a lift, cancelling it and reopening kept the paused position.

The private viewer adds `--follow-up BookGlow`. The first capture missed intermediate scroll positions, so both directions use the same build at 160, 240, 304 and 384 ms on the test clock. These times describe sample positions only. Both images decoded at 953 positions across revisions, including 67 on Book Details. Visual review focused on the changed transitions. Recheck scroll smoothness, thumb reach and glass contrast on an actual phone before approval.

#### iPhone author, series and book color

Use **Search → Find a book by author** at 402 × 874 in Dark. The Navigation and Study kit supplies Search and Details. The author and series layouts use Apple Books interaction references. The sample has two ebooks. The 65-book filter test now has a companion visual tour with a 58-book author.

| Reference | What to compare |
| --- | --- |
| Books 35-Author, 3.75–4.32 s and 7.5–8.5 s | Step 5 opens the author with a centered heading. Compare the quiet cover tint, current book, series shelf and the Back control. |
| Books 36-Series, 8.18–8.71 s and 11.61–14.06 s | Step 6 opens the stack. Both volumes clear the tabs at default type. The progress row identifies the current book. When a separate unread title is suggested it retains its Up next label. |
| Navigation Details and Music 10-Detail, 3.5–9.5 s and 13.5–14.5 s | Compare steps 7 and 9. The first opens the featured jacket. The second lifts the earlier volume from its own row. The chapter list takes the color of the selected cover. Scroll in either direction and check the toolbar against both bright and dark artwork. |
| Music 07-Results, 1.65–2.03 s | Steps 10–13 return through the same series and author to the query. Clear leaves the field active. Also try entering Search after visiting Library. The inactive grid should never supply a second moving jacket. |

The starting review of `f602b09cda89` included 68 entry views and 13 cases. The original Series lost its background abruptly below the featured book and the current row extended behind the dock. On `6630e025401b` the series list shared the Details light. A slow drag exposed a hard edge across the jacket. The collection toolbar also counted the top inset twice. On `6151bbcfa9d7` the frosted edge tapered correctly, but a shorter synopsis could leave Resume visible behind the compact title. The title now gains contrast as it appears. A tap on the title used to reach an obscured action. The toolbar now blocks those taps.

Studio `a48df85043eb` passed the 13-step Search tour in Chromium and Linux WebKit. Chromium also completed the 13-step Details tour. Both engines scrolled Details with two jackets and checked Author and Series. Chromium repeated a tap on the compact title with the synopsis underneath. The information sheet stayed closed. The full Flutter check passed 2,080 tests.

The private phone viewer uses `--follow-up ShelfReturn --follow-up JacketLight` after BookGlow. Both sides loaded at 1,006 positions across builds. The final build contributed 127 paired positions, reviewed in contact sheets with larger comparisons for cover motion, toolbar blur and chapter contrast. The two scroll directions include frames at 160, 240, 304 and 384 ms on a controlled clock. Capture timing does not establish device frame rate. A physical iPhone check and owner approval are outstanding.

#### iPhone tab bar and large catalogue

On the 402 × 874 **Book details** page, watch the area beside and below the glass, including when the mini player is visible. Compare Navigation Details and Music 10-Detail at 3.5–9.5 s and 13.5–14.5 s. In the previous build the tab bar had a separate full-width gradient that reached 98% opacity. Removing it exposed chapter labels below the tabs. The phone now fades only the scrolling foreground on Details, Author and Series. The cover tint continues to the bottom of the page. Home, Library and Search show the actual shelf behind the glass. Empty shelves and missing artwork use the same neutral surface from top to bottom. The high-contrast page uses charcoal with solid controls.

Use **Author → Large library → Explore a large catalogue**. The sample author has 58 titles in six series and standalone books. Books 35-Author and 36-Series supply the interaction references for the shelves and cover stack. The kit has no exact frame for this catalogue.

| Steps | Check |
| --- | --- |
| 1–2 | Filter to The North Line. Jacket widths stay stable. Open all six volumes. Two are finished. |
| 3–6 | Compare the amber light on the current title with the cool tint on the next one. Only the active volume has a blue caption. Up next stays explicit. |
| 7–9 | Open the information sheet for the unread title to see pace, longest chapter and X-Ray guidance. Return to Chapters. Scroll to see the selected fourth volume centered in the strip. |
| 10–12 | Back returns to the same scrolled volume and then the filtered author. Clear restores all shelves. Also scroll down and try the toolbar search shortcut. |

The private viewer adds `--follow-up ClearTabs --follow-up BookEdge` after JacketLight. Both sides loaded at 1,169 positions. I reviewed the 547 positions from these two builds in paired contact sheets, then checked the bottom edge, scrolled chapters, jacket changes and mini player at larger sizes. Home, Ask, Notebook and the chapter journey use `285d5187313d`. The tighter fade in `a76c339b2ac2` includes the 13-step Details and Search tours and 12-step large catalogue tour in Chromium. Linux WebKit completed the catalogue tour through Play. The two Details scroll directions include controlled samples at 160, 240, 304 and 384 ms. Those samples show placement and cannot establish device frame rate.

In the dark sample, the left margin on The River Gate measured `#132b2c` both beside the chapters and below the controls. The earlier bottom edge measured `#000101`. The browser check now compares those areas and verifies that the two new jackets retain opposite warm and cool tints. The full Flutter check passed 2,082 tests. After the high-contrast adjustment, analysis and 17 focused tests passed. Studio `bdaba88b1938` reproduced all eight dark entry screens byte for byte. Additional Chromium captures cover missing artwork, long titles, paper, contrast, solid controls, double type on Details and Author, reduced motion and empty Home. These are simulated CanvasKit views. Physical iPhone performance, owner approval and the remaining display reviews are separate.

### 360 × 800 portrait phone

The Android phone preset follows the iPhone review sequence with its own insets and available width. Use **Read from Home** with the standard sample. Compare the same book on both portrait phones. Keep the shelves visible under the tab bar and check that the cover tint moves offscreen with the book. At double text size, the two lines of progress and both actions should remain visible. Try the long title separately. Titles beyond five lines can still ellipsize.

| Review | Decision and evidence |
| --- | --- |
| Discovery | The Navigation kit supplies the Home, Library and Search compositions. Its Android phone view with audio active and the shelf scrolled supplies the collapsed player. Compare active search against the Music results guide. The same editor contracts on focus and keeps the query across an author visit. Books on an author shelf show volume and year. |
| Reading | Check chapter entry with motion on and off. On a slow open the book title should already occupy its final position while the chapter number loads. The previous recording showed a black wait with an isolated spinner. The Books chapter, display and selection images are interaction guides. |
| Ask and study | Compare the passage title, Ask, Mentions and Save touch targets, then open the same character from Listen. Both routes use the cited passage and connections. Choose a wrong answer, follow the citation and return. The narrow layout formerly clipped Next question. Short answers now fit, longer ones scroll to feedback, and large text keeps the verdict first. |
| Access and review | Use the same synthetic sign-in, restricted capabilities, owner and recovery cases. No new credentials, library operations or live voice are involved. Switching between the portrait presets and reloading restores a walkthrough step. The gallery opens a supported screen for other sizes. |

The private Phone360 viewer keeps the original build stamps. Chromium with CanvasKit captured 68 screens, 13 cases, 48 stops in seven journeys, three held player pulls and one cancellation on `c10f2ca0f16f`. Follow-up `dc47943c02bc` covers the scrolling tint and quiz, `3761197401c2` covers the chapter opening and `8df55dd65609` replays Home and listening X-Ray on both portrait sizes. Normal and reduced-motion recordings on the opening build include the interrupted pull. The Search exercise used Chromium and Linux WebKit on both sizes. The isolated packaged reader passed both browser checks before the last listening X-Ray layout change.

Both images decoded at 1,679 positions across 133 entries, including 1,214 motion samples. Of the 68 entry screens, 11 have a direct kit frame, 16 use an Apple interaction guide and 41 compare with earlier Studio. The Apple captures are iPhone references for this adaptation. Review included screen pairs, journey contact sheets and selected frame sequences. The counters measure available evidence. Individual animation frames, physical timing, TalkBack, VoiceOver, real keyboards and audio have no blanket sign-off.

### 874 × 402 landscape phone

Open **Phone landscape → Home → Read from Home**. Studio reserves 54 logical pixels at each side and 21 at the bottom. The phone tours stay available when switching between phone presets. With the sample book, check these transitions in order.

| Journey | What to compare |
| --- | --- |
| Home, Library and Details | The kit centers the jacket. At double text size, the reading position and actions move to its right so the tabs leave Resume accessible. Check the author, series order and return through Search. |
| Listen and return | The mini player sits beside navigation. Use its own jacket for tap and lift, then reverse a drag, cancel a drag and release a partial pull. Compare with the kit’s mini player at the side. The collapsed portrait bar belongs to taller screens. The cover, tint and reading offset should follow the same book. |
| Page, Focus and fixed layouts | Open Contents, Display and X-Ray. Change speed in paused Focus, play against black, pause and return to Page. The mode picker replaces the short header controls. In a PDF, scan or comic, check that the page count survives a long title and that the filmstrip stays reachable. |
| Ask, Talk and Notebook | Open a citation next to the page. Type a follow-up, dismiss the keyboard, minimize and reopen it. Check that the full page reappears before reopening the draft. At double text size, keep Send and End conversation reachable. Existing notes open with their source visible. |
| Study | Pick coverage, length and perspective before requesting a recap. Compare the passage with its evidence, change moments, then check the answer and explanation together. In a debrief the first passage actions should clear the fixed footer. |

The private Phone874 comparison viewer uses Studio build `d6e49dcf556b` with CanvasKit. Chromium covered 68 starting scenes, 13 cases, all seven journeys with 48 stops, and the phone tours. Linux WebKit replayed Home, selection, note editing, book questions and the chapter debrief. The 16-step walkthrough, resizing, reload and gallery handoff passed. The private host served the same bundle, manifest and review scripts. The Flutter check passed 1,991 tests including keyboard insets, rotation with a draft and 200% text. A packaged reader smoke test with an isolated server passed in both engines before the last large-text, editor and chapter layout changes.

Both columns decoded at 1,692 positions across 133 entries. The viewer includes 1,227 motion samples. Eleven starting scenes use the landscape kit directly, 16 use iPhone interaction references from Books, Music and TV, and 41 compare with earlier Studio. The earlier passage-to-note step was recaptured from `8df55dd65609`. The normal and reduced-motion recordings use synthetic books and silent playback. Selected transitions and the journey sheets received visual review. The counts describe capture availability. Differences in cover color, the simulated keyboard, animation timing, assistive technology and physical-device behavior still need separate judgment.

Next in the review order is the 834 × 1194 portrait iPad. Begin from Home and keep its reading position through the first chapter, Listen and return before evaluating the wider study workspace.

### 834 × 1194 portrait iPad

Review **Read from Home** at the standard size. Begin with the portrait kit and follow the same book through Details, the first chapter and Listen. Open the separate Library tour to inspect the sidebar. The tablet has its own top navigation, margins and reading measure. The phone-sized tools are shared where the controls have the same job.

| Surface | What to look for |
| --- | --- |
| Home, Library and Details | The jacket stays centered above Resume. A long heading wraps before it truncates. Open navigation over both the shelf and the book, dismiss by touch, then choose Search. The shelf stays in place while the panel is up. The synthetic library has fewer categories than the private kit. |
| Page, Focus and Listen | Compare the chapter heading, text measure, single reading dock and scrubber. Focus keeps Play centered between the chapter and speed controls. While playing, only the word and progress remain. Listen has a separate compact player and an explicit start. Cancel a pull, complete another, then reopen from the jacket. |
| Questions and study | Open the passage sheet, expand and minimize with a draft. A short answer begins close to the selected passage. Inspect X-Ray, a conversation about the passage, recap evidence and a missed quiz question. The voice preview uses the same width as the book tools and clears the default text column. |
| Notebook | Start in the recent list. Inspect a note, open the editor and hide the list. Check undo, version history, switching between orientations with a draft, and returning to a citation. |
| Account | Open the account menu, inspect quick settings and switch sections in the two-column workspace. Use the sample owner for the administration walkthrough. Restricted access stays restricted. |

The private Pad834 review begins with Studio build `c5cf98c6790a`. Chromium covered 68 scenes, 13 environment cases, seven journeys with 48 stops, and 22 sets of additional interactions. Linux WebKit exercised Home, navigation, page controls, the passage sheet, voice preview, the editor and book questions. Both used synthetic data over loopback and CanvasKit. A slow dismissal exposed a race in the navigation tour. Studio waits for the outgoing panel to leave before it samples the destination. The 16-step tour, resize, reload and gallery handoff passed. The gallery keeps one mounted journey across compatible touch sizes, then resets for the other layouts.

Inspection of the motion samples found a dark gap during some original-page changes. The reader now reuses the matching in-memory page while the requested resolution loads. Unseen pages keep a numbered surface while decoding. An isolated slow-response test covers the first turn and return. Build `3930f7ea57f4` adds this correction. The viewer uses that build for the PDF, comic and scan tours and labels the earlier captures separately. This build also supplies the normal and reduced-motion recordings. The final Flutter check passed 1,993 tests. The private Studio host served the same compiled reader, manifest, comparison and review scripts.

The contact sheets compare the 68 starting screens, 13 cases and 242 sampled transitions. Eleven starting screens pair directly with the portrait kit, 16 with iPad interaction references and 41 with earlier Studio. The viewer has 1,301 positions including 906 motion samples. Sampling varies under load and can miss an intermediate frame. The gallery check exercises switching among sizes. Visual review here covers portrait iPad only. The Apple recordings are landscape. Native portrait timing, real rotation, VoiceOver, physical keyboards, memory pressure and live playback remain open. Keep the visual baseline provisional pending owner review.

Next, review iPad landscape at 1194 × 834. Start with the same book, sidebar and player. Compare against the iPad recordings at their original orientation before reviewing study and account layouts.

### 1194 × 834 landscape iPad

Play **Home → Read from Home** with the standard sample. Compare the jacket, the first visible book on the shelf and the playback state at each return. Then start **Library → Navigate without losing your place**. The landscape preset models a touch tablet even when a desktop browser hosts Studio.

| Reference | What to check in the reader |
| --- | --- |
| Navigation kit and Music on iPad | Compare the sidebar reveal in the navigation recording at 12.248–12.582 seconds. The sidebar shares width with the shelf. Home remains selected and the jacket centers in the space left over. A flick closes the sidebar. Over Details, the same panel floats above the open book. |
| TV on iPad and the Details kit | Follow a book from Home through its information, notes and chapters. Check the long title, missing artwork, double text size, account menu and return from Search. Cover colors follow the sample jacket. |
| Books on iPad | Compare forward, reverse and canceled turns, Display, Contents and the reading dock. The initial PDF and scan view fits the whole page between the toolbars. An explicit fit choice takes precedence on rotation. Uncached comic pages can briefly show numbered placeholders. |
| Music player and Study kit | Compare the transport and mini player on tap, lift, reverse, cancel and release. Paused Focus has centered transport. Playing Focus shows the word and chapter progress on black. Listen still uses a chapter sheet where Music shows a queue beside the player. |
| Passage, study and Notebook | Drag the question down and restore it. The book grows as the conversation moves away. Rotate with a draft, inspect the citation and save a note. In this sample the gold highlight is an earlier saved note. The passage under discussion is quoted in Ask. Inspect the two-column book overview, story, quiz feedback, editor and revision history. |

The private Pad1194 viewer pairs Studio build `931bb3befe2b` with the landscape kit, Apple interaction references and the previous Studio build `3930f7ea57f4`. Chromium covered 68 starting scenes, 13 environment cases, 22 additional tours and seven journeys with 48 stops. The review sheets cover the starting states, cases and 243 sampled transitions. Both columns loaded at all 1,308 viewer positions, including 913 motion samples. Eleven starting scenes have exact kit compositions, 16 have iPad interaction guides and 41 have the earlier implementation for comparison. Some sampled transitions skip intermediate frames. The silent walkthrough has separate normal and reduced-motion recordings.

The Flutter suite reported 1,995 passes. Touch input in Chromium exercised cancel, minimize, restore, simulated rotation with a draft and sidebar dismissal. Resize, reload, the 16-step walkthrough and gallery handoff passed. Linux WebKit exercised Home, Library, page controls, PDF, scan, passage questions, book study, voice preview and note editing. Readback sometimes outlasted the sidebar state captured by the driver. The check waits for the outgoing sidebar to leave before inspecting Home. Both engines ran the synthetic release build over loopback with CanvasKit. The private Studio host served the matching reader, manifest and review scripts.

Keep this visual baseline provisional. The kit shows more library shortcuts than the reader currently offers. The chapter sheet and the distinction between an existing highlight and the active quotation merit owner review. Keyboard comfort, real rotation, VoiceOver, on-device timing, playback and live services remain unqualified. Next, review the 800 × 1280 Android tablet independently, starting with the same book and first chapter.

### 800 × 1280 Android tablet

Start with **Home → Read from Home**. Use the portrait Navigation and Study compositions for layout. The iPad captures of Books, Music and TV show interactions in landscape. Use them to check the sequence and continuity of the controls.

| Path | Review at this size |
| --- | --- |
| Home, Library and Details | Give the jacket space below the tabs. Keep the shelf still behind the floating sidebar. Follow the jacket into Listen, interrupt a pull, return to the mini player and resume at the same place. |
| Page and Focus | Contents sizes its first stop to the chapter count. The three-chapter sample opens at 32% of available height. Select Pages and swipe down to dismiss Display. Bring up the controls. A completed page swipe turns the page and hides them. Cancel or reverse to keep both in place. |
| Ask and study | The blue underline follows the quoted text and chapter. It survives minimizing a draft. Closing the conversation clears it and leaves saved gold highlights alone. Compare the book overview, the recap and its evidence. |
| Notebook and account | Open the note with the full width available. Show and hide the list without replacing the draft. Try the two-column preferences, larger text, access restrictions and the owner pages. A touch tablet resized below 800 keeps its touch controls down to 600 in portrait. The same narrow desktop window retains its pointer layout. |

The private Android800 review compares `931bb3befe2b` with `62aa0fc715b0` and the page gesture follow-up `cee72d55e89a`. The 68 starting screens include 11 direct kit comparisons, 16 iPad interaction guides and 41 comparisons with the previous reader. Chromium covered 13 additional cases, 22 tours and seven journeys with 48 stops. The first pass included 906 motion samples across 242 transitions. Recapturing eight screens and 70 transitions after the gesture fix brought the combined review to 929 motion samples. Both columns loaded at all 1,324 viewer positions. The viewer identifies the build for each screen. The silent recordings follow all 16 Home steps with normal and reduced motion on the first pass.

The full Flutter check passed 1,998 tests. After the page-turn correction the 84 affected tests passed, including the new gesture case. Chromium touch input exercised the page swipe with controls open, draft retention at 640 and 800, an interrupted pull and sidebar dismissal. Studio preserved the step on resize and reload and handed off from the gallery. Linux WebKit exercised Home, Library, Display, Contents, controls, a scan, Ask, book study, simulated Talk and editing. Both ran the release CanvasKit build over loopback with synthetic material. The private Studio host served the same follow-up bundle, manifest and review scripts.

Keep the baseline provisional. Quiz feedback and the shorter recap use the top of the tall page heavily. Offline artwork can still show placeholders before covers resolve. Twenty-one sequences have fewer than four sampled paints. Hardware cadence, TalkBack, keyboard comfort, native resizing and live playback still need independent checks. Next, compare the 1280 × 800 landscape Android tablet on its own.

### 1280 × 800 Android landscape

The landscape Navigation and Study kit sets the cover size and shelf position. The earlier build left nine logical pixels between the top controls and the book. The shared landscape layout now leaves 22, gives the title more weight through size and aligns the first row of jackets with the kit. The secondary action still opens Listen. Details keeps series position and saved notes available, so its chapter list starts lower than in the reference.

| Review | What to compare |
| --- | --- |
| Home and Library | The jacket stays centered beside the pinned sidebar. Home returns with navigation open. Collapse it, search and return, then try the floating panel over Details. |
| Reading and listening | Reverse or cancel a two-page turn. Complete a turn over selectable text, go back and bring the controls back with a tap. Compare the interrupted pull, dock and lift with Apple Music on iPad, chapters 6, 29 and 30. The kit phases and the simulated clock have independent timing. |
| Ask and Notebook | A downward drag minimizes the answer. An interrupted drag preserves it. Restore the draft, rotate with the same selection, open its citation and follow the edit, save, revision and source path. |
| Study | The chapter review, book questions and recap setup share a book and a second column. The recap pairs the story with its evidence. An incorrect answer puts the explanation under the prompt. Reserving the outline on ungraded options prevents a one-pixel shift. Turn the display with a chapter selected, at the second moment and after grading. |
| Account and recovery | Exercise quick settings, the tablet preferences workspace, the sampled owner actions and the restricted role. Check long titles, missing artwork, large type and reduced motion. |

The private Slate1280 comparison uses release CanvasKit builds `cee72d55e89a` and `98a28d01d128` with synthetic content. Of 68 starting screens, 11 have direct kit pairs, 16 have Apple interaction guides and 41 use the earlier implementation. Chromium covered 13 other states, 22 interactive tours and seven journeys with 48 stops. The first capture contained 870 samples across 243 transitions.

Lower-concurrency replays of 18 screens and three journeys covered 185 transitions on the same build. The viewer now shows 970 intermediate samples with both columns loaded at all 1,365 positions. Keep the original timings. The next scan page had only two samples and was already visible at the first one. For 12 actions the first elapsed sample came more than 250 ms after input. A cold comic turn showed numbered placeholders until both pages decoded. Keep the slow-load check that prevents displaying the wrong page. Frame counts alone cannot establish smooth motion.

The full Flutter check passed analysis, dependency boundaries and 2,001 tests. Chromium retained the draft, chapter scope, second recap moment and graded quiz on resize. It also passed the interrupted drag, sidebar flick, page turn, player reversal, reload, 16-step Home replay and gallery handoff checks. Both normal and reduced motion have silent Home recordings. Linux WebKit exercised Home, Library, page controls, Contents, scan, passage Ask, editing, book study and simulated Talk over loopback. The private Studio host served the verified bundle, manifest and review scripts.

Keep the baseline provisional. The kit sidebar contains additional destinations. Author and series use full book pages where the iPad reference uses overlays. On the player, check the settling speed and dock contrast over varied covers on hardware. Physical Android input, TalkBack, measured cadence and live audio remain unqualified. Next, focus on 1024 × 600 small landscape.

### 1024 × 600 small landscape

The earlier layout treated this tablet as a desktop. Its author and series headers occupied almost all of the first screen. The touch preset now uses the landscape tours. A desktop window at the same resolution keeps pointer navigation.

| Journey | What changed and what to check |
| --- | --- |
| Home and Details | Compare the Navigation kit with the centered cover and first shelf. The series link sits above the title. An author chevron opens the shelf. The active chapter remains visible. At twice the text size, progress wraps above Resume. |
| Author and Series | Compare the iPad Books author and series sheets. Check the current book against the neighboring covers and volume numbers. Filter a 65-book catalog, open the series, drag down to the author and return to the original query. Try a direct author link and rotate. |
| Reader and Listen | The control fade leaves more of the two-page spread legible. Test a cancelled, reversed and completed turn over selectable text. The player has a centered Play button and a taller scrub target. Compare interrupted pulls, docking and lifting with the Music iPad clips and the kit phases. |
| Ask and study | Cancel a pull on the answer, minimize it and restore the draft. Rotate at the scope choice, second recap moment and graded answer. All three Recap choices and the full action fit at standard text size. |
| Notebook and access | Highlights has one title above search. Follow a passage into an edit and back through its revision history. Exercise sign-in, empty, offline, retry, restricted and sample owner paths separately. |

The private Mini1024 review compares CanvasKit builds `98a28d01d128` and `df0c1b14947e`. Of 68 starting screens, 11 have direct kit pairs, 16 use Apple interaction guides and 41 use earlier Studio captures. Chromium covered 13 additional states, 22 interactive tours and seven journeys with 48 stops. The first run provided 943 intermediate frames for 243 transitions. Fourteen same-build retakes raised that to 970. The comparison viewer now checks a retake against the original display's build and engine. Both columns loaded at all 1,365 positions. Chromium and Linux WebKit kept matching retakes and excluded changed builds and engines.

The Flutter check passed analysis, dependency boundaries and 2,006 tests. The 16-step Home replay, reload, gallery handoff, draft, rotation and sidebar gestures passed in Chromium. The private review includes silent normal and reduced-motion Home recordings. Linux WebKit covered 14 targeted scenes over loopback. The private Studio host served the verified bundle, manifest and review scripts.

Keep the result provisional. The sheet leaves the previous page visible where Books shows neighboring panels. The kit uses different jackets and shorter chapter rows. The scan turn and the first book opening in Read a chapter each yielded three samples. Ten captured actions had their first elapsed sample after 250 ms. A cold comic spread showed numbered placeholders during decode. Sampling adds overhead and the player uses a test clock. Hardware cadence, accessibility services, physical touch and live audio remain unverified. Next, review 1366 × 1024 large landscape independently.

### 1366 × 1024 large landscape

Use **Large landscape** with the standard library and Glass. Play **Read from Home** for the continuous reader or open **Page controls** for the paginated two-page sample. They exercise different layout preferences. Selecting a book, rotating or opening the player must preserve the reader’s chosen layout.

| Area | What to compare |
| --- | --- |
| Home and Details | The jacket stays on the center line below the tabs. Series position sits above the title. Follow the author into a series, check the front cover against the current volume, then close each layer back to the same chapter list. Books on iPad guides the nested sheets. |
| Reading | The default two-page sample uses a wider gutter and shorter lines. Change the margins, test a partial turn and return to the saved position. Inspect the annotation, scan zoom, PDF and comic separately. |
| Listen | Use **Listening chapters → Choose a chapter while listening**. The Music iPad queue guides the split between the player and list. Check Bookmarks, return to Chapters and select the second chapter. The same player recenters, binds to the new text and stays paused. Look for the selected row on reopening. Reading estimates belong in the text reader. |
| Ask and Notebook | The question field holds its position when suggestions disappear. Cancel a drag on a draft, minimize and restore it, then rotate. Follow a note into its source and back. The Recent Notes title should align with the covers. |
| Access and recovery | Test the reader and owner menus separately, including empty and restricted states. Check enlarged text in Paper and Dark. The Studio sample uses disposable roles and simulated voice. |

The private Large1366 record keeps the original large-tablet kit, Apple references and earlier Studio captures separate. Of 68 starting screens, 11 have a matching kit layout. Twelve use Books, three use Music and one uses TV as interaction guides. The other 41 compare against earlier Studio frames. The synthetic covers, collection length, chapter metadata and annotations differ from the references. TV’s character view informs presentation only.

The first split-player run exposed a band at the safe area and reading estimates that looked like audio durations. The tint now reaches the edges while the controls stay inset. The chapter tour checks the active text and paused state. On Linux WebKit the outgoing list could still be mounted when the last animation sample was read. The browser check now waits for dismissal before asserting the final controls.

The Large1366/Final comparison uses CanvasKit build `e144e965c959` against the original `df0c1b14947e` captures. Chromium covered the 68 starting screens, 13 alternate states, 23 tours and seven journeys with 48 stops. A capture interruption required resuming the missing steps on the same bundle. The first complete set contained 973 intermediate frames. Eight same-build retakes raised that to 984 frames across 248 transitions. Both sides loaded at all 1,385 comparison positions. Compare the normal and reduced-motion Home recordings separately from the test-clock player pulls.

The Flutter check passed 2,012 tests. After the edge tint and time-label corrections the focused runs passed 71 and 24 tests respectively. Fixture parity passed 276 tests. Chromium completed the 16-step Home and five-step chapter replays, resize and gallery handoff. Draft cancellation, rotation, sidebar dismissal and 15 targeted Linux WebKit scenes ran on `c89fc3c77d61` before the time-label change. WebKit repeated the chapter tour with motion sampling on the final build. The private Studio host served the verified bundle, manifest and review scripts.

Keep the result provisional. The gallery uses synthetic jackets. Account menus open over the book with the sidebar collapsed. Some cover captions and the Ask hint truncate at double text size. The comic spread briefly shows placeholders before its images decode. Seven transitions yielded fewer than four samples and eleven first samples arrived after 250 ms. Sampling overhead obscures early motion. Real audio, physical touch, assistive technology and device frame pacing remain unverified. Review 1440 × 900 web independently next.

### 1440 × 900 web

Use **Web → Home → Read from Home** in [Studio](studio.md#review-the-desktop-browser). The shared reader and Studio use the same wide browser layout. Studio offers the panel tours without identifying the browser as a touch tablet. The sample library, voice and accounts stay local to the simulation.

| Area | Check against the reference |
| --- | --- |
| Browse | Compare Home, Library, Search and Details with the web kit. The centered navigation clears the jacket. The standard featured cover and the smaller detail cover share a baseline. Only available scroll directions appear over the artwork. A short shelf has no buttons. |
| Reading | Default two-page spreads have 525 px columns with a 120 px gap at this size. Explicit margin choices override that measure. Compare the dock with the kit and the chapter controls, selection, appearance and print views with Books. Check the black Focus playback state with the word and progress alone. |
| Listening | Inspect the player beside Contents and Bookmarks, then minimize, reverse a pull, cancel, lift and reopen. Compare player motion with the kit's intermediate frames and Music on iPad. The Contents panel keeps the chapter visible beside the player. |
| Ask and Notebook | Check the centered question, compact model control, passage draft, history, recap, quiz, Recent Notes, search, Practice all, edit, revision and source return. Use earlier Studio captures where the kit has no equivalent. |
| Access | Compare account shortcuts and preferences separately. Open the owner sample to review the administrative pages, then cancel an invitation. The kit shows quick settings over a shelf, while the full preferences view remains a separate destination. |

The private Web1440 comparison uses CanvasKit build `c335c431e364` with `e144e965c959` as the earlier build. Chromium exercised 68 starting screens, 13 environment states, 23 guided sequences and seven journeys with 48 stops. Of the 68 starting screens, 11 pair with web kit layouts, 12 with Books on iPad, three with Music on iPad, one with TV on iPad and 41 with the earlier Studio. References to other apps describe interaction or composition. They do not establish desktop parity.

In Chromium, a mouse moved the shelf to its far edge. Details and Escape preserved that position. After typing a search, Escape returned to Home and a second Escape closed a newly opened sidebar. Tab, Tab and Shift+Tab moved the focus ring from navigation to Home and back. With the page open, Page Down and Page Up returned the sample from offset 727 to 0. A 1920 × 1080 window retained Details on resize back to 1440 × 900. WebKit checked 13 starting screens. The isolated Studio reader supplies its own navigation callback, so these checks do not qualify browser history in the connected client.

The final comparison has 977 intermediate images for 248 transitions after 51 same-build retakes. Both sides loaded at all 1,378 positions. The two Home recordings cover standard and reduced motion. The reduced-motion recording was recovered from the raw capture after the final return to Home. Player pulls use a controlled clock. Eleven transitions have fewer than four samples. For 22 transitions the first elapsed sample arrived after 250 ms. Use the recordings for continuity and the stills for placement. Capture overhead limits timing conclusions.

Keep visual approval open. The kit uses different artwork. The desktop account button and reading or listening choices remain available, and the sidebar can be closed. A player opened from Details reveals Details underneath a pull, where the kit shows Home. Cold original-page turns can briefly show a placeholder. Real audio, hardware cadence and assistive technology remain unverified. Review narrow web at 600 × 760 separately next.

### 600 × 760 narrow web

Start with [the narrow browser walkthrough](studio.md#review-the-narrow-browser). Use the compact Navigation and Study kit for placement. The reader keeps a single column and an overlay for navigation. A mouse window from 600 through 999 pixels keeps browser controls. The same width with a tablet input profile can use a touch layout.

| Area | Visual and interaction checks |
| --- | --- |
| Home, Library and Details | Match the centered navigation, jacket baseline and first shelf to the kit. Search, the sidebar and Details should return to the original shelf. Check the long title, missing covers and unavailable library separately. |
| Reading | Compare the heading and dock with the kit. The default side inset is 24 logical pixels. The 400-pixel timeline sits above one dock. Opening Reading mode keeps the passage stationary. During Focus playback only the word and progress remain. |
| Listening | Follow the jacket through minimize, reverse, cancel and lift. Compare the intermediate kit images and the iPad Music motion guides. A player opened from Details reveals that book when pulled down. Scroll Home, reopen and close the player to check the position of both shelves. |
| Ask and Notebook | Attach a book to a draft. Verify the title, chapter limit and removal control above the input. Check the source behind an explanation, the draft note, its revision history and the return to the passage. |
| Access | Compare the account popover and quick settings with the kit. Check full preferences and the owner sample separately, including invitation cancellation. |

The private Narrow600 gallery compares CanvasKit build `3dd942975c9d` with the earlier `c335c431e364` build. Eleven starting screens have direct kit references, 12 have Books guides, three have Music guides, one has a TV guide and 41 use the earlier Studio. The Apple captures come from iPad. They illustrate individual controls and interactions without defining the whole browser layout.

Chromium exercised 68 starting screens, 13 environment cases, 23 guided sequences and seven journeys with 48 stops. The main capture had 986 intermediate images across 247 transitions after 41 same-build retakes. Both columns loaded at all 1,387 positions. Six transitions started sampling after 250 ms. The scanned page turn supplied only two samples. Inspect the normal and reduced-motion recordings of the 16-step Home walkthrough for continuity. The player pulls use a controlled clock, and capture overhead limits timing conclusions.

Mouse and keyboard checks covered both shelf arrows, returning through Details, typing in Search, dismissing navigation, forward and reverse Tab focus and reopening a draft after Chats. Removing the book kept the typed question. Details stayed open as the window crossed 800 and 600 pixels. The arrows remained available at 800, 999 and 1,000. Page Down moved from offset 0 to 664. The offset survived resizing and Page Up returned to 0. Text can reflow at a new width. Reloading Studio restored the first step and Play completed the remaining walkthrough. WebKit checked 13 starting screens. The first Listen capture showed a loading jacket. Waiting for the image before capturing that view produced the jacket and its tint in both browsers.

The first sampled turn in each fixed layout showed a placeholder. In follow-up `f58e9a5ca3cc`, scrolling originals at normal zoom keep one viewport of cache on either side. A single-page comic prepares only the next page offstage. The first captured turn now shows page two for the PDF, scan and comic. Tests confirmed reuse of the same prepared page without a second request for it. WebKit rechecked all three layouts and Listen. This moves a small amount of image work earlier. A slow or missing image can still show a placeholder, and the sample generator can delay later frames.

Index the gallery with `--follow-up Print` to include the repeated comparisons. Both sides decoded at all 1,380 positions, including the 72 from the follow-up. There are 979 intermediate images across 247 transitions. Four transitions have fewer than four samples and seven have a first elapsed sample later than 250 ms. The final Flutter check passed 2,023 tests. The fixture check passed its 276 selected cases.

Keep design approval open. The sample jackets differ from the private kit. Home offers Listen beside Resume, account access stays visible and pulling down from Details returns to Details. The simulated browser does not qualify screen readers, hardware cadence, live audio or browser history on the connected reader. Review the shared TV separately.

### 1920 × 1080 TV

Use [the TV walkthrough](studio.md#review-the-tv) with the shared display role. Compare the centered navigation, jacket and lower controls to the TV kit. The iPad recordings illustrate specific interactions. They cannot establish how those interactions feel on a remote.

| Area | What to inspect |
| --- | --- |
| Browse | The narrower navigation sits above the artwork. Search keeps an on-screen keyboard for directional input. Minimize from a search result and check that the results stay in place. Move down on Home and verify the title and author clear the player. Earlier captures showed the player covering the captions. |
| Read | Compare the single continuous column with the two-column kit. The text stays put when controls appear. Focus the current mode to reveal the other choices. During Focus playback check the word and chapter progress against black. |
| Listen | Select Listen without starting audio. Compare the centered transport, jacket and X-Ray cards. Follow a person and back out one level at a time. The same chapter, player and focused X-Ray action should return. Check the chapter list, voice, speed and sleep choices separately. |
| Ask and Notebook | Compare the compact composer, model label and Recent Notes column with the kit. Dictation depends on availability. Follow a saved note to its passage. The personal editing tour stays off this display. |
| Account | Compare the shortcuts and quick settings over Home. New code changes a synthetic pairing code. The sample cannot authenticate a device. Restricted actions lead to safe views and have no reference image. |

The private TV1920 gallery uses Chromium and CanvasKit with synthetic data. Runs progressed from the earlier Studio at `f58e9a5ca3cc` through `9bc25324f516`, `10d92765bb5e` and `fc98ce0f5252`. On the latter build all 68 starting states, 13 environment cases and six applicable journeys with 41 stops ran. The 18-step Read and listen walkthrough completed, then restored the last step on reload. Seven reader and listening menus previously showed substitutes. The browser check now compares their images with the parent views and looks for specific controls.

The reduced-motion recording showed a nearly empty black screen while the first chapter loaded. Follow-up `54b8f51fa2f0` keeps the book title centered in the chapter heading while it loads. Seven starting states and three journeys were repeated. Two 16-input recordings cover the route from Home through X-Ray and back to Listen with standard and reduced motion. Arrow keys, Enter and Escape exercised the browser. Flutter tests also covered Select and system Back. The earlier physical remote check predates these changes.

Index the private directory with `--follow-up Remote --follow-up Final --follow-up Title --follow-up Couch`. All 122 selectable entries loaded. Of the 68 starting states, 11 have kit comparisons, 11 use Books, three use Music, one uses TV and 23 use earlier Studio. The remaining 19 test shared-display restrictions. All 295 positions have a current image. Only those 19 intentionally lack a left image. The combined journeys include 138 intermediate samples across 35 transitions. The first transition in Read a chapter has two samples. Timing under browser capture is approximate.

#### TV study and directional input

The initial recap and quiz left much of the canvas unused. The five revised study screens on `ecb277e86508` use the book’s colors and a two-column composition. Open Ask about a book, then look for the jacket across from the reading tools, the recap beside its passage and the quiz choices across from the question. These are adaptations with earlier Studio images for comparison. The kit has no direct equivalent for these five screens.

An initial Flutter test could start the quiz with Right and Select, but Chromium scrolled instead and opened Recap. The browser TV layout now maps arrow keys to directional focus. A new browser check requires the second question to appear after a wrong first answer and one press of Next. A separate Chromium keyboard run answered all five questions, verified the expected 4 of 5 result and opened the recap from the book. The same build repeated the 16 inputs through listening and X-Ray. Analysis and 125 focused Flutter tests passed.

Keep design approval open. Search and the single reading column adapt the kit for directional input. Smaller settings labels, long captions, focus visibility, cold artwork and the pause before X-Ray results deserve a separate couch-distance review. The sample cannot verify real playback, voice, pairing, hardware cadence or memory use.

### Review across the twelve presets

The reviews above are separate snapshots of the same evolving Flutter reader. Each section identifies the build used and any retakes. Read the [402 × 874 decision](#402--874-review-decision) first. Keep the original Navigation and Study kit as the visual reference. A related Apple interaction, an earlier Studio frame or a passing test cannot resolve a missing design decision.

After the TV pass, the 402 × 874 Chromium preset replayed all 16 Read from Home steps on `54b8f51fa2f0` and again on `ecb277e86508`. The last frame showed the same shelf with Continue listening and the full tab bar restored.

Leave #289 through #294 open for owner review. Before locking a baseline, record the accepted differences by screen, repeat affected routes on the candidate build and qualify physical input, accessibility, rendering and performance separately. Keep all captures and real library material private. This review changes neither the installed reader nor distribution.
