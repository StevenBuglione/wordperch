# Wordperch glasses review

Open the [visual review PDF](review.pdf) for the before-and-after walkthrough and the [complete implementation plan](../assistant-redesign-plan.md) for the agent, UI, sources, notes, rollout and acceptance tests.

This review contains **79 current plugin screenshots**, **two dashboard widget projections**, **two recorded current journeys and one proposed motion study**, **seven ImageGen boards** and **nine proposed layouts rendered by the stock SDK in the simulator**.

### Watch the current interaction

- [Browse by author with R1](journeys/browse-authors.webp) shows scrolling, opening an author, selecting the next result and returning through the same hierarchy.
- [Open a book for the first time](journeys/first-open.webp) shows the selected catalog result, the first bytes, measured transfer progress and the resulting reader. These animated WebP files play in a browser. Timing reflects the local fixture and desktop simulator.

- [Watch the proposed first-open sequence](journeys/proposed-first-open.webp). An R1 tap opens the chosen edition, the SDK updates transfer text while the jacket stays in place, then a paused 56 px reading word appears. Transfer values in this design study are scripted.

### Capture method and coverage

The working tree identifies itself as 0.2.19. This audit mounted the existing app and SDK renderer in the official Even Hub Simulator 0.9.5 with SDK 0.0.16. Its native screenshot endpoint returned 576 × 288 RGBA PNGs. Transparent pixels were composited over black. Sources were an isolated local catalog, generated EPUBs, controlled note revisions and deterministic model responses. No personal book, voice recording or vault was needed.

The atlas follows the app’s rendering branches and every named reader/browsing menu command, including both available menu endings. Live means the running app produced the screenshot. An emitted-frame replay redisplays a transient frame actually published by the app. Notebook fixtures use the production notebook state machine and renderer with controlled passage, model and sync data. The display retry uses a deliberately rejected bridge image update. For real input and elapsed transitions, use the two recordings.

The compact and expanded widgets are projections of the existing declarations using the bundled sample data. The compact projection is cropped to 352 × 288. Official dashboard hosting, optical readability, Bluetooth timing, AirPods audio, lock-screen suspension and widget freshness require device validation. Capture families cover distinct navigation and display layouts. Text permutations, every possible provider error, and OS settings/permission sheets are outside the plugin atlas. [Official simulator scope](https://github.com/even-realities/everything-evenhub) · [Official Widget preview](https://hub.evenrealities.com/docs/build/widgets)

### Native design studies

These nine static sketches were sent through SDK page, text and bitmap containers. A generated jacket was reduced to 96 × 144. The 56 px word uses the app’s own focus-letter renderer. A successfully drawn sketch establishes layout fit. Measurements of action completion, audio and physical word rate are reserved for the implementation gates.

- [Edition preview with cover](native-studies/74-proof-edition.png)
- [Continuous transfer view](native-studies/75-proof-progress.png)
- [Only the 56 px reading word](native-studies/76-proof-reader.png)
- [Jeff listening on the paused reader](native-studies/77-proof-assistant.png)
- [Return from evidence to question](native-studies/78-proof-passage.png)
- [A grounded note correction](native-studies/79-proof-note.png)
- [Focused chapter question](native-studies/80-proof-quiz.png)
- [Books by the chosen author](native-studies/81-proof-library.png)
- [Define a word in context](native-studies/82-proof-inline-lookup.png)

## Reading and the exact word

The strongest screen is already the simplest: the playing word stands alone. Pausing adds useful time estimates, but Browse words splits one sentence into three distant regions.

Keep the central word stable between play and pause. Offer continuous prose with one focus mark. Scrolling selects a word or previews a setting. Tap starts at the selected token. Above 400 WPM the native font takes over.

[Open the six-frame ImageGen board](proposals/reader.png) · Native studies: [Only the 56 px reading word](native-studies/76-proof-reader.png), [Return from evidence to question](native-studies/78-proof-passage.png)

| Current capture | How it was captured | Planned change |
| --- | --- | --- |
| [Paused reader and time remaining](captures/02-reader-paused.png) | Running app | Keep both time estimates while reserving room for Jeff. |
| [Styled playback at 40 px](captures/07-reading-styled.png) | Captured app frame, replayed | Preserve the single-word playing surface. |
| [Styled playback at 56 px](captures/73-word-56.png) | Captured app frame, replayed | Verify the styled focus letter at the chosen size. |
| [Browse words in context](captures/03-browse-words.png) | Running app | Read the full sentence with an anchored focus mark. |
| [Chapter contents](captures/04-contents.png) | Running app | Make the current chapter distinct from the focused destination. |
| [Speed adjustment](captures/05-speed.png) | Running app | Show the new speed at every scroll step. |
| [Entering fast mode at 410 WPM](captures/54-fast-transition.png) | Running app | Explain the native-font transition once. |
| [Firmware-font playback](captures/55-fast-reading.png) | Captured app frame, replayed | Keep decorative transfers out of the word stream. |
| [Text-size preview at 40 px](captures/06-size.png) | Running app | Preview the same size and word style used by playback. |
| [Text-size preview at 56 px](captures/72-size-56.png) | Running app | Make the size preview visibly match paused and active text. |

## Finding a book

The first real result can read 2/3. Back consumes row one, titles lack edition metadata, and Downloaded occupies an entire second library page.

Use Continue, Browse and Downloads. Under Browse, offer Titles, Authors and Genres. Keep the focused row visible while scrolling; show title, author, language and available artwork when an edition needs confirmation.

[Open the six-frame ImageGen board](proposals/library.png) · Native studies: [Books by the chosen author](native-studies/81-proof-library.png), [Edition preview with cover](native-studies/74-proof-edition.png)

| Current capture | How it was captured | Planned change |
| --- | --- | --- |
| [Library home](captures/08-library.png) | Running app | Make Downloads reachable at the root. |
| [R1 scroll moves focus](captures/09-library-focus.png) | Running app | Keep the cursor visible during a moving list window. |
| [Final library page](captures/19-library-second-page.png) | Running app | Use a sliding window to avoid the orphan row. |
| [Title index](captures/13-titles.png) | Running app | Give the letter index a clear parent breadcrumb. |
| [Books under a letter](captures/14-title-books.png) | Running app | Keep edition preview one tap away. |
| [Author index](captures/10-authors.png) | Running app | Count selectable authors within the visible list. |
| [Books by one author](captures/11-author-books.png) | Running app | Show the edition details that distinguish similar books. |
| [R1 Back restores the author](captures/12-author-back.png) | Running app | Restore the author by ID when returning. |
| [Genre index](captures/15-genres.png) | Running app | Follow the same focus and counting rules as Authors. |
| [Books in a genre](captures/16-genre-books.png) | Running app | Show enough metadata to recognize each book. |
| [Recently read](captures/17-recent.png) | Running app | Lead Continue with the most recent exact position. |
| [Downloaded books](captures/18-downloads.png) | Running app | Show offline availability on the same title everywhere. |
| [Cached title index](captures/64-cached-catalog.png) | Running app | Tell the wearer which shelf is available offline. |
| [Empty downloads](captures/68-no-downloads.png) | Running app | Explain how to make a book available offline. |
| [Empty recent history](captures/69-no-history.png) | Running app | Direct the wearer to a first title. |

## Searching and opening

Progress exists today. Cache lookup, request, transfer, parse, save and open each replace the heading. Failure keeps the title but gives little context about the destination.

Keep the chosen book and chapter in one place. Update a measured progress field, then a named preparation step. Retain the choice after interruption. Let the wearer refine a voice search without leaving the results.

[Open the six-frame ImageGen board](proposals/transfer.png) · Native studies: [Continuous transfer view](native-studies/75-proof-progress.png)

| Current capture | How it was captured | Planned change |
| --- | --- | --- |
| [Listening for a book](captures/20-voice-listen.png) | Running app | Show what was heard and allow a correction. |
| [Search in progress](captures/23-voice-searching.png) | Captured app frame, replayed | Keep previous reading position while search runs. |
| [Two matching titles](captures/22-voice-results.png) | Running app | Count the two actual books as 1 and 2. |
| [No search matches](captures/21-empty-search.png) | Running app | Retain the query and offer Try again. |
| [Voice search unavailable](captures/24-voice-error.png) | Running app | Offer another attempt or cached browsing. |
| [Checking for an offline copy](captures/27-check-cache.png) | Captured app frame, replayed | Pin the book identity during cache lookup. |
| [Request sent](captures/28-requesting.png) | Captured app frame, replayed | Show an indeterminate state until bytes arrive. |
| [Measured transfer at 83%](captures/47-transfer-midway.png) | Captured app frame, replayed | Show measured bytes and retain the target chapter. |
| [All bytes received](captures/29-downloading.png) | Captured app frame, replayed | Keep preparing until chapters can actually open. |
| [Preparing chapters](captures/30-preparing.png) | Captured app frame, replayed | Name the work once the bytes have arrived. |
| [Saving the offline copy](captures/31-saving.png) | Captured app frame, replayed | Distinguish local persistence from reading readiness. |
| [Opening the reader](captures/32-opening.png) | Captured app frame, replayed | Confirm the destination once it is displayed. |
| [Interrupted download](captures/25-download-error.png) | Running app | Keep the destination and offer Retry or Return. |
| [Reader after retry](captures/26-opened-download.png) | Running app | Confirm the book and actual destination after display. |

## Capturing and keeping a thought

Dictation shows the attached passage. The local save is clearly acknowledged. A synced detail leads with “Updated in vault”; the list uses the opening of the body as its title.

Save the thought first, then let Jeff title and polish it. Keep the passage, exact position, original words and vault revision. Ask about a factual discrepancy and keep the reader’s interpretation. Make local, pending and synced states distinct.

[Open the six-frame ImageGen board](proposals/notebook.png) · Native studies: [A grounded note correction](native-studies/79-proof-note.png)

| Current capture | How it was captured | Planned change |
| --- | --- | --- |
| [Opening the note microphone](captures/57-opening-microphone.png) | Captured app frame, replayed | Distinguish microphone setup from actual recording. |
| [Recording a note with a passage](captures/51-dictation.png) | Running app | Attach the passage at recording start. |
| [Hands-free dictation](captures/85-note-handsfree.png) | Running app | Indicate listening and the exact finish gesture. |
| [Saved on iPhone](captures/52-dictation-saved.png) | Running app | Preserve this honest local-write acknowledgement. |
| [No audio received](captures/53-dictation-empty.png) | Running app | Keep the anchor available for another recording. |
| [Empty notebook](captures/34-notebook-empty.png) | Notebook module with fixture | Offer first-note capture when a book is open. |
| [Notebook scoped to a book](captures/87-book-notebook.png) | Notebook module with fixture | Label book scope and offer the whole notebook. |
| [Notebook with a saved thought](captures/35-notebook.png) | Notebook module with fixture | Show the thought’s title, chapter and save state. |
| [Externally edited note](captures/36-note-detail.png) | Notebook module with fixture | Give the note its own title and put revision status below. |

## Chapter boundaries and quizzes

The chapter break offers Next, Review and Quiz. Question, answers and evidence share one narrow text block. After answering, scrolling can change only the footer action.

Keep the question primary and the selected answer visible. Identify the result and its source separately. Open the exact supporting passage and return to the same question. Keep difficulty, provider and continuation reachable.

[Open the six-frame ImageGen board](proposals/quiz.png) · Native studies: [Focused chapter question](native-studies/80-proof-quiz.png)

| Current capture | How it was captured | Planned change |
| --- | --- | --- |
| [End of a chapter](captures/37-chapter-break.png) | Notebook module with fixture | Keep Next chapter, Review and Quiz at the boundary. |
| [End of the final chapter](captures/38-end-book.png) | Notebook module with fixture | Offer Finish book and retain source navigation. |
| [Quiz setup](captures/39-quiz-setup.png) | Notebook module with fixture | Keep model and difficulty reachable beside Start. |
| [Select difficulty](captures/40-difficulty.png) | Notebook module with fixture | Distinguish the stored setting from current ring focus. |
| [Select AI model](captures/41-models.png) | Notebook module with fixture | Separate the server default from explicit model choices. |
| [More configured models](captures/83-models-more.png) | Notebook module with fixture | Keep every configured model reachable on later pages. |
| [Preparing the quiz](captures/42-quiz-wait.png) | Notebook module with fixture | Keep cancellation local and retain quiz settings. |
| [Question and choices](captures/43-quiz-question.png) | Notebook module with fixture | Allocate the most space to the question and focused answer. |
| [Correct answer and quotation](captures/84-quiz-correct.png) | Notebook module with fixture | Make the source inspectable even after a correct answer. |
| [Wrong answer and quotation](captures/44-quiz-answer.png) | Notebook module with fixture | Explain the correction and link its real evidence. |
| [Continue reading selected](captures/45-quiz-continue.png) | Notebook module with fixture | Keep the focused follow-up action in the main view. |
| [Grounded response unavailable](captures/46-quiz-error.png) | Notebook module with fixture | Offer Retry and Return with the passage intact. |
| [Quiz with no open book](captures/70-needs-book.png) | Running app | Offer to choose a book and continue the original request. |

## Jeff and the dashboard

A short command can stay in the reader. The status joins its existing footer. Dedicated discussion and conversation history use the same broad layout, even though the wearer is doing different things.

Give listening a small reserved space. Dedicate a view to history, discussion or a requested source comparison. Announce action completion after it lands. Make the widget a glanceable continuation, with recent titles in Expanded.

[Open the six-frame ImageGen board](proposals/jeff.png) · Native studies: [Jeff listening on the paused reader](native-studies/77-proof-assistant.png)

| Current capture | How it was captured | Planned change |
| --- | --- | --- |
| [Jeff listening in the reader](captures/61-listening.png) | Running app | Reserve space for readiness and speech detection. |
| [Inline speed confirmation](captures/56-command-result.png) | Captured app frame, replayed | Use a bounded acknowledgement beside the reader. |
| [Inline microphone permission issue](captures/48-mic-permission.png) | Running app | Use a short inline state with an actionable detail view. |
| [Listening for a dedicated conversation](captures/89-dedicated-listening.png) | Captured app frame, replayed | Keep the ready cue tied to the active microphone. |
| [Preparing a chapter review](captures/88-review-preparing.png) | Captured app frame, replayed | Name the actual source work in progress. |
| [Dedicated chapter review](captures/50-chapter-review.png) | Running app | Use dedicated discussion after an explicit request. |
| [Review with too little text](captures/86-review-too-early.png) | Captured app frame, replayed | Explain how much more to read or offer another action. |
| [History with microphone issue](captures/49-history.png) | Running app | Keep written history usable when the mic is unavailable. |
| [History with follow-up available](captures/62-history-follow-up.png) | Running app | Focus a dated conversation with its source position. |
| [Compact widget layout](widgets/65-widget-card.png) | Widget layout projection | Prioritize book and chapter within the 352-pixel card. |
| [Expanded widget layout](widgets/66-widget-expanded.png) | Widget layout projection | List recent titles and identify the configured shortcut. |

## Resume, shortcuts and recovery

Cold launch, an empty library and a failed display have different recovery needs. Without an active book, opening Contents can leave the wearer on Library without an explanation.

Restore the last exact word first. If unavailable, show the cached choices and a direct retry. Keep the host menu as a reliable route to the main actions. Preserve the return position for lookups and failures.

[Open the six-frame ImageGen board](proposals/recovery.png) · Native studies: [Define a word in context](native-studies/82-proof-inline-lookup.png)

| Current capture | How it was captured | Planned change |
| --- | --- | --- |
| [Finding the last book](captures/00-resume-lookup.png) | Captured app frame, replayed | Keep a meaningful last-known title when available. |
| [First use with no saved book](captures/01-resume-empty.png) | Captured app frame, replayed | Offer Browse and Search as first actions. |
| [Last position unavailable](captures/67-resume-unavailable.png) | Running app | Offer cached reading while the gateway recovers. |
| [Contents requested without a book](captures/71-contents-without-book.png) | Running app | Explain the missing prerequisite and retain the request. |
| [Host menu over a transfer](captures/33-ring-menu.png) | Running app | Keep host-owned interaction boundaries explicit. |
| [R1 reading menu](captures/58-menu-reading.png) | Running app | Group commands by reading task and preserve shortcuts. |
| [More reading commands](captures/59-menu-reading-more.png) | Running app | Keep less frequent actions accessible by name and ring. |
| [Menu while browsing](captures/60-menu-browsing-more.png) | Running app | Return to the same book and word after browsing. |
| [Display paused after a rejected update](captures/63-display-retry.png) | Injected bridge failure | Retry the exact word and preserve reading position. |

### Verification sources

[Glasses renderer and bridge](../../src/glasses.ts) · [R1 action inventory](../../src/events.ts) · [Library views](../../src/glasses-library.ts) · [App display and transfer states](../../src/app.ts) · [Notebook and quiz states](../../src/notebook-reader.tsx) · [Assistant views](../../src/reading-assistant.ts) · [Widget layout](../../public/widget/layout.json) · [Official simulator capture API](https://www.npmjs.com/package/@evenrealities/evenhub-simulator)
