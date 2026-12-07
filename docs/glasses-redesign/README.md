# Wordperch on the glasses

Start with the [before-and-after gallery](comparison.html) or the [PDF](comparison.pdf). The first four PDF pages show the dashboard, playback, an agent choice and a note correction. The remaining pages pair all 81 earlier frames with their redesigned destinations and show the additional states. Each section has a PDF bookmark.

## What to look at

| Interaction | Expected behavior | Review |
| --- | --- | --- |
| Resume from the dashboard | The compact and expanded widget show the gateway-tracked edition’s cover. Changing editions changes the jacket. A book without artwork clears the image. | [Widget](comparison.html#widget-card) · [Change book](comparison.html#widget-other) · [Missing cover](comparison.html#widget-empty) |
| Play and pause | Only one word is visible during playback, including when Jeff listens. Pause reveals the book, chapter, speed, separate percentages and remaining times. | [Play with Jeff](comparison.html#play-listening) · [Pause](comparison.html#reader) · [Recorded R1 interaction](journeys/pause-play-pause.webp) |
| Read a passage | The selected word is underlined inside continuous text. Arrow or ring scroll moves by one word. Tap starts there. | [Passage](comparison.html#passage) · [Live size preview](comparison.html#size) |
| Browse and open a book | Browse titles, authors, genres and downloaded editions. The first-open sequence retains its title and destination as received bytes advance, then shows preparation, saving and opening. | [Shelves](comparison.html#library) · [Opening](comparison.html#transfer) · [Interrupted](comparison.html#interrupted) |
| Ask for a book | A partial match can prompt for clarification. Voice and R1 select the same candidate and continue to the requested chapter and speed. | [Clarification](comparison.html#clarify) · [Edition detail](comparison.html#edition-alice) |
| Work on a note | Read the thought, original wording and source. Inspect a suggested factual correction, accept it or keep your words. A comparison can open either source. | [Correction](comparison.html#note-review) · [Compare](comparison.html#compare) · [Full note](comparison.html#full-note) |
| Quiz or discuss a chapter | Choose difficulty and model, answer, inspect a quotation, and return to the answer. Explicit discussion and conversation history have dedicated views. | [Quiz](comparison.html#quiz) · [Evidence](comparison.html#quiz-source) · [History](comparison.html#history) |

## Try the walkthrough

Open the [interactive simulator mirror](http://127.0.0.1:5281/simulator/glasses/). Up and Down scroll, Enter taps, Escape goes back and M opens Quick actions. The dropdown jumps to individual states. In an official Even simulator, open the [native entry](http://127.0.0.1:5281/simulator/glasses/?native=1). The host menu’s Quick actions entry opens Wordperch’s menu. To start the local preview server in a future session, run `npm run dev -- --host 127.0.0.1 --port 5281` from the project.

1. Type **Open Fiction to chapter two and set the speed to 390**. The sample shelf has two fiction books. Say **the second one** in the text field or choose Alice with the ring. The paused reader opens *The Pool of Tears* at 390 WPM.
2. On *The Quiet Coast*, type **Take a note: I counted six boats**. Choose **Talk it through**. The source says seven. Choose **Use seven**, then open **Original dictation** to inspect the difference.
3. Type **Compare my note with the passage**. Open the thought or source, then use Back. A short speed command while playing keeps the word on screen.
4. Browse **By author → Morgan Hale → An Atlas of Tides** to open the uncached sample book. Watch bytes advance. Cancel partway to return to the previous reading position.

## Typography and evidence

Stable headings use bundled Figtree Semibold at 32 px, measured down to fit. Static choices, evidence and notes use 23 px Figtree with a heavier focused row. Passage text uses 24 px Figtree Regular. Stock text handles live meters, host menus and widget labels. The existing styled reading word retains its focus letter at up to 400 WPM. Above 400 WPM, playback uses the firmware font. The two static text regions are tiled within the SDK’s bitmap limits.

The gallery contains **103 after states** across eight sections. Its images are native 576 × 288 simulator framebuffers, with the compact widget projected at its 352 × 288 size. The widget projections use the checked-in widget layout and binding data. The separate official phone widget compositor and physical optics still require a device check. The Alice jacket comes from the illustrated Standard Ebooks edition, The Quiet Coast uses a sample jacket, and the Atlas sample has no artwork. [Original audit](../glasses-audit/README.md) · [Alice’s Adventures in Wonderland](https://standardebooks.org/ebooks/lewis-carroll/alices-adventures-in-wonderland/john-tenniel)

The production glasses renderer was also exercised independently with conflicting title, status and assistant fields supplied during playback. The only lit pixels belonged to the word, and the paused frame was identical after returning. [Production paused](verification/paused.png) · [Production styled](verification/styled.png) · [Production fast](verification/fast.png) · [After pausing again](verification/restored.png)

## Private beta 0.2.20

The release package shares its glasses renderer with the reviewed layouts. It uses real catalog and chapter data, download bytes, note revisions and gateway responses. The gallery above documents the original design review using its disposable catalog. These newer screenshots come from the production entry point running in the Even simulator. An imported EPUB was closed and reopened before simulated R1 input drove playback, changed speed, browsed the author shelf and opened an edition.

[Paused reader](verification/0.2.20/paused-again.png) · [Playback](verification/0.2.20/playing1.png) · [Quick actions](verification/0.2.20/quick.png) · [Reading controls](verification/0.2.20/controls.png) · [Shelves](verification/0.2.20/library.png) · [Browse](verification/0.2.20/browse.png) · [Edition](verification/0.2.20/edition.png)

Stable screens render locally bundled Figtree. Playback keeps its dedicated word renderer. The compact and expanded widgets use the gateway’s cover for the current edition. A local-only file needs a gateway-tracked edition for its cover to appear on the dashboard.

Jeff can clarify editions, operate the glasses controls, and build a discussion from labeled sections with source quotations. The gateway preserves original dictation, automatically applies light editorial changes, and saves factual corrections separately for review. The glasses and phone both expose that review. [Phone edition chooser](verification/phone-choice.png) · [Phone draft review](verification/phone-draft.png)

Device acceptance for this release includes a five-minute iPhone lock with G2, R1 and AirPods, a first download, and an offline note followed by a vault edit. Optical contrast, Bluetooth delivery at 505 WPM, and audible response timing require the physical glasses. [Implementation and acceptance plan](../assistant-redesign-plan.md)
