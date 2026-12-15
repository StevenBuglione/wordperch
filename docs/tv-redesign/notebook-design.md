# Notebook design and acceptance criteria

**For design review.** Record decisions in [#248](https://github.com/StevenBuglione/wordperch/issues/248), under [#111](https://github.com/StevenBuglione/wordperch/issues/111). Open the [Kotlin Playground Notebook tour](../../ui/catalog/README.md#review-notebook). It uses fictional books and disposable state. The following is the intended experience, including work beyond the mockup. Playback, remote pairing, voice, agent responses, persistence and sync in the tour are simulations. For supported behavior see the [verification record](../v2.0/intelligence/implementation.md).

**Start with the page.** A reader can mark one sentence and leave. On returning, they can write beside it, question it and connect it to other books. No title, folder, tag, model choice or tutorial is required to begin. All writing and source review work without an AI account.

## The workspace

| Surface | At rest | When needed |
| --- | --- | --- |
| Book navigator | A sidebar button and a short book and chapter path | Recent books, search, all notes, inbox and collections. Within a book, show the reader's pages and outline. Choosing a page closes the navigator unless pinned. Choosing a page never filters the list. |
| Page | One title, readable text, optional quote and a writing cursor | Select for formatting, links or Ask. Use the insert control or `/` on an empty line. Put blocks at the cursor. Keep undo and redo reachable. |
| Working margin | Closed until a source, linked page or Ask needs it | One resizable pane. Pin a passage above an ongoing conversation. The reader can hide either side independently and keep writing. |
| Active voice | Off on entry | Compact state, mute and end controls stay visible even when Ask collapses. Expanding returns to the same conversation. |

Use the current cover for a restrained wash of color behind the edges. Use a neutral surface if artwork is missing. Keep the page stable while inspecting another book. Set headings in the shared book face, actions in the UI face, with quiet separators between sections. Reserve glass for temporary controls and the outer panes. Give a passage a source label and rule, rather than enclosing every paragraph in a card. Distinguish a proposed change with text and a mark even without color.

Start with a comfortable measure of about 60–75 characters on wide screens. Recalculate available space after insets, font scaling, keyboard and split-screen changes. Preserve the editor before allocating either pane. If both cannot fit, show the requested pane and temporarily fold the navigator. If that would crowd the text, use an overlay. Preserve explicit pin and width preferences per device. Widening a window alone should never reopen an unpinned list. A regression test should compare the **same passage with Sources open** at 1194 and 1280 wide. In the earlier tour the wider layout lost 236 units of text width.

Follow the [motion standard](motion-standard.md). Animate a changing pane in place using `STANDARD`, use `QUICK` for minor transitions and a short `FADE` under Reduce Motion. Skip waveform motion in that mode. Restore the selected text, insertion point and first visible line across reflow. Follow the [sheet and back rules](ux-lockdown-handoff.md#sheets). Dismissing a surface returns focus to its opener. Following a citation keeps a path back to the exact page, block, search or card.

## Five journeys to approve

**Design review reopened.** Test with playback off and a blank page. [Manual exercises and review links](../../ui/catalog/README.md#review-notebook) cover the same five outcomes as the tour. The reader must be able to substitute their own words, order, sources, edits, collection and questions. A tour stop reached by seeking counts as visual evidence only. Record failures separately for navigation, authoring, recovery and input.

| Try changing the example | Acceptance check |
| --- | --- |
| Put a checklist in the middle of a sentence | Both halves remain in order. Move the first paragraph, fold a section and jump to a search match inside it. |
| Ask for two edits, then change your mind | Toggle either change back on. Rewrite a selection, type while the proposal is open and check that stale wording cannot overwrite new work. Undo a previous turn independently. |
| Group dozens of notes from several journals | A named collection keeps those pages. A saved search picks up later matches. Bulk topic undo preserves earlier tags. |
| Combine writing, source material and multiple interactive elements | Verify the quotation against its original book after refiling. Preserve authorship, comments and branch labels through changes of view. |
| Make a card with and without a passage | A personal answer stays distinct from evidence. Edit, rate, revisit history and return to the same note. |

### Where the design stands

The review build keeps an in-memory journal, a local command interpreter for the voice rehearsal, sample transcripts and native Compose examples of interactive answers. Personal providers, the microphone and the reading server stay off. Start with [an empty page and the exercises](../../ui/catalog/README.md#review-notebook). These interactions are separate from the production reader.

| Task | What the Playground lets you do | Still to verify or build |
| --- | --- | --- |
| Capture a thought | Write immediately in Inbox or beside a highlight. Choose Story journal, Claim & evidence, Cornell notes or One idea. Prompts disappear as you write. | Test a real reader selection, edition changes and household isolation in #22 and #188. |
| Work on prose | Select a continuous run of paragraphs through Format, edit it, emphasize a range, commit or cancel and undo the last text edit. A citation, table or interactive block ends the selection. | Direct drag selection between independent blocks, mixed-content clipboard fidelity, long edit history, touch handles, composition and assistive input still need platform testing in #111. |
| Compare evidence | Pin two passages above the page, add a table, edit headers, move columns and rows or append tab-separated cells. On a phone the pinned passages share a switcher. | Stress-test wide tables and spreadsheet paste with native input methods. The prototype does not implement formulas, merged cells or a spreadsheet engine. |
| Synthesize across books | Select notes to create a new page with headings grouped by topic, backlinks, original passages and blank spaces for conclusions. Use the connections sheet to review lexical matches or choose a page. | Semantic clustering, duplicate merging with revision history and book-wide suggestions require real source boundaries and a tested undo path in #63 and #111. |
| Build a research document | Mix original prose, timelines, comparisons and named directed links. Explore any node, make cycles, extend the map, remove or restore an edge, and check the readable alternative. A large graph shows a local neighborhood. | The renderer uses local Compose examples. Test generated, malformed and unavailable components, large graphs and accessible alternatives in #217, #228 and #247. |
| Discuss an edit | Try several typed rehearsal turns, interrupt, add a follow-up, preview the diff and individually accept changes. Review fresh wording after a conflicting edit. | The commands simulate dialogue. A bookmark receipt does not qualify note editing. Require synthetic speech tests of interruption, wrong-target correction, citations, confirmation and undo under #55, #57, #59 and #66. |
| Remember | Turn a question and answer into an editable card. Choose a source for that card or mark it as personal writing. Review, rate and revisit the result. Changing the card or its evidence puts it back in the current queue. | A durable spaced review schedule, sync and live explanations belong to #24 and #111. |
| Take work with you | Preview a Markdown copy with front matter, named links, citations, tables and a text rendering of research. | Style runs and revision history do not round-trip. File import, collision handling, sync and interoperable exports remain in #108, #143 and #111. |

### Why these patterns belong together

The first capture takes no setup. Only offer structure when the reader asks for it. Keep the passage separate from personal writing, as in [Readwise Reader annotations](https://docs.readwise.io/reader/docs/faqs/highlights-tags-notes). A reader can preserve a line without deciding what it means yet.

Let the reader move from a question to notes, a summary and recall without copying text into a second tool. This adapts [Cornell’s note-taking system](https://lsc.cornell.edu/notes.html) and [reading strategies](https://lsc.cornell.edu/how-to-study/reading-strategies/textbook-reading-systems/). Make an argument with evidence and a counterexample, or give fiction a lighter scene, interpretation and open-question structure. Never write the conclusion on the reader’s behalf.

An idea that outgrows a paragraph can become its own page. Preserve a route to the original. [Obsidian’s internal links](https://obsidian.md/help/links) and [backlinks](https://obsidian.md/help/plugins/backlinks) inform the page and heading picker. A map should say *how* two sources relate, as well as letting the reader move between them. The page, passage and relationship label must remain legible without a visual graph.

### Input qualification for sign-off

On a physical keyboard start from a blank page and type several paragraphs quickly, including accented and composed words. Split a sentence in the middle. Move and extend a selection with Shift and the arrow keys. Cross two paragraphs in Format, undo, then type again before attempting another undo. Check Tab, Shift+Tab and a new row at the end of a table. Open links with two brackets, switch layouts with a selection active and return from a citation. Repeat with a software keyboard, a narrow split and a screen reader. Record the browser, keyboard or input method, operating system, device, build and observed result. Simulated keystrokes do not settle this check.

### 1. Write a complete document

Open a highlight from a book and start a thought beside it. Choose that book in Notebook. The list closes and the same thought is ready to continue. Check its surrounding lines in the margin. Keep the original citation in place, even while reading the full passage. Move a paragraph, insert a checklist, follow the citation and come back. The checklist belongs at the insertion point and starts empty unless the reader converted existing text.

Each book has a journal. Loose captures group by chapter in reading order, with a Recent option. Let readers keep a continuous page, create subpages or promote a thought to its own idea. New highlights wait beside an arranged page until inserted. Loose thoughts without a book go to the inbox.

- **Fiction** can offer scenes, characters, motives and theories. Distinguish an observation from a guess.
- **Nonfiction** can offer a question, a claim in the reader's words and evidence or a counterexample.
- **Listening** retains the media position and a replay action. A recollection stays distinct from a verified quotation.

### 2. Work with a voice editor

**Dictate** creates an editable transcript for insertion at a visible destination. **Talk to Ask** opens the same conversation used elsewhere. The reader may keep typing or use text alone. Both actions wait for explicit activation.

| Moment | Expected response |
| --- | --- |
| Select a passage | Show what Ask can use. Start with the selection and its sources. Let the reader deliberately expand to a page, book or permitted set of books. Explain any external disclosure and cost before sending. |
| “Connect this to the map and keep my wording.” | Preview a link to the matching page and a reason. Offer *Time* as an additional tag. Leave *Trust* intact. Keep the cursor in the document. |
| “Wait, just the link.” | Interrupt speech immediately. Keep the draft. Remove the tag from the proposal. Show which link, which page and what will change. |
| A claim goes beyond its source | Ask for clarification. “Nobody asked Jory to stay” leaves open whether someone saw him. Never silently turn one into the other. |
| Apply a subset | Show insertions, deletions and moves at their destinations with the originals available. Require explicit confirmation of the selected changes. Decline leaves the document unchanged. |
| Continue writing, then undo | After verified save, show the affected location and Undo. Reverse just that action. Keep later writing. On overlap, compare versions before changing either. |
| Interrupt or disconnect | Keep mute, stop, text and cancel available. On connection loss stop capture and retain the draft. Check an uncertain save against its original receipt before offering a retry. Resume voice only by request. |

Make *Listening*, *Thinking*, *Speaking*, *Muted*, *Stopped* and an unsaved change distinguishable without sound. Keep the scope visible on request. Switching profiles ends capture and removes private work from view. A new request must respect the active profile, book privacy, provider permission and each title's confirmed reading boundary. No silent fallback, generation on reopen or sharing a later edit with a thread.

### 3. Organize a research library

Find “An hour after the bell” inside a heading. Narrow the results without losing the query. Show the matching words, book and location. Pin two passages for comparison, link an idea across books and follow the backlink. Return to the same results. Save the search as a collection. Edits to a matching item appear everywhere it is referenced.

Offer Link and `[[` for pages, headings and excerpts. Each reference retains the original identity through a rename or move. A backlink shows the referring sentence and an optional reason, such as *challenges*. Offer a small map of the current idea on request, with an equivalent list. Preview duplicate merges and bulk changes before applying them. Never reorder someone's writing on arrival.

### 4. Create an intelligent document

Compare two books in Ask. Save the **complete** guide at a chosen location. Keep both perspectives, both sources and the question. Summary is an explicit alternative. Open the saved block directly. Edit a question, change the display, reopen offline, inspect the source and resume the original conversation. Offer to discuss the new question without silently adding it to chat.

A saved answer has its own identity and version. Keep the original turn, per-claim citations, edits, assumptions, branches, interaction state and text fallback together. A later answer can propose an update for review. Retain the last good version while work is incomplete. Use approved native [OpenUI components](https://github.com/StevenBuglione/wordperch/issues/217) for comparisons, character relationships, timelines, evidence tables, diagrams, models, guides and recall cards. An unsupported view falls back to readable text and authorized sources.

### 5. Study and remember

Turn one question in the document into a linked prompt. Offer recall before revealing the answer. Reveal the supporting line, then offer **Again** or **Got it**. Opening a hint, asking for an explanation or checking the exact passage must preserve the question, reveal state and queue position. Allow correction at the source. Finish at the original note or reading position. Playback and the microphone remain stopped until requested. Review is optional.

## All twelve display presets

Use the [current frame definitions](../../ui/catalog/src/desktopMain/kotlin/wordperch/ui/catalog/preview/Review.kt) and test between presets. Input capabilities and available room decide the layout.

| Frame | Review target |
| --- | --- |
| Web · 1440 × 900 | Independent panes, adjustable widths, keyboard commands, two documents or book beside page. Drag a passage or insert with a button. |
| Narrow web · 600 × 760 | One document, overlays on demand, desktop shortcuts and browser history intact while resizing. |
| iPad landscape · 1194 × 834 | Book or voice editor beside the page. Let the navigator come over the page on request. |
| Android landscape · 1280 × 800 | Keep the same writing priority. Show the third pane only if requested and space allows. |
| Large landscape · 1366 × 1024 | Pinned outline, page and working margin when comfortable. Remember the reader's choice. |
| Small landscape · 1024 × 600 | Single-line header, independently scrolling support pane and tools at the selection. |
| iPad portrait · 834 × 1194 | Page first, pull in an excerpt. Keep ink anchored to the text through rotation. |
| Android tablet · 800 × 1280 | Drawer navigation and a temporary source. Retain the active line through split screen and keyboard changes. |
| iPhone · 402 × 874 | Full page with formatting above the keyboard. A swipe dismisses the sheet to the exact selection. |
| Android phone · 360 × 800 | Compact controls with usable touch targets. Keep the selected words and change actions reachable with large text. |
| Phone landscape · 874 × 402 | Short menus inside the safe area. Keep an editable line visible with the keyboard raised. |
| TV · 1920 × 1080 | One legible prompt, cover and focused action. Arrow keys, Select and Back can complete source review without a phone. Private editing moves to the companion. |

On TV, show the handoff and return path on the shared display. Only the private screen shows draft text, voice transcript or personal notes. Without a phone, leave private actions unavailable with a clear reason and keep remote review working. Never infer permission to present private content from pairing. Record the TV frame and the companion frame separately.

## Production checklist

These checks remain open until verified against the shipping clients and server. A scripted tour can settle the interaction design. It cannot prove storage, accessibility or provider behavior.

- [ ] **Editor foundation.** Before scheduling [#111](https://github.com/StevenBuglione/wordperch/issues/111), record alternatives for Compose text entry, offline conflicts, migration, search and organizer evaluation. Define the first deliverable and explicit dependencies. Start with capture, edit, reopen and citation return without a provider.
- [ ] **Authoring.** Verify multi-paragraph selection, input methods, split/join, paste, undo, redo, nested outlines, folding, lists, emphasis, tables, checklists, callouts, quotes, dividers and passage embeds. Test touch, mouse, keyboard, stylus and a non-dragging equivalent. Keep commands discoverable through a palette and selection menu.
- [ ] **Organization.** Search body blocks, headings, captions, saved answers, quotes and metadata. Keep scope, book, color, kind, tag and device filters together. Verify folders, custom properties, templates, links, saved views and undoable merges against [#143](https://github.com/StevenBuglione/wordperch/issues/143).
- [ ] **Recovery and portability.** Migrate existing notes without losing authorship, anchors or revisions. Test changed editions, offline edits on two devices, conflict recovery and profile isolation. Preview the personal text included in exports. Verify Markdown, metadata, attachments and links through export and re-import. Keep readable substitutes for interactive items and structured data for full restore. Cover highlight CSV and JSON separately. See [#108](https://github.com/StevenBuglione/wordperch/issues/108) and [#188](https://github.com/StevenBuglione/wordperch/issues/188).
- [ ] **Agent editing.** Verify selection, decline, partial acceptance, interruption, duplicate delivery, revoked access, lost confirmation and undo after a manual edit. Reuse [#63](https://github.com/StevenBuglione/wordperch/issues/63), [#211](https://github.com/StevenBuglione/wordperch/issues/211) and [#215](https://github.com/StevenBuglione/wordperch/issues/215). Gate voice separately under [#55](https://github.com/StevenBuglione/wordperch/issues/55), [#57](https://github.com/StevenBuglione/wordperch/issues/57), [#59](https://github.com/StevenBuglione/wordperch/issues/59), [#66](https://github.com/StevenBuglione/wordperch/issues/66) and [qualification](../v2.0/intelligence/qualification.md).
- [ ] **Saved answers and study.** Render only complete, validated components. Test missing and unsupported nodes, denial, deterministic local interaction, no duplicate save and zero new inference on reopen. Follow a citation back through an edited guide and active review. See [#22](https://github.com/StevenBuglione/wordperch/issues/22), [#24](https://github.com/StevenBuglione/wordperch/issues/24), [#228](https://github.com/StevenBuglione/wordperch/issues/228) and [#247](https://github.com/StevenBuglione/wordperch/issues/247).
- [ ] **Access and resilience.** Exercise an empty notebook, 100 books, 200 captures, a long document, missing art, long translations, 135% and larger text, high contrast and reduced motion. Verify accessible names, selected state, focus return, keyboard order, remote focus and screen reader announcements. Announce voice changes once, without reading every streamed token.
- [ ] **Device evidence.** Track all five journeys in all twelve presets. Capture an interrupted action and a recovery in addition to successful paths. Run shared UI checks and the production Wasm build, then verify native phones, tablets, hardware keyboards, screen readers, TV remote and audio routes separately under [#32](https://github.com/StevenBuglione/wordperch/issues/32). Record commit, device, input, transport, outcome and remaining gaps. Use fictional material.

For a visual review, follow the [Playground instructions](../../ui/catalog/README.md#review-notebook) and render the tour with `:ui:catalog:renderParallel`. Pause at each decision and repeat it manually. Record which interactions are scripted, which are directly operable, and which still need production testing.
