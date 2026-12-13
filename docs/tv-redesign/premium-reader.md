# WordPerch 2.0 experience goal

This is the December 11–12 follow-up to the [UI lockdown handoff](ux-lockdown-handoff.md) on `codex/premium-reader`. The production screens live in `ui/screens`, with shared interaction and glass in `ui/kit` and springs in `ui/tokens`. The Playground mounts the same Compose screens.

**Make WordPerch feel like the Apple TV of reading.** A reader should recognize the same book, position and choices on every display. The artwork, type, light and movement should make the next action clear. Respect how much information each display can show and which inputs are available.

Use these checks when reviewing a change.

- Start at sign-in, recover from an error, find a book, open it and return. Keep the same shelf, selection, cover and scroll position. Show immediate feedback on a slow connection.
- Read, listen, pause, seek and leave. Never start playback by opening a book. Hide controls without hiding the way back. Preserve the position and respect the reader’s display preferences.
- Save a thought, explain its passage, practice it and follow its source back to the book. Keep writing available without a model. Use OpenUI for structure where it helps the reader act on an answer.
- Check a small phone, landscape phone, tablet, desktop browser and TV. Try touch, keyboard and a directional remote, including rapid Back, reduced motion, solid controls, large text and a visible keyboard. Look at the moving transitions as well as the finished frames. Verify safe areas, frame pacing and assistive input on actual hardware before claiming parity.

## Try the player

Start at **Focus**. Change device without changing the selected scene. **Focus and Listen always open paused**, including when you resume a book, switch modes or follow a shortcut. The saved word appears immediately. Press Play to begin. In Focus the chapter, title and controls fade away, leaving the word, alignment ticks and a thin progress line. Pausing brings the controls back without shifting the word. The cover and paused sentence are optional under Personalize. The position of the highlighted letter is measured in the selected typeface.

| Input | What to try |
| --- | --- |
| Phone | Tap to play or pause, swipe to skip a sentence, drag vertically on the right edge to change speed. Try the same actions in landscape. |
| Tablet and desktop | Use the centered transport, the speed control and Settings. In a browser use Space to toggle playback and Left or Right to move by sentence. Page keeps keyboard scrolling. |
| TV | Press Select to start or pause. Left and Right step by sentence while playing. Up and Down adjust pace. From Play, three steps right reach Settings. Back closes a submenu before the whole menu and returns focus to its trigger. In the Playground use arrows, Enter and Escape. |

Back leaves the reader in one step and returns to the screen that opened it. An open menu or a seek preview gets the first Back. A fresh reader starts in **Page** unless they chose a different default. An explicit book preference takes priority. Change from Focus to Page and back without scrolling. The exact word should survive, even in the middle of a paragraph. Changing mode records the preference for this book and reader on the device. Direct links to passages open Page. After you start playback, Focus and Listen offer a ten-second continuation at chapter boundaries. The desktop preview times a silent voice locally. Native narration depends on the installed voice and browser support.

On Home, open the featured cover, return, then open Library. Check the cover transition, title wrapping, filter counts, sorting, and returning to a shelf. On the phone, the resume strip appears when the main action scrolls out of sight. Tap its title to open the book directly. Back should return to the same shelf. Reduce Motion and solid controls are available in accessibility settings.

## Navigation, Notes and Ask

Open **Personalize** in the Playground or use **Settings → Personalize** in the app. Pick Home, Library or Notes as the opening screen. Choose **Arrange tabs** and drag a tab across the preview or use the arrows. Check that the navigation and order list agree after a reload. Turn labels off, try compact player controls or hide the paused sentence, cover or ambient color. The switches vary with the device. A portrait phone uses one floating bar for tabs and the optional resume row. A short landscape phone moves the tabs to the side and leaves the bottom edge clear. Book actions, feedback and full-screen editing hide the app bar. On TV, directional focus stays visible without a pointer. The touch player puts Back and Settings at the edges, with the reading modes between them. The title and transport sit directly on a soft fade above a thin timeline. On TV the book title and playback actions share a row above the track. The mode choices sit below it.

Layout preferences live on the device. The desktop Playground keeps them across screen changes for each live preview device during the current run. Note pins and pinned Ask views are scoped by server, account or paired display, and book where appropriate. Old book-only Ask pins are left untouched and are not silently attributed to a user.

Select **Notebook** in the Playground. New note uses the filtered or current book and offers **Change book** before editing. When there is no book context, it opens a picker. With a fresh preview account, start a note from a book or switch to the fixture to see populated screens. The reader and paired display use the same library of text notes, highlights, study and vault entries. The server returns up to 60 entries per request, ordered by time and id. An older server returning 404 falls back to the recent entries on Home. Search indexes the full result once per view. Filter by book, kind or exact tag, pin a note, or use Review to reveal a missing word or passage. A wider layout shows the selected note alongside the list. Reader notes support revision-checked editing, history and restoring older versions. A linked note opens the anchored passage. Related entries show a shared tag or matching words.

**Ask** starts from the book and offers characters, timeline, glossary, mentions, quiz and notes. Tables, charts and other dedicated views use structured data from the server. A reader can pin a view and find it again in the matching book’s note detail. The server limits answers to the reader’s progress.

### OpenUI in the notebook and reader

The server uses the [OpenUI Kotlin SDK](https://www.openui.com/docs/api-reference/kotlin-lang) and [OpenUI Lang](https://www.openui.com/docs/openui-lang/specification). The JVM dependency is pinned to `com.openui:openui-lang:1.3.0`. The parser and evaluator live in `ReadingUi.kt`. The evaluator currently requires an internal API opt-in. Recheck it on SDK upgrades. The server sends evaluated field and block names to the shared Compose app. Native controls handle input, accessibility and writes. The client does not run model code or stream partially evaluated UI.

- **Write** from a passage or choose **New note**. Server-authored OpenUI entries provide Note, Reflection and Flashcard fields. The reader sheet and full editor share the same field bindings. Switching formats keeps the text. Back or a downward swipe protects an unsaved draft. The stored text and tags remain searchable and portable. The native fallback accepts older servers and rejects unsupported field definitions.
- **Explain** from an anchored note. The server verifies the saved passage against the current reader’s available text. The local model receives the selected words and, for the earlier-context view, up to four earlier passages. It omits the editable note body. When the passage is outside confirmed reading progress the app offers to continue reading. The answer leads with the explanation and lets the reader compare sources or open a passage. **Make flashcard** is an explicit reader action. Paired displays can review.
- **Practice** hides the answer until reveal. Use **Review** for a queue of cards, quotes and prompts, including another turn for items marked Again.
- In **Ask**, the local model chooses among six layouts with summary, sources, a passage trail, comparison, recall or practice. Both server and client check the components. Every accepted layout includes a summary and one evidence view. Recall comes first and practice comes last. Invalid choices fall back to the ordinary answer. Neither arbitrary actions nor user-defined URLs are part of this library.

### Interactive reading and study

**Recap** and **Quiz** in the Playground open directly on the selected book. Home offers catch-up actions for the current book, including a count for an unfinished quiz. **Chapter end** offers Recap and Quiz for that chapter without changing what Keep reading does. Switch from Kavita to the sample library to try the populated notes and controlled study examples without changing a personal account.

- **Recap** lets readers select Quick, Story or Deep. Each moment links to its chapter and location. Where the text supports them, use Timeline, People, Together and Highlights to inspect the evidence. Together shows names in a single passage. Listen starts on request if the platform has speech. Playback uses the reader’s voice and speed preferences. The Playground speaker simulates timing silently.
- **Notebook → Explain** offers meaning, simpler wording, earlier context, motives, reasoning, imagery and terms. Unsupported paraphrases get one short retry. The server may return an exact detail to examine or just the original excerpt. The interface distinguishes these results. Only an explicit action saves a flashcard. The older Ask endpoint remains available as a compatibility path.
- **Quiz** supports up to 3, 5 or 10 questions, subject to the available evidence. The app can present choices, missing words, true or false, reading order, chapter matching, attribution and self-assessed recall. The reader can compare an answer with the text before grading. The remote selects ordered items one by one. Feedback offers evidence, a passage link and, on a personal device, a way to make a card. Recent results appear after a round. Missed question types have priority in later rounds.
- **Continuity** is at the last graded answer. A paired display and personal reader share one active round per account, book and edition. Starting a differently scoped round asks before replacing the active round. The server checks grading order and session identifiers and ignores duplicate submissions. Typed answers stay in the current UI. There is no claim of simultaneous live synchronization of open screens.
- **Spoilers** follow the server’s contiguous reading evidence. A saved position can be ahead of that evidence. When no material is available, Continue reading remains the default. Count up to my place is an explicit choice that uses the existing saved position. The app never fills a gap merely because the reader opened a recap.

The new POST endpoints are documented in [the API contract](../../contracts/v2/setup.openapi.json). The server compiles approved OpenUI components with forward references and immutable source slots. The shared Kotlin client validates the returned data and renders native controls. Local generation uses bounded JSON, a pinned model and no arbitrary model actions. Recaps stream as newline-delimited snapshots. Only complete, checked points appear. Quizzes become actionable as a unit. A bounded in-memory cache keys accepted results by account, book, edition, model, request and available evidence. The preview installation uses a separate Gradle distribution so it can refresh independently of the development stack.

The V48 migration stores the active round, a short score history and practice statistics. A completed round releases its passage copies. Forgetting a book or deleting the account removes the matching study data. Ordinary Ask and study use the existing activity log. As with any generated explanation, compare the interpretation to the cited passage. Text checks cannot establish that every inference is correct.

## Motion and gestures

I reviewed the player, Control Center and poster clips in [Apple’s tvOS 26 announcement](https://www.apple.com/newsroom/2025/06/apple-tv-brings-a-beautiful-redesign-and-enhanced-home-entertainment-experience/), [Apple’s playback guide](https://support.apple.com/en-gb/guide/tv/atvb120650e1/27/tvos/27) and [Liquid Glass guidance](https://developer.apple.com/documentation/technologyoverviews/adopting-liquid-glass?changes=_7&language=objc). I also recorded the Apple TV app on Android phone, tablet and Android TV emulators while scrolling, navigating the catalog and using trailer controls. Only Apple’s published footage shows native tvOS. The timings below are visual estimates from individual frames. They describe the visible sequence. The implementation timings are WordPerch choices.

| Observed in the reference | WordPerch interaction |
| --- | --- |
| In the 30 fps tvOS player clip the timeline and time appear first, around 0.13–0.25 s. Title and actions follow around 0.38–0.63 s. | The track fades in over 145 ms. Controls start 78 ms later and settle over 205 ms. The shorter overlap suits repeated pauses while reading. The highlighted letter stays pinned. |
| In the poster demo the focused tile rises by roughly 8% and catches light. In Android TV navigation other tiles keep their size while the row scrolls. | Focused covers grow by 6% with moving reflected light. TV library captions have reserved space so changing focus cannot reflow the next shelf. Menus expand from the button side and restore focus on dismissal. |
| The phone and tablet player hides secondary controls during a seek. The track widens and follows touch. A tap reveals controls again. | Drag the white line to preview. Slide up and release to cancel. In Focus, holding the preview gives the book time to supply a word. Only a committed change moves the reading cursor. In Listen, scrubbing suspends speech and previews a word. Times are estimates based on words and voice speed. |
| Apple’s remote guide separates skimming from committing. Its player also accepts repeated directional input. | From Play or Pause, press Down to reach the timeline. On Page press Up from Contents. Hold or repeat Left or Right. Select commits, Back cancels. A second Down from the timeline in Focus or Listen reaches the mode choices. Focus moves through the current chapter, Page through the book and Listen by about ten seconds. Sentence skip is separate from seeking. |
| On the phone and tablet, Back stays put as the cover gives way to the navigation title. | Book details keep Back reachable. A compact title and More appear when the heading leaves. Slide across the phone dock or the mode switch to preview a destination and release to open it. |

In Focus and Listen, tap the speed control to cycle or drag it vertically. The menu still lists the choices. In Listen, controls recede after 4.5 seconds of inactivity during playback. Tap the text, move the mouse, or press a direction on TV to bring them back. Pause, open menus, active drags and screen reader use keep controls available. Reduce Motion skips the lift, slide and scale effects. The TV controls work with a directional pad. Native Siri Remote clickpad rotation and haptics need Apple hardware.

### Selecting a book

Open Library, select a cover near the edge and press Back. Try again from the second row and interrupt an opening with Back. The source cover lifts, the shelf recedes, and the artwork travels in a layer above both screens. A loading book reserves space for the art immediately. The actual destination refines the position as soon as it is measured. Each screen has its own ambient art so its color follows its opacity. Only the soft image is blurred at reduced resolution. Text, artwork in motion and foreground controls retain their resolution.

The target durations after measuring the destination are 490 ms to open and 390 ms to return. The first 64 ms of an opening have their own animation step to keep initial layout from skipping the lift. The title follows the cover. Series and chapter rows begin layout 48% of the way through and rise into place over the remaining time. If the destination disappears, a bounded wait lets navigation finish. Reduce Motion skips the transfer. Check the launch and return separately, including TV focus and cold loads.

### Mobile Page drawers

Open **Page, display** or **Page, contents** in the Playground. The phone drawer extends to the bottom edge, with its controls above the safe inset. On a landscape phone with enough width, it sits at the trailing edge and leaves the page visible beside it. Tap outside, choose Close, use Back or Escape, or swipe down. The first tap must never open More, switch modes or move the page. Both touch entry points open the same drawer with **Text** and **Layout**. TV keeps its remote menu with **More display settings**.

In Display, change a theme or text size, switch to Layout and scroll to the last control if needed. Drag down on the title while the list is scrolled. In Contents, switch between Chapters and Bookmarks without moving the tabs. Open a chapter and use **Back to Chapter** above the progress bar to return to the previous paragraph. The sample server supports bookmark changes. The live Kavita preview restricts writes, including bookmark changes.

The phone catalog checks tap outside each drawer, verify that the page controls are hidden while open and check that Page returns on dismissal. Run them with the phone in both orientations.

```sh
WP_LIVE=1 WP_PARITY_ONLY=phone-page-display,phone-page-contents,phone-landscape-page-display,phone-landscape-page-contents tools/dev/gradlew :ui:catalog:render
```

### Swipe down to dismiss

Pull the Display handle or pull down from the top of its list. Scroll a long list back to the beginning first. A short pull settles back, and a deliberate swipe or downward flick closes the panel. The same gesture works on Contents, book and settings sheets, the menu over the player, voice and sleep controls, the Ask panel and the resume row above phone navigation. Dismissing the resume row leaves the tabs accessible. A pull on the playback controls hides them without changing playback. Tap to reveal them again.

A vertical start on the progress line dismisses the controls. A horizontal start owns the seek until release. Swipe vertically on the speed value to adjust speed. The directional remote uses Back, and keyboard users can use Escape. The gesture skips translation when Reduce Motion is enabled.

## Run the Playground

Run `tools/dev/playground.sh` for the fixture or to attach to an already running preview. For the real library on the development workstation, use

```sh
tools/dev/playground.sh --kavita
```

The launcher starts the private preview if needed. It requires `KAVITA_API_KEY` in the local, ignored `.env` and takes the Kavita origin from `WORDPERCH_DEV_KAVITA` or the existing development stack configuration. It can take time for the first catalog sync. **Kavita · Live** means the preview has its own reader and paired display. Select it to switch to the fixture. The preview uses the featured book for reader scenes. Set `WORDPERCH_PREVIEW_TITLE` before starting the private preview to request a different title.

The private WordPerch server binds to loopback port 18792. It keeps the database, preparation cache, key and temporary sessions under the ignored `.dev-stack-playground` directory. The desktop client can fetch the catalog, prepare books, record preview progress, report preview TV activity and use Ask. Notes, revisions and suggestion choices stay in the preview database. The filter blocks catalog changes and account edits. Export is unavailable in this preview. A process lock prevents two launchers from pairing and then deleting each other’s sessions. The Kavita key stays out of the client. Keep this directory, real covers and private screenshots out of Git and review artifacts.

On an explicit Ask or study request the preview can use an already installed, digest-pinned Qwen 2.5 3B model through Ollama on loopback. Set `WORDPERCH_PREVIEW_ASK=off` before launching the preview server to disable it. No cloud model or automatic download is configured. Without the model, Ask still offers structured book views and matching passages.

To keep a server across UI restarts, run these separately before launching the Playground. Stop the Python process to end the preview.

```sh
tools/dev/gradlew :services:server:installPlayground
nix shell nixpkgs#jdk17 -c python3 -I tools/dev/playground-library.py
```

UI edits reload automatically. If the reload agent reports a frozen class after changing the window code, restart just the Playground. The static renderer stays on the fixture. It checks remote focus before selecting a TV menu item.

## Verification

### Study review, December 12

The 2.0 review covers 533 sample captures across 115 scenes, including 65 study captures on five display profiles, plus 105 private Kavita-backed views and a separate check of the missing-history screen on each profile. The audit uses desktop Compose at 402×874, 874×402, 1194×834, 1440×900 and 1920×1080. New study examples use controlled answers and scores. The earlier plain and source-only examples exercise compatibility with the older server. The real library remains in the ignored preview directory.

For a reproducible subset using the repository fixture, run the following from the project root.

```sh
WP_LIVE=1 WP_PARITY_ONLY=recap,chapter-recap,explain,detail,quiz,quiz-feedback tools/dev/gradlew :ui:catalog:render
tools/dev/gradlew :services:server:test :shared:client:desktopTest :ui:screens:desktopTest :ui:kit:desktopTest
```

- Local HTTP checks used an isolated sample server, separate authenticated reader and paired-display sessions, and Ollama with Qwen 2.5 3B. The test moved a round between sessions, verified the saved question and checked a cache hit. Five of eight tested highlights received a paraphrase and three used exact source detail after validation. Two sample books shared some sentences. This small usability check used two books and does not establish general accuracy.
- Browser checks used production Kotlin/Wasm in Chromium on Linux. Android checks used a debug build, disposable API 36 phone and TV emulators with SwANGLE and Vulkan disabled, and ADB reverse to the sample server. A directional-key pass revealed an answer, marked it for review and completed the round. The TV emulator process later exited with status 134 after the captures. The cause is unresolved. This run does not verify sustained playback or long-session stability. Physical phones, tablets, remotes, speech quality and sustained animation performance need separate verification.
- The desktop, shared client, kit and server suites passed with one opt-in load test skipped. Astryx checks passed on the legacy JavaScript output. The Kotlin/Wasm Canvas output fails the Astryx component-usage check. No release artifacts are included in the review.

### Cross-device audit follow-up, December 12

The acceptance check is that the reader can complete each task from the first useful control. In particular, open **Page**, enter **Ask** and go Back. The same passage and controls should reappear. Start a passage note, rotate with the keyboard up, save and open Notes. Check that the text is in the list. A TV draft has a separate phone handoff. In Explain, a source-only response must identify itself. Practice should wait for a choice.

| Surface | Evidence from the follow-up |
| --- | --- |
| Desktop Compose | 468 fixture captures across 102 supported screens and states, plus 105 private captures from the local Kavita-backed WordPerch preview over loopback HTTP on port 18792. Portrait, landscape, tablet, web and TV sizes are below. This matrix uses rendered profiles. |
| Shared logic | 45 screen tests, 2 kit tests and 26 catalogue scenarios passed. The scenes ran in batches against the same compiled jars to isolate them from the live reload process. They exercise Page and Ask, book actions, note actions, drawer dismissal, focus and transport. |
| Android debug | Disposable API 36 emulators with SwANGLE and Vulkan disabled. Phone 1080×2400 and rotated, tablet 2560×1600, Android TV 1920×1080. ADB reverse to the isolated sample HTTP server on port 18793. The phone saved a note after rotation, tablet Back restored the passage and TV Select, Play/Pause and Back worked. |
| Web production | Chromium on Linux using the same HTTP sample server. Dragging a tab through four positions survived a reload. A recording of a library round trip at 1440×900 captured 34 opening and 32 return frames. The longest interval between motion samples was about 33 ms after the initial hold. This measures capture intervals only. |
| Progress | Rapid viewport changes can yield HTTP 409 with `reading_batch_too_early` for read ranges. The tracker retains the pending batch. Waiting in the second sample book produced accepted requests. This is separate from a saved-position conflict. |
| Boundaries | Structured answer screenshots use controlled responses. The event log can link to a source book when it has an ID, but contains no passage offsets. Physical remotes, actual speech, screen readers, system keyboards, notches and sustained device frame rates need hardware checks. No private gallery, sample database or distributable goes in Git. |

The Gradle Android debug and production Wasm builds passed. The legacy Astryx check passed in `dist`. The same doctor reports `built-astryx-usage` on the Compose canvas output, which has no Astryx JavaScript import. The local verification uses the Kotlin build, rendered Compose checks and Chromium. This review does not publish a release.

```sh
tools/dev/gradlew :ui:screens:desktopTest :ui:kit:desktopTest :apps:android:assembleDebug :apps:web-kmp:verifyWebDistribution
WP_LIVE=1 WP_PARITY_ONLY=phone-book-confirm,phone-landscape-book-confirm,phone-landscape-book-report,phone-book-report,phone-passage-note,phone-landscape-passage-note,phone-ask-return,phone-landscape-ask-return,web-ask-return,tablet-ask-return,phone-page-display,phone-landscape-page-display,phone-page-contents,phone-landscape-page-contents,phone-page-menu,phone-landscape-page-menu,phone-page-menu-layout,phone-landscape-page-menu-layout,tv-page-menu-layout,tv-focus-paused,tv-listen,tv-focus-menu,tablet-page-menu,web-page-menu,phone-focus-paused,phone-landscape-listen tools/dev/gradlew :ui:catalog:render
```

### Earlier verification by surface

| Surface | Build and transport | Checked |
| --- | --- | --- |
| Desktop | Compose Hot Reload, local HTTP on 18792 to the private WordPerch server backed by Kavita | Real catalog, cover rendering, Home, Library, book details and player scenes. Silent timing only. |
| Catalog | Desktop Compose with in-memory fixture | Phone 402×874, landscape 874×402, tablet 1194×834, web 1440×900 and TV 1920×1080. TV Display, Layout, More and Focus settings exercised with keys. |
| Android | Debug APK, API 36 emulators, ADB reverse to the local HTTP sample server on 18791 | Phone 1080×2400, tablet 2560×1600 and TV 1920×1080. Checked control layout and remote navigation. |
| Web | Production Wasm distribution served at `/reader/` on the sample server, headless Chromium | Playback, keyboard input, resizing to tablet and narrow phone, Library to book and browser Back. |

```sh
tools/dev/gradlew :ui:screens:desktopTest :apps:android:assembleDebug :apps:web-kmp:verifyWebDistribution
WP_LIVE=1 WP_PARITY_ONLY=phone-focus-paused,phone-landscape-listen,tablet-reader-controls,web-library,tv-focus-menu tools/dev/gradlew :ui:catalog:render
```

### December 12 checks

- The real Kavita-backed preview uses HTTP on 127.0.0.1 port 18792 with separate reader and TV sessions. Both notebook endpoints returned 200. The private preview began with no notes. No personal book content was used for the review artifacts.
- Write tests used an isolated copy of the sample server on port 18793. Android debug clients used ADB reverse from device port 18791. The API 36 phone emulator saved, tagged, pinned and edited a note, then restored the original and displayed all revisions. The tablet emulator showed the two-pane list and detail. The TV emulator navigated notes, canceled a seek, opened Ask by D-pad and moved the chapter timeline back one chapter.
- Chromium loaded the production Kotlin/Wasm app over HTTP at `/reader/`. A reordered tab survived reload. Ctrl+F and an exact tag narrowed the list. The local model selected Recall on the sample book. Reveal showed the quotation and Read in context opened that passage in Page.
- Phone touch checks covered spring return, dismissal from a handle and sheet body, scrolling the Display list, dismissing Contents and the quick menu, and changing speed. A vertical pull starting on the rail preserved the same paused word and position. Another drag across the rail changed position. On the tablet emulator, pulling down closed Display. TV checks covered the lower mode row and reaching Settings from Play.
- The desktop fixture rendered Notes on phone, landscape, tablet, web and TV, plus Review, note options and Personalize. These are Compose checks with the sample transport. The browser and Android builds use the actual HTTP API.
- The catalog asserts that Play is available on entry and that one Back returns from Focus or Listen to Home. The Android phone test checked that the initial wait left the checkpoint untouched. Play advanced the position, pausing saved it and reopening from Home restored the same word. A second run moved between Focus, Page, Focus and Listen with no change in the saved offset or revision. The phone resume row returned directly to Library. The browser used Space and Escape, and Android TV used Select and Back.
- On an unopened sample book, the phone stayed on the same first word through a ten-second checkpoint interval. The server still had no saved position after Back. Chromium also stayed on its first word until Space, then saved a position and returned Home on Escape.
- The OpenUI pass ran 80 tests with no skips or failures. These were two kit tests, 43 screens tests and 35 server tests for Ask and notes. The desktop catalog, Android debug APK and production browser distribution built. The catalog rendered 20 scenes covering all five sizes, including sign-in, loading, errors, settings, Notes, details and paused playback. The five book scenes ran again after staging the rows.
- The reader and notebook shared the three entry formats. In Chromium a card saved to the sample server, appeared in tag search and revealed its answer. On the phone emulator, switching formats preserved a draft. Swipe-down and Back both protected it. A sample note produced a local-model explanation and a source link. Saving the answer as a flashcard added a separate note. A different note beyond confirmed progress offered Read passage.
- The Android debug phone returned to Library during an opening and after a second selection. On the TV emulator a round trip via the second book produced identical library screenshots, including focus. A tablet QEMU process exited during capture. Restarting WP_Tablet with SwANGLE and Vulkan disabled let the tablet complete the same selection and return.
- Nine earlier Compose player scenes passed. The Astryx doctor passed all 28 checks on the legacy web app in `dist`. Running the same doctor on the Kotlin/Wasm distribution failed its Astryx import check. The shared Compose app does not use that JavaScript UI framework. The Wasm verification above used the Gradle production build and Chromium.

```sh
tools/dev/gradlew :ui:kit:desktopTest :ui:screens:desktopTest :services:server:test --tests '*Ask*Test' --tests '*Note*Test'
WP_LIVE=1 WP_PARITY_ONLY=phone-home,phone-library,phone-notebook,phone-note-review,phone-note-options,phone-book,phone-personalize,phone-sign-in,phone-errors,phone-loading,phone-landscape-book,phone-landscape-notebook,tablet-book,tablet-notebook,tv-book,tv-notebook,tv-focus-paused,web-book,web-notebook,web-settings tools/dev/gradlew :ui:catalog:render
```

### What the recordings showed

- The book selection recordings use the production Kotlin/Wasm app, the isolated HTTP sample server, Chromium with ANGLE on an RTX 3070 and viewport sizes of 1440×900 and 414×870. The Chrome DevTools Protocol supplied frames and timestamps. Encoding held each frame until the next timestamp. There was no speed change or motion interpolation. The larger capture was scaled to 1152×720.
- A fresh browser process captured 33 images for the first opening and 30 for the return. The largest interval between captured frames after the initial static hold was about 33 ms. Two phone-sized round trips captured 35 images going in and 31 going back each time, about 17 ms between consecutive motion frames. These are recording intervals on this workstation. They do not establish input latency or a frame-rate guarantee on hardware. Escape 130 ms after a selection returned to Library. The Android emulator with software graphics had much longer stalls.

- Touch testing caught a seek that would commit if a pointer moved vertically without also moving horizontally. The final Chromium run previewed a different word, moved straight up and released. The screenshots before and after cancellation had zero different pixels at 1440×900. A second drag committed a new position.
- The TV run previewed multiple phrases, canceled to the starting phrase, committed a separate seek, opened Settings and returned to its trigger. The Listen run covered hiding controls, revealing with a direction, seeking and pausing. The recordings show visual timing only.
- On the rotated phone, details keep Resume beside the artwork. The compact header takes over on scroll. A cross-device position choice now uses the top control area while playback is paused. It can also appear near the bottom of an unobstructed page.
- A TV round trip from Library initially lost focus, then exposed a clipped second-row caption. The focus target now stays in the grid while the artwork moves. Returning from books on the first and second rows preserved the selection and caption. Selecting Reading and sorting by Title also survived the trip to details and back.

The phone emulator exited twice and the TV emulator exited once with their original software graphics setup. The host recorded a QEMU failure on TV. I repeated the checks using the TV AVD and a disposable, read-only WP_Phone instance with `-gpu swangle -feature -Vulkan`. These debug emulators use software rendering and dropped frames under load. When several clients used the same sample edition, the server returned HTTP 409 on some reading-writer and range requests. The client has a separate path for renewing its reading lease. A separate run with a different sample book returned 200 or 204 for all observed reading-range requests. The position prompt waits for a pause or an unobstructed page and stays clear of Settings.

The checks do not establish physical TV rendering performance, iOS safe areas, native speech quality or screen reader behavior. Check those on hardware before release. No physical TV, stable reading service or approved image baseline was changed. Chapter recap generation and quiz work remain separate from this UI pass.
