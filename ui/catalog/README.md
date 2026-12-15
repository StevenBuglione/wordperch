# WordPerch design review

This optional Playground mode uses Kotlin and Compose Multiplatform with the WordPerch kit, fonts and gestures.
It starts before the usual Playground loads its fixture, sessions or local cover directory. There is no
service connection, microphone, speech output or account access. The models, plans, dictation and replies
are examples. The review includes thirteen fictional book covers and six audio covers in `src/desktopMain/resources`.
Compose draws another 56 fictional jackets for a large author catalog. These titles share short samples within each group.
Nothing in this module is bundled with a shipping reader.

## Open the preview

On the NixOS workstation, run the following from the checkout root.

```sh
WP_CHAT_PREVIEW=1 tools/dev/playground.sh
```

For a single run without hot reload, use `WP_CHAT_PREVIEW=1 ./gradlew :ui:catalog:playground`
with the desktop toolchain. Omit the environment variable to use the regular Playground.

The window **Playground · Design review** opens paused at the start of the **Notebook** walkthrough in the Web frame. Use **Chat drawer** and **Open conversation** for the other phone views. Settings, Administration, Relationships and Home are also available from the review shortcuts. **Change device** keeps the same workspace during manual review. The sidebar groups direct entries under **Restart an example**. Scroll to the other groups and Appearance. Choosing a different example replaces the local workspace. Back uses Escape on desktop.

See the [complete review map](REVIEW_MAP.md) for 207 examples, the related issues and the limits of each preview. The [screen audit](SCREEN_AUDIT.md) compares the backlog and current app with the proposals and lists the gaps before sign-off. The [study walkthrough and audit](STUDY_REVIEW.md) explains the proposed sequence. All sample covers come from the design catalog.

## Review Notebook

**Start without the tour.** Use **Shortcuts → Blank page** on the web or append `#display=WEB&example=BOOKS&blank=1` to the review address. For the index omit `&blank=1`. On desktop, open Notebook and choose **New in Inbox** or press Ctrl/Command+N. On phones use the pen. TV keeps personal writing on the companion. These examples stay in memory only. Keep your own copy of anything you want to retain. Reloading, selecting a new example or seeking in the tour resets the workspace.

Try these tasks with a detail of your own choosing, then compare with the corresponding part of the tour.

| Steps | Story | Try it without playback |
| --- | --- | --- |
| 1–8 | Write a complete document | Type a paragraph. Split it with Enter. Use Format to make a heading, select words for emphasis, insert a passage, create a table and add a row. Collapse a section, find it through the outline, then move a block. |
| 9–16 | Work with a voice editor | Select some words, open **Ask** beside the page and start the voice rehearsal. Type “Make a section and add a question: The crossing”. Interrupt. Try “Keep only the heading”. Apply, type more and undo the edit. Select a phrase and try “Rewrite: the last ferry”. Change the phrase before applying to test stale edits. |
| 17–24 | Organize a research library | Search 246 fictional notes across 24 journals. Filter and bookmark a search. Use **Select notes → Organize** to make a collection or apply a topic in bulk. Undo the topic. Reopen your search and collection through **Books & topics** and compare their membership. |
| 25–32 | Create an intelligent document | Use **Insert → Research** twice. Choose sources in order, add captions, annotate the comparison, edit connections on the idea map and inspect a timeline event. Switch to text and back. For a guide from Ask, choose **Destination** at save time and select your page. |
| 33–40 | Study and remember | Write a question and answer, select the thought, use the lightbulb to make a card and save it. Review it from Notebook. Check the evidence, ask for a hint, correct the answer, rate recall and open history. Try again with a note that has no citation. |

To watch the walkthrough, choose **Play Notebook · 5 stories** on desktop. On the web choose **Notebook** and press **Play tour**, or open **… → Notebook · 5 stories**. The link ending in `#display=WEB&example=BOOKS&tour=NOTEBOOK&at=0` opens paused. Use the caption to jump and **Review on** to compare the same moment on another display.

[Design and production checklist](../../docs/tv-redesign/notebook-design.md) · [Design review #248](https://github.com/StevenBuglione/wordperch/issues/248)

To start directly at a story append `#display=WEB&example=BOOKS&tour=NOTEBOOK&at=8` to the private review URL. Positions are zero-based, so the starts are 0, 8, 16, 24 and 32. Choose a display in the options menu during playback to inspect the same moment elsewhere. Pausing to interact changes just this in-memory session. Seeking reconstructs the selected example.

### Work without playback

- **Capture and connect.** Choose **Start from a template** or type immediately. Type `[[` to find a page, paragraph or heading. Select a sentence and use **Format → Create linked idea** to keep the sentence in place and develop it on a new page.
- **Write from evidence.** Insert a passage. Open it and choose **Pin above my writing**. Pin a second one to compare. Use **Format → Select across paragraphs** or Ctrl/Command+Shift+A to edit adjacent writing together. Choose **Done** or Ctrl/Command+S. **Undo text edit** protects later changes.
- **Build a table.** Select a cell. Open the grid button to add, reorder or remove columns and rows. Paste tab-separated lines under **Paste rows**. Tab moves forward and adds a final row. Shift+Tab moves back. Ctrl/Command+Enter adds a row below.
- **Direct the editor.** Try “Make a section: Evidence”, then “Also add a question: What is missing?” before applying. Change an instruction or say “Cancel” by typing it. Try “Tag: Memory”. No speech is recorded.
- **Synthesize.** Choose **Select notes** and select two or more entries. Open **Organize → Build a synthesis page**. The original notes remain in place. Inside a page use **Note options → Organize notes** to inspect suggested connections and undo the link or tag.
- **Explore.** Use **Insert → Research → Idea map**. Pick the starting pages. Select a node, open **Edit connections**, name a relationship and choose a destination. Make a loop or add another book. Try switching to text and following an edge back to the cited passage.
- **Review.** Fill in the question and notes sections of **Cornell notes**. Choose **Practise this question**. Pick the evidence for this particular answer, check recall and return to the page. **Note options → Preview Markdown** shows how much survives in a readable copy.

### Try the controls

- Choose the book in the navigator or beside the title of a page. The list closes after selection unless pinned. Use the split-view button to show it again. Drag a divider to resize on wide layouts. A narrower window favors the working margin, with the navigator available over the page. Portrait tablets put the margin below the document. Phones use a dismissible sheet.
- Use **+** to insert, **T** to format text or arrange blocks, the link to compare notes and the lightbulb to make a card. Try **Note options** for filing, suggestions and earlier versions. Select the star to pin a note. Ctrl or Command with N creates a page, K opens links, F searches and S leaves a draft. Ctrl or Command with backslash toggles the sidebar. A slash at the start of a blank line opens Insert.
- The microphone prepares a sample transcript. **Ask** opens the voice editor. In *A promise kept*, choose **Start voice editor**, **Preview changes**, **Interrupt** and **Revise proposal**. Try deselecting Time, applying the link, typing into the document and undoing the link. Close the margin to keep a compact mute and stop control on the page.
- Choose **Compare** or **Practise** on a saved guide. Both explanations and the question are editable. **Text view** shows a simple alternative. **Keep offline** simulates reopening without a provider.
- TV offers review with a remote, a sample passage for study and a private handoff. Choose **Talk it through** to see voice options. The tour switches to the simulated phone for personal editing and back to the TV for the public example.

The preview uses authored responses, a drawn waveform, sample books and local editing state. It never starts a real microphone, model or sync service. A reload resets the example. This is a visual and interaction review. Direct selection across embedded items, ink, real provider actions, durable saves, file round trips and hardware qualification are production work.

Render the 480 tour frames with the following command. Use `WP_FLOWS=NOTEBOOK_TOOLS` in its place for 108 additional template, editing, research and study captures. `WP_NOTE_STEPS=0,2,8` limits the run to selected zero-based positions.

```sh
WP_CHAT_PREVIEW=journeys WP_FLOWS=NOTEBOOK_TOUR tools/dev/gradlew :ui:catalog:renderParallel -Pshards=6
```

## Review Ask

**Ask** is the conversation tab immediately before Notebook. The underlying capability is still called Agent.
On desktop, choose **Play Ask · 5 stories**. In the private web preview, choose **Ask** and press **Play tour**, or use **… → Ask · 5 stories**. A link ending in `#display=WEB&example=CHATS&tour=ASK&at=0` opens paused on the first step. The route keeps its original CHATS identifier for older links.

| Steps | Story | Try it |
| --- | --- | --- |
| 1–5 | Returning reader | Catch up through three moments and resume at the crossing with playback paused. |
| 6–16 | Curious reader | Ask why Mara trusts Jory, check the passage, select Elin, open a timeline and explore a hypothetical ending. |
| 17–31 | Study session | Start empty, ask across My library, check a second source, compare two books, try both quiz answers, review the editable guide, save it in Notebook and reopen the thread. |
| 32–42 | Living room | Pair the simulated phone, preview the question privately, start voice, read the source privately, decide whether to save and continue on iPad. |
| 43–55 | Everyday questions | Start without a book, choose a model, attach a passage, recover from an interruption and reopen the answer from history. |

The Ask tab opens a blank composer on phone, tablet and web. Opening a story from its book keeps that book in view. TV starts with the last book. Press Up from voice, then select the chapter label to open the cover grid. Choose **No book** for a general question or **My library** to include the collection. **New chat** clears the selection and attachments. The tour deliberately opens with a returning reader. Jump to step 17 to see the blank state.

- Tap **My library** and **Find a theme across books** to see a scripted connection between three titles. Inspect a cover to read its source. Try **Exclude this book** and Back to restore the earlier selection, or choose **Compare the tides** to narrow the conversation to two books.
- Tap **Choose books** or the current selection to replace it. Search by title or author on touch or web. **Select multiple** lets you change the list before applying it. The adjacent × removes the selection. The next prompt can use different books without moving the reader or relabeling previous answers.
- **+** opens book selection, library scope, passages and notes or highlights. Attachments appear above the text and can be removed before sending. Choosing a model applies to the next question. Selecting a new scope leaves explicit attachments visible.
- This previews the interaction with example metadata, excerpts and per-book reading limits. The library example uses three authored matches. It does not run retrieval or enforce spoiler boundaries on real books.

On the web tap the caption to jump, then **… → Review on** to compare the same step across 12 layouts. On desktop use **Change device**. Changing the base display during the tour replays the current chapter up to the selected step. The living room story intentionally visits TV, the companion and iPad before returning to the selected display. TV review uses the phone for personal information. In the browser use **Show phone** or **Show TV** for the other side of a handoff. For free exploration end the tour first.

The review runs on local example state. Voice, pairing, account access, model replies, synchronization and failures are simulated. Only the sample questions have authored answers. No real inference, microphone capture or cross-device data transfer occurs. Reloading clears manual changes.

Render the 660 review frames from the repository root. Set `WP_ASK_STEPS=0,9,17` for selected zero-based steps or `WP_REVIEW_FRAMES=web,tv` for a subset of displays.

```sh
WP_CHAT_PREVIEW=journeys WP_FLOWS=ASK_TOUR tools/dev/gradlew :ui:catalog:renderParallel -Pshards=6
```

## Play the guided tour

Choose **All displays** on the web, or **Stop and explore** followed by **Play all displays** on desktop, for the full catalog tour. It takes about eight and a half minutes at normal speed. The 152 steps cover all 12 frames in one pass. The tour opens a book, introduces its author and characters, searches for a series, finishes a book and starts the next, changes reading modes, asks about a passage, switches to voice, pairs a phone for a private citation on TV, takes a quiz, saves a discovery, edits a note, previews audio and visits personal and administrator settings.

- Pause to inspect a step or touch the preview to try an interaction. Resume reconstructs the scripted step after manual changes. Use the arrows for the previous or next step. The last screen waits for Replay.
- On the web, tap the caption to jump to any chapter or step. Use **…** to change speed, replay on the selected display, or choose **Every example** for a separate pass through the entire catalog. A TV-only companion example uses the TV frame. Model and note views that need a private display use the phone. Rotate the phone to see wide layouts at a larger scale.
- **Copy review link** includes the tour mode and step. The link reopens paused so a reviewer can see the same scripted action. Private edits, playback timing and any interaction after pausing are excluded.
- On desktop, use **Play this display** for a full walkthrough on one device, **Next chapter** to skip ahead, or **Stop and explore** to keep using the current workspace.

## Review Home and Library

- **Home before first read** starts with book covers. Open a book and return without reading. Home stays on the grid. Read the first page and go back to see that book alone at the top.
- **Home** starts on chapter seven of *The River Gate*. Use **Resume** to read immediately or **Details** to inspect the title. **Continue Reading** contains other books in progress and disappears when there are none. Starting another book moves the previous one into that row. Positions last for the current example.
- **Library** opens on a sortable grid. Its options menu holds formats, book exploration and library management. Each title uses the cover for its own background color.
- **Book detail** keeps the jacket centered. On a wide display, look for the synopsis and reading controls on the left and brief credits on the right. On a phone, tap the byline under the title. Scroll past Chapters for **Characters & author** once you’ve met someone in the story. The main button shows time left in the book. The current chapter preview shows time left in that chapter.
- On TV, press Down from **Resume** to reveal the chapter row. Press Enter to see the index or Down again to focus the current chapter. **Discover** opens a simulated interpretation with citations and character links. On phones, swipe up past the synopsis to reach chapters, notes, related titles and edition information.
- Open **Mae Linden** directly for the author’s books or **Mara** for her biography. The fictional chapter-two passage introduces Mara and Elin. Their links appear after that chapter is complete. Jory joins after chapter six. Early profiles show the passage already read. The full example opens the chapter-seven explorer.
- The selected cover supplies the frosted color on Home, Details and the book’s study surfaces. Chapters use type, progress and time. The quill identifies the author. Characters use a compass, a gate or a map based on their role. The review bundles no scene images or portraits.
- Jump to **Meet the cast** in the guided tour. Compare a new book with the same book after chapters two and six. Follow Mara twice to see her profile grow with the evidence.
- In **Browse an author**, open Mae Linden’s biography with **More**. Browse **Books**, **Series**, **Standalone novels** and **Short stories**. Choose **See all 58** and search for “North Line”. Use the reading order link, open *Northbound*, then go back to the series, search results and author overview. On the overview, the **Series** shelf also opens reading order directly. Compare with the single title by Ada Wren from *Orchard* in Library.

## Search & return

Choose a display, then **Search & return** in the desktop sidebar or the browser’s **…** menu. A link ending in `#display=PHONE&example=HOME&tour=SEARCH&at=0` opens the 28-step tour paused. Press Play, pause to interact, or jump to any step. The tour uses the selected display throughout, including a brief phone companion view on TV.

- **Find a book from memory.** Preview voice input, check the reading evidence on *The Last Light*, open the book and return. Try “nroth line”, accept the spelling suggestion, narrow to Books, inspect *Signal Fire*, then return to the same filter and cover.
- **Quick lookup.** On wide and narrow web, select the magnifying glass or use **/** or **Ctrl/Cmd + K** from Home or Library. The search field expands in the header while the shelf stays in place. Click outside or press Escape to collapse the field. Type “north”, use the arrow keys and Enter to open a result, or choose **See all results**. Inspect the audiobook, look up “Jory” and open a chapter reference. Phone and tablet suggestions collapse into the full results when you submit.
- **Personal searches.** Open Search options and turn on **Include my notes**. Try “trust” and open the original note. Submitted searches and opened matches can appear in Recent. Clear one or all. The review keeps history only in memory and skips it while notes are enabled. Changing profiles clears it. The TV omits notes and recent queries.
- **Search from the couch.** Choose **Type on phone** and switch to the companion. Edit the sample or try “What comes after Signal Fire?” and choose **Show on TV**. Cancel to discard the draft. Only submission updates the TV query.

The lookup uses local title and description matching, three sample chapter references, name introductions, reading progress, one example winter visit and a few reading-order phrases. Voice uses a fixed sentence. The phone and TV share one in-memory preview. No request goes to a microphone, paired device, provider, server or search index.

## Find your next book

- Choose **Series** to see *Signal Fire*, book three of *The North Line*, at 45%. **Resume** opens the short sample at its saved word with playback paused. **Up next** lets you inspect *Cold Iron*. Back preserves the current book. Tap **Mark as read** to move to book four, or **Undo** to restore the previous place. **Read again** starts the first book of a completed series. These actions change only the current example.
- Open **Library → Library options → Series** for a list of all six series. *The Glass House* has six jackets and an expected seventh book missing from the sample library. There is no invented title or link for that gap. Use **Series information** to jump to the description and author.
- Choose **Search** from Home or Library. With the preview focused, try **/** or **Ctrl/Cmd + K** on those pages. Try “north”, “Mae”, “north line book 2”, “nroth line” and “winter sun”. Open a result, go back and clear the search. Compare the remote keyboard with the phone list and tablet shelves. Open **Search options** to sort, switch to a table, browse genres, or visit the separate scan and passage examples.
- In the tour, choose **Find your next book**. The scripted example browses the next volume before finishing the current one. The search and the local correction example use synthetic metadata. They never contact the server. Notes, people, voice, recents and real typo handling in the shipping search have separate implementations.

## Try the reader

Open **Focus**. The mode button at the left of the bottom pill opens Page, Focus and Listen. That pill also contains X-Ray, Display and Chat. The chapter name above the left end of the timeline opens Contents. Speed sits at the right end. Try switching modes halfway through the sample, looking up a character, or asking about the passage. The position stays put and playback waits for you to start it again.

- Tap the word or the Play button in the center of the screen to start. While playing, only the word and a thin chapter line remain on black, even in Paper. Tap anywhere or press Select to pause at the same word. Use the curved arrows to step by sentence, swipe horizontally on the word to step by word or drag the progress line to seek.
- Tap minus or plus to change speed by 25 words per minute. Tap the WPM number to choose a preset or drag the slider between 150 and 900 WPM. A vertical swipe on the word also adjusts speed.
- In Focus on desktop, use Space to play or pause, Left and Right to step by sentence, and Up and Down to adjust speed. Escape dismisses the open menu first.

## Review on a phone over Tailscale

On the NixOS workstation with user services and Tailscale available, run these commands from the checkout root as needed.

```sh
tools/dev/design-review start
tools/dev/design-review status
tools/dev/design-review stop
```

**Start** builds the isolated Kotlin/Wasm review, verifies the distribution, copies a snapshot outside the build directory and prints its private Tailscale address. Run it again to refresh the snapshot or after reboot. **Status** checks the response. **Stop** stops the review user service. The preview binds only to the Tailscale IPv4 address on port 19036 and checks that each peer belongs to the host’s Tailscale user. It uses HTTP inside Tailscale’s encrypted connection. It does not configure Serve or Funnel. The normal web build and the household reader have separate origins and assets.

Open the printed link in Safari with Tailscale connected to the same account. Tap **Play tour** or explore manually. The first menu changes the display while keeping your place. The second starts an example. Under **…** try **Book to chat demo** or **Ideas demo**, then pause and step through the sequence. In a paired TV example switch between **Show phone** and **Show TV**. **Copy review link** includes the starting example, frame and appearance choices. Include the last action you took when reporting a problem. Drafts and taps stay in memory and reload resets the example.

## Review phone navigation and chat

The four phone tabs stay in the same order on Home, Library, Ask and Notebook. Only the selected icon has a background. In landscape the composer shares the bottom row with the tabs.

1. In **Ask**, tap the menu or swipe right from the left edge. Try the sections, then search for “harbour map” at the bottom. Swipe left or tap the exposed page to dismiss.
2. Open **Mara and the key**. Tap the model pill in the header. Try the waveform to start a voice session, then return to your draft. The ellipsis opens conversation options. Try the citation, Copy, read aloud, save and quiz actions. Voice and dictation are simulated.
3. Type a reply and switch to Library, then Ask. Go back to the blank composer and start another message. The new chat draft and thread draft are separate. Text conversations, archive choices and unread flags stay in this example until restart. Temporary chats stay out of the list.
4. Select **The River Gate** and send “Why the key?” to open the relationship example. Back and **Continue book chat** in the history drawer demonstrate parking and resuming the single interactive discussion. Other example replies are scripted.
5. Switch to the smaller Android phone and phone landscape. Check the composer, clipped long titles, hit areas and the last row of the scrolled list in both appearances.

## Check tablet layout and privacy

Switch between iPad portrait (834 × 1194) and landscape (1194 × 834), then Android tablet (800 × 1280) and wide (1280 × 800). Use 1024 × 600 and 1366 × 1024 to check shorter and larger landscape layouts. Keep an example open while changing frames to check that the current selection survives.

- In **Settings**, change the reading preview and switch frames. Compare the compact list with the wide layout.
- In **Administration**, open the readers section, start a change, cancel with Back, confirm it on a second attempt and undo. On TV, use the simulated companion for personal details.
- In **Relationships**, compare Family and Trust, move between chapters and open the cited passage. Follow another character to see the relationship from the other person's perspective.

## Book → Chat → Book

Choose **Play reading demo** to watch ten steps, or **Start from the page** to try them yourself. The sidebar belongs to the review tool. Readers enter from the text or the chat control.

1. Select the sentence about tide lines and choose **Explain**. The book stays open and the source is the map lesson from Chapter 2. Phones use a sheet. Wide displays keep the answer beside the page.
2. Choose **Who taught her?** or ask “Who taught Mara to read the map?” Read the answer and tap the citation to check the earlier passage. Use **Return** to continue. The TV remote can select suggestions without a phone.
3. Expand chat. On a portrait phone the handle also accepts a swipe up. The full conversation uses the normal chat layout, composer, model picker and context. Try **Timeline** and choose a chapter. The earlier text stays above the current answer on upright phones, tablets and web. TV and landscape phone focus on the current turn.
4. Close the sheet, swipe down on the phone, or use Back from the expanded discussion to get straight back to the book. Playback stays paused. Tap the chat bubble to resume with a draft. **Continue book chat** also appears under Ask when the discussion has been put away.
5. For the other entry point, choose **Start from regular chat** and send “Show me a timeline”. The same interactive answer can follow an ordinary text reply. For a hypothetical branch, try “What if Jory had left?”

The synthetic preview holds one active book discussion in memory. Reopening the same book and passage can recall it. Selecting a new passage and choosing Explain starts over. The saved discovery samples are separate snapshots. Restarting an example clears the session. The passage, chat replies, voice samples and chapter references all come from local fixtures.

## Live exploration

[Issue #247](https://github.com/StevenBuglione/wordperch/issues/247) tracks the production objective. The catalog uses scripted Kotlin state to demonstrate the proposed OpenUI behavior. It does not invoke the production parser, generate code, retrieve real material or connect a provider.

Choose **Play walkthrough** to follow 13 steps. Use **Pause walkthrough** or interact with the workspace. **Next step** advances once. Changing only the display keeps the same discussion. The walkthrough includes a permission example and a fictional result. No outside request occurs. Restarting an example creates a clean workspace.

- **Follow the story.** From Live brainstorm, select Her mother → Timeline. Open a chapter, use Return, then try What if? and Compare books. Open a character or chapter to check a sample passage. Gold marks citations and the current selection.
- **Try a different question.** The plus menu has sample prompts. A typed phrase such as “Show me a subscription model” or “What if churn drops to 5%?” selects a scripted turn. A question outside the demo offers suggestions and preserves the draft. The waveform offers a cancellable silent voice sample. No audio is recorded.
- **Make something.** Start from Interactive model. Adjust price or monthly loss, challenge it, then make a draft. Try applying an edit and undoing it, creating slides or testing recall. The numbers describe a fictional cohort of 100 members. After six months the remaining group is rounded to a whole person before revenue is calculated.
- **Keep a version.** Use the bookmark or choose **Save discovery** under the ellipsis, review its name and confirm Save. Reopen through the ellipsis → Discoveries. The saved example contains an independent snapshot of the conversation, assumptions and draft. With a TV and its simulated phone, editing, history, saved ideas and consent appear on the personal display. Both views share one local session.
- **Check interruption.** On a page, in Focus or in the player, the chat bubble pauses the reading example. Close the exploration to return. Use Play to resume. Under Suggestion controls choose When I pause to see an optional book connection. Off and Only when I ask remain quiet.

### What to assess

Does the visual answer make the idea easier to follow from across a room? Can the reader tell a book claim from an interpretation or alternate scenario? Try a physical-size phone frame, an unavailable visual, the cover-only treatment and reduced motion. Check that accepting one step does not imply permission for another service. Real voice, authorization, persistence, sync, spoiler enforcement and physical-device behavior are outside this review.

## Home and character review

Choose any jacket or square audio cover. Details centers the cover against the same frosted background as Home. On wide screens the description and reading controls sit together opposite the byline and the shortcut to the cast. On narrow screens they stack below the cover.

1. Open **Book detail** on TV. Press Down from **Resume**, then Select on **Chapters**. The full list focuses the current chapter. Back returns to the title. Selecting a chapter opens the passage paused.
2. Return to **Resume** and move right through **Listen** to **Discover**. Compare the interpretation with the cited passages. Open the cast and relationship guide. Repeat on a phone to see the same sources and characters in one column.
3. Scroll past the chapter row for the people you’ve met, notes, the other book in the series and **Information**. Compare a title with only a sample. Missing reading times, page counts and chapter lists stay hidden.
4. Choose an audiobook or podcast. Select another chapter or episode and check the duration and selection before pressing **Play**.

The fictional *River Gate* edition uses the reader’s `DisplayBookDetail`, `BookAbout`, `BookSeries` and `SectionInfo` types. Its seven chapters each contain one short passage. Length, time, progress, notes and completion states are examples. The other books have one excerpt each. The preview has no connection to a personal library.

- **Home** keeps navigation above the shelves on TV, tablet and web. Phones use an unboxed row of icons at the bottom in both orientations. Try Up from the first row on TV, then Up again to reach the tabs. Selecting Home again returns to the top. Continue Reading and Recently added always have separate rows. On wide and narrow web, circular arrows page through any overflowing shelf. The **Curated shelves** example adds audio and collections below the books.
- **Library → Library options → Book explorer** works independently of chat. Try Mara → Relationships → Family → Read Chapter 2 passage. Return and select Elin’s name. The guide separates the evidence from a possible interpretation. The three profiles, timeline, two relationships, two questions per person and three lore entries use a fixed Chapter 7 boundary. The example simulates generated answers and remembers opened questions until restart.
- **Profile** opens at the avatar. Compare Alex → Settings → Admin with Switch profile → Robin → Settings. TV redirects the Admin example to a private companion. These sample roles demonstrate layout and visibility only. They share the same in-memory fixtures. They cannot grant permission, change a real profile or modify a server.
- **Settings → Personalize → Edit Home** changes the sample season, audio rows and collection visibility. Podcasts extend the proposed design. The example does not fetch feeds or rank real recommendations.
- **Structured document** shows editable blocks and links to characters. Try moving a checklist item and opening its source. **Context & commands** lets you select multiple sources and remove them individually from the composer.

### Decisions to test in review

Keep the main tabs on browse screens. A detail, document, source or biography takes over the frame and has a way back. The TV shows only one relationship at a time with the evidence next to it. Phones stack the same graph above its evidence. Larger families, a changing spoiler boundary, document conflicts with multiple editors and real authorization need separate design and validation.

## Study and conversation

Choose **Story & characters → TV + phone study** to try the handoff.
The phone can check a citation privately or advance the TV. Press Play to advance a recap every
8.5 seconds, or swipe and step at your own pace. Try the character timeline and connections.
In a quiz, choose Explain or Voice and return to your answer. Switch devices midway.

For the voice pairing preview, choose **Chat & voice → Ask about a book**, then **Ask with phone** and **Connect to TV** on the phone that
appears beside it. Both are local views of one in-memory session. Talk, finish the sample question,
open its source, return to the answer, end the call and save the sample privately. Disconnect to
return to the book. Use **Ask with remote** to type independently of the phone. Arrow keys move
focus, Enter selects and Escape returns. The remote can also start a recap or quiz without a phone.

On tablet and wide web, chat stays centered until the reader opens a source or history.
The opening uses the selected cover’s colors. The backdrop fades as the conversation begins. Paper uses a lighter wash.

**Device** changes the frame while keeping the in-memory conversation, draft and choices.
Selecting a study or conversation scene starts a new example and resets the conversation. Scroll down for Paper and
Reduce motion. Voice keeps a dark background in either theme.

- **Voice** opens mid-answer. Press the status under the ribbon to switch between speaking and listening.
  Try muting, opening the chapter, hiding the transcript in settings, then typing instead.
- **Ask about a book** opens the sample book when you press its cover. In chat, the microphone
  fills in an editable sample sentence. The waveform opens silent voice mode.
- **Explain a passage** opens over the book on a phone. Drag the handle up or use Expand to continue
  in chat. Pull down to dismiss. Larger frames put the explanation beside the page.
- **Conversation** links to a passage. Web can show history, conversation and source at the same time.
  Try saving to Notebook or choosing Quiz me. The TV frame uses arrow keys, Enter and Escape.
- **Draft with a note** lets you edit, remove a source or change the model before sending.
  Open the current model for a shortlist, then All models to search the sample catalog.

## Reproduce the checks

The browser check uses Python Playwright with Chromium or WebKit on a temporary loopback server. It checks the tour controls, step links and Replay without contacting a device or changing the running review.

```sh
tools/dev/gradlew -PwordperchDesignReview=true :apps:web-kmp:verifyWebDistribution
python3 tests/integration/design_review_tour.py
python3 tests/integration/design_review_tour.py --webkit
```

Run the desktop tests and render passes from the same checkout.

```sh
tools/dev/gradlew :ui:catalog:desktopTest :ui:kit:desktopTest :ui:screens:desktopTest
WP_CHAT_PREVIEW=1 tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=journeys tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=journeys WP_FLOWS=FIND tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=journeys WP_FLOWS=SEARCH_MOTION tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=journeys WP_FLOWS=WEB_SEARCH_MOTION tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=reading tools/dev/gradlew :ui:catalog:renderParallel
WP_CHAT_PREVIEW=reading-motion tools/dev/gradlew :ui:catalog:renderParallel -Pshards=3
WP_CHAT_PREVIEW=motion tools/dev/gradlew :ui:catalog:render
WP_CHAT_PREVIEW=paired tools/dev/gradlew :ui:catalog:render
WP_CHAT_PREVIEW=study-motion tools/dev/gradlew :ui:catalog:renderParallel -Pshards=1
WP_CHAT_PREVIEW=explorer-motion tools/dev/gradlew :ui:catalog:renderParallel -Pshards=1
WP_CHAT_PREVIEW=brainstorm-motion tools/dev/gradlew :ui:catalog:renderParallel -Pshards=1
```

The reading pass writes 336 stills to `ui/catalog/build/catalog/intelligence`. It covers ten reader steps and four regular chat steps across twelve displays and two themes. The reading-motion pass produces silent phone, web and TV sequences of 681 frames each at 30 fps. The first and last frames show the reader at the same passage.

The journeys pass writes captures under `ui/catalog/build/catalog/journeys`. It covers all twelve frames in both appearance modes with additional states and companion screens. Use `SEARCH_MOTION` for 108 frames per display at 30 fps, from the selected search result to its centered title and back. Use `WEB_SEARCH_MOTION` for 96 frames each of Home and Library on wide and narrow web. Inspect the header opening, suggestions and dismissal while the shelves stay still. To check only landscape tablets, add `WP_REVIEW_FRAMES=mini,tablet,slate,large` to the journeys or reading command. For a smaller pass add `WP_FLOWS=LIVE,DETAIL,AUDIO` to the journeys command. It accepts the exact names from `Place` and `Shelf` in `preview/Journey.kt`. Run Gradle invocations sequentially within a checkout. The runner parallelizes rendering internally.

The conversation and study pass writes 823 stills in `ui/catalog/build/catalog/intelligence`. These include
twelve device frames and nine controller views. The motion, paired,
study-motion, explorer-motion and brainstorm-motion passes write silent PNG sequences at 30 fps (240, 360, 600, 492 and 975 frames respectively).
All are Compose Desktop captures. The separate browser review uses Kotlin/Wasm. Native keyboards, physical remotes, Safari on hardware, audio, private account boundaries and real pairing require separate checks.
