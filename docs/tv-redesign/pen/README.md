# Wordperch TV design review

The [Notebooks](http://127.0.0.1:8246/#Notebook), [Boards](http://127.0.0.1:8246/#Boards) and [Library](http://127.0.0.1:8246/#Library) views use the private local snapshot when it is present. The redesign is a read-only desktop review at TV resolution. It preserves the saved words and chapter quotes, shows the source attached to a board, and keeps standalone artwork separate from book-linked material. Notes use unique title matches for book grouping. The note keeps its original edition, chapter and passage.

Use the arrow keys and Enter to browse, Esc or Backspace to return. Try opening a book notebook, reading its attached passage, filtering Boards by type, stepping through a recap and selecting a person in a relationship map. Every book can be opened, including those without saved notes or visuals.

### Refresh the private design

From this directory, run the following with the HTTPS address and trusted CA of your gateway. The script uses the same read endpoints as Android TV. It prepares all editable Pen frames and exports covers and illustrations with ImageMagick. The generated document, media, search index and rendered screen images live under the ignored `local-library/` directory.

```sh
python snapshot.py "$WORDPERCH_GATEWAY" --ca "$WORDPERCH_CA"
cd local-library
mkdir -p frames
pen interactive --in Wordperch-Kavita.pen
```

From the Pen prompt export the frames, substituting the absolute output directory. Open `local-library/Wordperch-Kavita.pen` in Pen to edit the private layouts.

```js
execute({ input: "const pages = Get(Pages()[0].id, {depth:1}).children; Export(pages.map(p=>p.id), 'webp', '/absolute/path/to/local-library/frames', {scale:1,quality:88})" })
```

### Original design document

Open [Wordperch-TV.pen](Wordperch-TV.pen) with the Pen editor. It contains 48 editable 16:9 boards and the five original artwork files in [assets](assets). The target is the Sony Android TV. The layout uses the Apple TV conventions of edge-to-edge artwork and directional focus. Selecting a book or character on the TV preserves the word where the reader paused on G2. Voice input stays on the glasses. [Apple’s tvOS design guidance](https://developer.apple.com/design/human-interface-guidelines/designing-for-tvos) · [Focus and selection](https://developer.apple.com/design/human-interface-guidelines/focus-and-selection/)

![Wordperch home with a bookmark on Chapter 4 and the preceding chapter’s recap, cast, quiz and notebook](frames/c38LJR.webp)

## Previous sample review

To open the original fictional flow, use [sample mode](http://127.0.0.1:8246/?sample=1).

### Try the remote

Serve this directory with `python3 -m http.server 8246 --bind 127.0.0.1` and open [the local review](http://127.0.0.1:8246/). Use the arrow keys to focus, Enter to select and Esc or Backspace to go back. Pointer input also works. Review controls in the lower corner opens specific failure scenarios and resets the fixture.

| Journey | What to try |
| --- | --- |
| Browse | From Home choose Library. Move right from *The Night Atlas* to *Red Meridian*. After a brief dwell its artwork, author and reading status appear. Press Enter to open it, then Back to return focus to the same book. Search for “Lina” to find an edition by author. |
| Follow a chapter | From Home choose Chapter recap. Three events explain Chapter 3 while the bookmark remains in Chapter 4. In the timed guide, each caption gets its own scene. A directional key interrupts the automatic progression. Pause guide and Resume guide continue from that event. |
| Follow the evidence | Choose the second event, **A page is missing**, then Read passage. Draft a note, compare Original words, save it and open Notebook. **The missing page** leads back to the torn-log passage. Both the original dictation and the edited version stay accessible. |
| Explore a family | Open The cast. Move between Mara and Ada by selecting the relationship, then read its source. Request Mara’s portrait and choose Keep browsing. Its eventual completion leaves the reader on the screen they chose. Save the finished portrait and retrieve it in Boards. |
| Review and recover | Answer all three quiz questions, including a wrong answer, and open its evidence. Use Review controls to try a lost audio route, an interrupted image request, the cached library or a board beyond the bookmark. Only an explicit scope expansion opens the later chapter passage. |

The browser uses the native Pen exports for the presentation, and the positions and action labels from the editable document for its controls. Changes in focus, input, results, receipts and Back behavior run locally. Search uses the three fictional review editions. The portrait wait and narration clock are simulated. The review saves its note and board flags for the browser tab. Live G2 commands, model output, audible playback, durable filing and real device recovery have their own gates in the [delivery plan](../../product-audit/delivery-plan.md).

## Editing and exporting

The Pen CLI used here was 0.3.22 and the VS Code editor extension was 0.6.86. Open the complete folder so the image fills resolve. The file uses native text, image fills, frames, paths, named color variables and a shared identity component. Each screen carries a stable route in its metadata. Interactive layers carry a destination and accessible label. Shelf tiles can also preview another screen on focus. [Pen installation](https://docs.pen.dev/getting-started/installation) · [CLI reference](https://docs.pen.dev/for-developers/pen-cli)

To refresh the browser review after editing, open the saved document in the Pen CLI from this directory. Inside its interactive shell, export all screen frames to the absolute path of the existing `frames` folder. The browser reads the current document when it loads.

```sh
pen interactive --in Wordperch-TV.pen
```

```js
execute({input: "const boards = Get(Pages()[0].id, {depth:1}).children.filter(n => n.metadata?.type === 'tv-screen'); Export(boards.map(n => n.id), 'webp', '/absolute/path/to/frames', {scale:1, quality:88})"})
```

## Acceptance before implementation

Review the focus outline and shelf preview from couch distance, confirm the relationship view makes the direction of kinship obvious, and check that the recap interruption feels natural. Transfer approved screens to Compose with native focus semantics, TalkBack labels, responsive text and reduced motion. Keep actual narration on the reading session’s audio route and advance the Sony event on a confirmed spoken segment. The remote and the agent must share the same navigation model. The live hardware acceptance sheet covers optical reading speed, AirPods audibility, cross-device restore and Synology persistence.

## Book artwork and reading on TV

**Read on TV** opens one word at a time for any prepared edition. OK plays or pauses. While paused, Left and Right step a word, and Down opens controls for pace, type size and chapters. During playback, Up and Down adjust speed. The reader pauses at chapter boundaries and restores its word and settings in this browser. Its first visit can start from the gateway bookmark when the downloaded edition fingerprint matches. The preview does not write positions to the live reading gateway.

Run `python prepare-reader.py "$WORDPERCH_GATEWAY" all --ca "$WORDPERCH_CA"` before refreshing the snapshot to prepare every EPUB, or substitute one or more numeric catalog IDs for `all`. This uses the Wordperch EPUB parser, tokenizer and focus-letter algorithm. All text stays under the private local-library directory. Export the updated Pen screens after running snapshot.py. Full contents pages use five editable slots filled from the EPUB. Prepared chapter guides use illustrated cards.

A private `reader-cache/<id>.art.json` can describe an edition’s location backdrop and cast. The preparation step checks the edition fingerprint and locates each evidence phrase in its named chapter. The design shows each image or bio only once the matching resume position has passed all its supporting phrases. Source pages identify the chapter and the images as interpretations. History books use a reading and chapter view with the original jacket until editorially verified material is prepared. Technical books use the general book view.

## Chapter previews and saved material

Open [Dune’s chapter guide](http://127.0.0.1:8246/#TV%20contents%2075). Focus a card to see its full landscape, short premise and reading time at your current speed. Left and Right cross page and part boundaries. OK resumes the bookmarked chapter or starts the selected chapter at its opening. Parts jumps between the book’s own divisions. Contents keeps front matter, appendices and every original section accessible. Home shows chapters first. Inside the book opens its cast, available recap, notes and visual boards. Saved opens both collections across the library.

The local pilot has a distinct AI-generated landscape and an original editorial title and teaser for each of the 48 numbered chapters in the owned Dune EPUB. Generated titles are paired with the original chapter number. Teasers describe the opening situation. Art depicts an opening location, object or atmosphere. An epigraph, reveal, or end-of-chapter recap can give away the story even when it occurs near the beginning of a file. Keep these out of all pre-reading previews. The private chapter pack records its edition fingerprint, exact section boundaries, textual evidence and image briefs.

For another prepared edition, run the following in the same environment as the gateway’s configured ChatGPT/Codex CLI profile. The script reuses Wordperch’s existing text and image adapters. An unpublished work file lets it resume after an interrupted run. Only a completed pack replaces the previous edition guide. The snapshot validates the edition and image files before enabling its illustrated rail.

```sh
python prepare-chapters.py 75
python snapshot.py "$WORDPERCH_GATEWAY" --ca "$WORDPERCH_CA"
```

Rerun the Pen export after refreshing. A title with named or ambiguous chapter boundaries can supply a JSON selection via `--selection`, for example `[{"name":"Part I","starts":[120,3200]}]`. These are exact Wordperch word offsets from the prepared edition. Books without a completed pack retain their full contents. Artwork, chapter evidence, and the source books stay in the private review directory.

## Review the scrolling library on an Android TV

The private preview loads Home, Library, Saved, and book details from `local-library/browse.json`. Refreshing the snapshot updates shelves, artwork, notes and edition-specific bookmarks. The title and chapter shelves use live text and remote focus. Pen supplies the editable compositions and the remaining detail screens. Add `?review=1` to show the scenario picker.

Use an Android TV 1080p virtual device with Google's Android 36 TV system image or a development TV. From the repository root, serve this directory on workstation loopback, install the debug build, and open the dedicated design review. Replace SERIAL with the selected TV from `adb devices -l`. These commands only expose the review to that device.

```sh
python -m http.server 8246 --bind 127.0.0.1 --directory docs/tv-redesign/pen
# In another terminal
adb -s SERIAL install -r android-tv/app/build/outputs/apk/debug/app-debug.apk
adb -s SERIAL reverse tcp:8246 tcp:8246
adb -s SERIAL shell am start -n com.wordperch.tv/.DesignReviewActivity
```

Test Home → Book details → Chapters → a later chapter → Back using the D-pad. The same card should regain focus. Move down to Cast and open a portrait. The design activity exists only in debug builds. Use the regular launcher to review the shipping Compose app.

For TV references, capture each stable browsing state after confirming the foreground activity. Check that the screenshot decodes before filing it. For surfaces that do not return an image, use the publisher's living-room material and label it separately. [Android screen capture](https://developer.android.com/tools/adb#screencap) · [Android TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system) · [Apple living-room browsing](https://support.apple.com/guide/tvapp/find-things-to-watch-atvbb35c9fc3/web) · [Netflix's TV design demonstration](https://about.netflix.com/en/news/unveiling-our-innovative-new-tv-experience)

## Android TV emulator review

The Android TV launcher packages the browser’s actual JavaScript library, chapter, cast, notebook and board layouts, CSS and fonts. Edit `browse.js`, `tv-detail.js`, `tv-reader.js` or the shared styles here to change both the browser prototype and the installed TV interface. Gradle copies only the shared interface files and licensed fonts into the APK. The Kotlin host supplies authenticated data and artwork, routes remote and G2 actions, and supplies the word stream, note data and board state to the shared screens. The device does not need the localhost preview server. The browser design review uses the same private edition preparation. The full-screen hero, compact navigation overlay and cover shelf were checked against the installed Apple TV app at 1920 × 1080. In Wordperch the primary action resumes the reader. Chapter cards open at the selected chapter, and cast profiles can show the supporting passage. Jeff's voice entry point is on G2.

For a gateway with a prepared library, export the editions into a private directory readable by the gateway process. Run from the repository root after preparing the EPUBs. Substitute catalog IDs for the example `75`.

```sh
python docs/tv-redesign/pen/prepare-reader.py "$WORDPERCH_GATEWAY" 75 --ca "$WORDPERCH_CA"
node docs/tv-redesign/pen/export-tv-edition.mjs "$WORDPERCH_TV_EDITIONS" 75
```

Set `WORDPERCH_TV_EDITIONS` to that directory in the gateway service environment. The authenticated edition route matches the current catalog ID and original EPUB fingerprint. Chapter artwork and opening teasers come from prepared guides. Portraits and their source passages use the saved text offset as their reveal boundary. Other titles use their cover and actual EPUB contents. The native reader requests up to 2,048 words at a time and preloads the next block. Playback records the shared word index, exact text offset, spine and speed through the progress and widget routes. Pending checkpoints survive reopening the app and retry against the same gateway.

At 1080p the WebView uses the 1920 × 1080 design viewport. The same font files ship with both targets. The native gateway bridge accepts known navigation actions and serves bundled UI files and authorized artwork through an app-local origin. The Android host keeps the word scheduler, progress writes, G2 display events and connection handling. Notes, boards, source passages, reader controls, Session, Glasses and Settings use the shared renderer. The sample review also uses that renderer for draft, quiz and recovery layouts.

The private emulator comparison is served at `local-library/design-review/shared-details/` on the review host. The gallery, book text, chapter images, notes and captured library stay out of the repository.
