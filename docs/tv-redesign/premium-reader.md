# WordPerch 2.0 experience goal

This handoff records the Kotlin implementation. For the Flutter port, use the [Playground guide](../../apps/flutter/README.md) and [client checks](../contributing/flutter-client.md). The Kotlin sources linked below refer to the shipping baseline.

Start with the [UI handoff](ux-lockdown-handoff.md) and [screen map](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/screens/README.md). The production screens live in `ui/screens`, with shared interaction and glass in `ui/kit` and springs in `ui/tokens`. The Playground mounts the same Compose screens.

**Make WordPerch feel like the Apple TV of reading.** A reader should recognize the same book, position and choices on every display. The artwork, type, light and movement should make the next action clear. Respect how much information each display can show and which inputs are available.

Use these checks when reviewing a change.

- Start at sign-in, recover from an error, find a book, open it and return. Keep the same shelf, selection, cover and scroll position. Show immediate feedback on a slow connection.
- Read, listen, pause, seek and leave. Never start playback by opening a book. Hide controls without hiding the way back. Preserve the position and respect the reader’s display preferences.
- Save a thought, explain its passage, practice it and follow its source back to the book. Keep writing available without a model. Use OpenUI for structure where it helps the reader act on an answer.
- Check a small phone, landscape phone, tablet, desktop browser and TV. Try touch, keyboard and a directional remote, including rapid Back, reduced motion, solid controls, large text and a visible keyboard. Look at the moving transitions as well as the finished frames. `:ui:catalog:renderMotion` records the shelf, book and reader transitions frame by frame and checks them against the [motion standard](motion-standard.md). Verify safe areas, frame pacing and assistive input on actual hardware before claiming parity.

## Try the player

Start at **Focus**. Change device without changing the selected scene. **Focus and Listen always open paused**, including when you resume a book, switch modes or follow a shortcut. The saved word appears immediately. Press Play to begin. In Focus the chapter, title and controls fade away, leaving the word, alignment ticks and a thin progress line. Pausing brings the controls back without shifting the word. The cover and paused sentence are optional under Personalize. The position of the highlighted letter is measured in the selected typeface.

| Input | What to try |
| --- | --- |
| Phone | Tap to play or pause, swipe to skip a sentence, drag vertically on the right edge to change speed. Try the same actions in landscape. |
| Tablet and desktop | Use the centered transport, the speed control, More and Display. In a browser use Space to toggle playback and Left or Right to move by sentence. Page keeps keyboard scrolling. |
| TV | Press Select to start or pause. Left and Right step back or ahead in every mode. Down brings the bar, pausing Focus. From Play, three steps right reach More and four reach Display. Back closes a submenu before the whole menu and returns focus to its trigger. In the Playground use arrows, Enter and Escape. |

Back leaves the reader in one step and returns to the screen that opened it, from every mode and with the bar showing ([one player](player-consistency.md)). An open menu or a seek preview gets the first Back. A fresh reader starts in **Page** unless they chose a different default. An explicit book preference takes priority. Change from Focus to Page and back without scrolling. The exact word should survive, even in the middle of a paragraph. Changing mode records the preference for this book and reader on the device. Direct links to passages open Page. After you start playback, Focus and Listen offer a ten-second continuation at chapter boundaries. The desktop preview times a silent voice locally. Native narration depends on the installed voice and browser support.

### Steps between modes

`tests/integration/player_flow.py` measures these in the production web build (Chromium desktop and WebKit at phone size). It fails if playback starts on its own. December 13, 2026:

| Transition | Actions |
| --- | --- |
| Home to the book, in its chosen mode | 1 |
| Page to Focus or Listen (show the controls, pick the mode) | 2 |
| Focus to Listen, or either to Page | 1 |
| Play, and pause | 1 each |
| Focus or Listen to Home (Back, or Escape on desktop) | 1 |
| Open and dismiss Display over a paused player | 1 each, and playback stays paused |

Opening a book, resuming it from Home, reloading the browser, switching modes and closing a menu never start playback. A browser reload or saved link to a book opens the mode chosen for it, still paused. Only links to a passage open Page. While Focus or Listen is up, the page underneath is hidden from screen readers.

The mode switch grows with the system text size, up to a third of the space between Back and More. Past that the labels stop growing, so they never truncate. The `focus-large` and `listen-large` render scenes check that Back, Play, the three modes, More and Display stay inside the safe area without overlapping. They run on a phone in both orientations, a tablet, the web and TV.

Device differences:

- **TV.** The TV draws on a fixed 1920-unit canvas, so the system text size doesn't change the player. A remote moves between controls instead of tapping, and Select plays or pauses.
- **TV mode changes.** Page to Focus starts at the top paragraph on screen, not a word inside it. A round trip without scrolling keeps the exact word.
- **Phone.** Page shows its toolbar after a tap. Desktop and tablet show it all the time.
- **Large-text footer.** At 2× text on a portrait phone, Listen's "time left" footer can still shorten with an ellipsis. The essential controls don't.

Physical checks stay with #4 (phones), #5 (Android TV remote) and #6 (iPhone Safari).

On Home, open the featured cover, return, then open Library. Check the cover transition, title wrapping, filter counts, sorting, and returning to a shelf. On the phone, the resume strip appears when the main action scrolls out of sight. Tap its title to open the book directly. Back should return to the same shelf. Reduce Motion and solid controls are available in accessibility settings.

## Navigation, Notes and Ask

Open **Personalize** in the Playground or use **Settings → Personalize** in the app. Pick Home, Library or Notes as the opening screen. Choose **Arrange tabs** and drag a tab across the preview or use the arrows. Check that the navigation and order list agree after a reload. Turn labels off, try compact player controls or hide the paused sentence, cover or ambient color. The switches vary with the device. A portrait phone uses one floating bar for tabs and the optional resume row. A short landscape phone moves the tabs to the side and leaves the bottom edge clear. Book actions, feedback and full-screen editing hide the app bar. On TV, directional focus stays visible without a pointer. The touch player puts Back and More at the edges, with the reading modes between them, and Display at the end of the bar below ([one player](player-consistency.md)). The title and transport sit directly on a soft fade above a thin timeline. On TV the book title and playback actions share a row above the track. The mode choices sit below it.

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

The [motion standard](motion-standard.md) sets the measurable limits for this transition and how they are checked. The target durations after measuring the destination are 490 ms to open and 390 ms to return. The first 64 ms of an opening have their own animation step to keep initial layout from skipping the lift. The title follows the cover. Series and chapter rows begin layout 48% of the way through and rise into place over the remaining time. If the destination disappears, a bounded wait lets navigation finish. Opening and leaving the reader crossfades over 180 ms. Reduce Motion skips the transfer and crossfades shelf and book instead. Check the launch and return separately, including TV focus and cold loads.

### Mobile Page drawers

Open **Page, display** or **Page, contents** in the Playground. The phone drawer extends to the bottom edge, with its controls above the safe inset. On a landscape phone with enough width, it sits at the trailing edge and leaves the page visible beside it. Tap outside, choose Close, use Back or Escape, or swipe down. The first tap must never open More, switch modes or move the page. Both touch entry points open the same drawer with **Text** and **Layout**. TV keeps its remote menu with **More display settings**.

In Display, change a theme or text size, switch to Layout and scroll to the last control if needed. Drag down on the title while the list is scrolled. In Contents, switch between Chapters and Bookmarks without moving the tabs. Open a chapter and use **Back to Chapter** above the progress bar to return to the previous paragraph. The sample server supports bookmark changes. The live Kavita preview restricts writes, including bookmark changes.

The phone catalog checks tap outside each drawer, verify that the page controls are hidden while open and check that Page returns on dismissal. Run them with the phone in both orientations.

```sh
WP_LIVE=1 WP_PARITY_ONLY=phone-page-display,phone-page-contents,phone-landscape-page-display,phone-landscape-page-contents tools/dev/gradlew :ui:catalog:render
```

### Swipe down to dismiss

Pull the Display handle or pull down from the top of its list. Scroll a long list back to the beginning first. A short pull settles back, and a deliberate swipe or downward flick closes the panel. The same gesture works on Contents, book and settings sheets, the menu over the player, voice and sleep controls, the Ask panel and the resume row above phone navigation. Dismissing the resume row leaves the tabs accessible. A pull on the playback controls hides them without changing playback. Tap to reveal them again.

A vertical start on the progress line dismisses the controls. A horizontal start owns the seek until release, and a tap shows the chapter's and the book's progress for a moment ([One player](player-consistency.md#progress)). Swipe vertically on the speed value to adjust speed. The directional remote uses Back, and keyboard users can use Escape. The gesture skips translation when Reduce Motion is enabled.

## Run the Playground

Run `tools/dev/playground.sh` for the fixture or to attach to an already running preview. For the real library on the development workstation, use

```sh
tools/dev/playground.sh --kavita
```

The fixture uses sample artwork. Set `WORDPERCH_PREVIEW_COVERS` to an absolute directory to opt in to local cover files for the fixture.

The launcher starts the private preview if needed. It requires `KAVITA_API_KEY` in the local, ignored `.env` and takes the Kavita origin from `WORDPERCH_DEV_KAVITA` or the existing development stack configuration. It can take time for the first catalog sync. **Kavita · Live** means the preview has its own reader and paired display. Select it to switch to the fixture. The preview uses the featured book for reader scenes. Set `WORDPERCH_PREVIEW_TITLE` before starting the private preview to request a different title.

The private WordPerch server binds to loopback port 18792. It keeps the database, preparation cache, key and temporary sessions under the ignored `.dev-stack-playground` directory. The desktop client can fetch the catalog, prepare books, record preview progress, report preview TV activity and use Ask. Notes, revisions and suggestion choices stay in the preview database. The filter blocks catalog changes and account edits. Export is unavailable in this preview. A process lock prevents two launchers from pairing and then deleting each other’s sessions. The Kavita key stays out of the client. Keep this directory, real covers and private screenshots out of Git and review artifacts.

On an explicit Ask or study request the preview can use an already installed, digest-pinned Qwen 2.5 3B model through Ollama on loopback. Set `WORDPERCH_PREVIEW_ASK=off` before launching the preview server to disable it. No cloud model or automatic download is configured. Without the model, Ask still offers structured book views and matching passages.

To keep a server across UI restarts, run these separately before launching the Playground. Stop the Python process to end the preview.

```sh
tools/dev/gradlew :services:server:installPlayground
nix shell nixpkgs#jdk17 -c python3 -I tools/dev/playground-library.py
```

UI edits reload automatically. If the reload agent reports a frozen class after changing the window code, restart just the Playground. The static renderer stays on the fixture. It checks remote focus before selecting a TV menu item.

See the [verification record](../v2.0/IMPLEMENTATION_STATUS.md) and the [original design review](https://github.com/StevenBuglione/wordperch/blob/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/tv-redesign/premium-reader.md#verification) for earlier device findings.
