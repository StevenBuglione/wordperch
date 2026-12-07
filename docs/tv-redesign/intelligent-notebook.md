# Wordperch Intelligent Notebook

December 6, 2026 · Proposed design for approval

**Jeff writes and files the note. You decide what it means and what to keep.** Talk about a passage on your G2. Jeff turns the conversation into a source-linked draft and automatically files it with the book and chapter. The same record appears under relevant ideas and open questions. On the Sony, you can browse that organized notebook or ask Jeff for a comparison, timeline, or short review. The iPhone can open the note at its source.

## TV design references

The concepts build on the [TV redesign plan](implementation-plan.md) with the requested graphite palette, large type, and a single clear D-pad focus. The images use fictional books and excerpts. Concepts 07–09 show the automatic organization and its navigation. Concepts 04–06 show what happens when you act on a note or idea.

| Concept | What to look for |
| --- | --- |
| [07 · Notebook home](07-notebook-home.png) | Start from the active draft, recent books, review items, or a recent idea. Use fixed Books, Ideas, Review, and Search routes. |
| [08 · Book and chapter](08-book-notebook.png) | Move through the source edition's chapters and see the note and question Jeff placed under Chapter 2. |
| [09 · Idea index](09-idea-index.png) | See the links Jeff gathered across books around one idea. Open the original notes or compare their sources. |
| [04 · Draft beside its source](04-note-draft.png) | Read your observation and next question on the left. Check the exact passage on the right. Compare the revision or save it without leaving the page. |
| [05 · Search by meaning](05-note-search.png) | Describe the idea in your own words. Browse a few strong matches and see why the selected result surfaced. |
| [06 · Connect ideas across books](06-note-connection.png) | See the meaningful similarity or difference, inspect both passages, and keep the connection with both notes. |

ImageGen brief for 07–09. Use a single 16:9 native TV screen per concept, with original Wordperch navigation, flat graphite surfaces, large type, and one white focus outline. Show a home with a resumable draft and review queue, a chapter rail with its filed note and open question, and an idea index with two source notes and actions to compare or review. Use the existing search concept as the style reference. The built-in ImageGen tool produced the three references.

## Organization Wordperch applies by default

| Established method | Default Wordperch adopts |
| --- | --- |
| Luhmann's slip box and Ahrens's source-to-idea workflow | Preserve the original book and passage. Give a reusable synthesis its own title and cite the source notes it grew from. Use stable IDs and backlinks even when titles change. [Luhmann archive study](https://doi.org/10.6092/issn.1971-8853/8350) · [Ahrens on source and permanent notes](https://podcast.unmistakablecreative.com/sonke-ahrens-how-to-take-smart-notes/) |
| Johnny.Decimal's index and Linking Your Thinking's Maps of Content | Give records permanent addresses and generate focused topic indexes that collect links across those addresses. Give a topic one preferred name and keep alternate names as aliases. [Johnny.Decimal index](https://johnnydecimal.com/documentation/the-jdex) · [Maps of Content](https://blog.linkingyourthinking.com/essays/in-what-ways-can-we-form-useful-relationships-between-notes) |
| GTD's capture and clarification, and PARA's actionability | Queue a recording immediately and process it automatically. Surface exceptions in Review. Group existing sources around a project when you name an outcome. Archive through status so old references still open. [GTD](https://gettingthingsdone.com/what-is-gtd/) · [PARA](https://fortelabs.com/blog/para/) |
| Cornell cues and SQ3R's question, recite, review sequence | Separate open questions from answerable recall prompts. Present a question first and reveal the sourced answer when reviewing. Offer review on request, with the reading experience free of routine study interruptions. [Cornell notes](https://lsc.cornell.edu/notes.html) · [Cornell reading systems](https://lsc.cornell.edu/how-to-study/reading-strategies/textbook-reading-systems/) |

The methods provide concrete filing and navigation precedents. The combined defaults are Wordperch's design choice. Controlled studies support active retrieval for delayed recall of studied prose. That finding supports the Review interaction. The right folder and learning cadence still depend on how the reader uses their books. [Roediger and Karpicke's experiment](https://pubmed.ncbi.nlm.nih.gov/16507066/)

### Filing destinations and Markdown layout

| Destination | What lives there |
| --- | --- |
| **Books → work → chapter** | The primary home for a quote, observation, question, or summary from a book. Use the edition's actual table of contents and store edition and passage IDs. Use **Book overview** for a deliberately book-wide note. A work page can group several confirmed editions, with a selector where their chapter structures differ. |
| **Ideas** | A synthesized note with a standalone title can have its own record here. A topic index is a generated collection linking to its source notes, open questions, and saved comparisons. Open it by preferred name or alias. |
| **Projects** | Optional named outcomes such as “Prepare a book-club discussion.” A project page links to book notes, ideas, questions, and boards. It appears inside Ideas when populated. Marking a project complete moves it into the Archived view. |
| **Review** | Views for captures that require attention, open questions, and recall you requested. An unanswered question remains on its source note and is also listed here. |
| **Inbox and Archive** | An internal Inbox holds pending transcription, temporary offline captures, and unresolved sources. Archive is a status with an index. An archived record remains reachable by direct link and by an explicit search filter. |

If Markdown export is enabled, create the folder tree automatically. Use the resolved TOC order and a readable title in paths, with a stable ID suffix that survives a rename. Create folders only as they receive content. A generated index maps IDs to paths. Book aliases, project membership, and chapter display-number changes update metadata and links. Preserve an existing export's path by default and keep legacy vault paths intact.

```text
Wordperch/
  Index.md
  Books/
    The Night Atlas [book-id]/
      Book overview.md
      02 Chapter 2/
        Finding north [note-id].md
    The Lighthouse Log [book-id]/
      04 Chapter 4/
        Reading the swell [note-id].md
  Ideas/
    Finding your bearings [idea-id].md
  Projects/
    Navigation book club [project-id].md
  Archive.md
```

The `.md` pages under Ideas and Projects link to original source notes. Generated indexes have their own projection identity. A saved synthesis has its own note ID. Keep the original book, edition, chapter anchor, and source quote in portable metadata. Export only eligible committed material. A full structured bundle retains revision history and data that Markdown can only represent as a readable snapshot. One record in multiple collections follows the same pattern Zotero uses for collections and Readwise uses for filtered views. [Zotero collection model](https://www.zotero.org/support/collections_and_tags#the_zotero_collections_model) · [Readwise Filtered Views](https://docs.readwise.io/reader/docs/faqs/filtered-views) · [Obsidian Bases](https://obsidian.md/help/bases)

### What Jeff does automatically

1. **Resolve the source when you speak.** An explicitly named book or chapter takes precedence. “This passage” uses the reading position captured at the start of the turn. “That quote on the TV” uses the focused source on the Sony. If a source-dependent request could refer to two different books or chapters, save the capture and ask one question with the actual choices. If the book is known and the chapter is temporarily unavailable, hold the destination pending resolution. An independent thought can go directly to Ideas. A deliberate book-wide note goes to Book overview.
2. **Choose the smallest note form that fits.** Jeff uses a controlled set of observation, quote, question, claim, definition, person/event, and synthesis blocks. Preserve the reader's original capture and attribution. Attach evidence for factual claims about a book and mark interpretive claims appropriately. Give personal reflections their context without requiring a source to prove them. Generate a descriptive title and show the destination in the save receipt, for example “Saved to The Night Atlas · Chapter 2.”
3. **Assign topics without creating a pile of tags.** Normalize a few useful terms against the topic index. Automatically link a strong match as topic membership. Preserve weaker terms for search and offer a reasoned connection if useful. Open an Ideas index when requested, pinned, or supported by at least two distinct source notes. Give recurring aliases the same preferred name while keeping distinct people, books, and homonyms separate. Topic membership and an asserted relationship have separate states. A saved connection such as “challenges” carries the supporting passages and is removable.
4. **Commit one record and update its views.** Store the note, primary home, associations, revision, and filing receipt atomically. Repeated delivery of the same capture ID returns the same receipt. A similar later observation is eligible for a merge suggestion with both originals preserved. Syncing, renaming, joining a project, or archiving does not create a new source note. Indexes follow committed revisions. Revisions to a topic or title update the relevant views without moving the current D-pad focus. “File that under a different chapter” corrects the primary location explicitly and retains the revision trail.
5. **Keep routine organization in the background.** A resolved save produces a brief receipt and preserves reading position. Review shows unresolved capture, source ambiguity, and genuine revision conflicts. A misunderstanding about the content can warrant a question. Most filing happens automatically. Jeff can explain “Where did you put that?” and show the book, chapter, and linked ideas.

## What the organization looks like on TV

| Stable entrance | What you can do |
| --- | --- |
| **Overview** | Resume the active draft or book notebook. See recent books, a short Review queue, and a recent idea. Omit empty rows, using the space for the current or most recent relevant book. |
| **Books** | Browse a single work, then its chapters in edition order. Show the current reading location, meaningful note types, concise open questions, and a source inspector. A chapter can have a named overview generated from its notes on demand. |
| **Ideas** | Open a short guiding question or takeaway with linked sources, unresolved questions, and the strongest meaningful relationships. Access named projects here once they exist. Use Compare sources when there are suitable candidates. |
| **Review** | Separate Needs attention, Open questions, and Recall. The first resumes a pending capture. The second returns to the book and its evidence. Recall presents one answerable question at a time with a reveal, source, and next action. |
| **Search** | Find notes by quoted text, remembered idea, book, or chapter. Show why a selected result matched and where it lives. Return to the original list position after inspecting the source. |

**Intelligent UI builds within that structure.** “How do these authors disagree?” opens a comparison with claims and exact source links. “What happened in what order?” can show a timeline with story time separate from when the reader learned each fact. “Who's connected to her so far?” opens a bounded relationship view with reveal points. “Quiz me on Chapter 2” opens source-backed recall. An unsolved interpretive question remains an invitation to explore the evidence. The app chooses native layout, typography, available actions, and predictable focus movement. Show a compact explanation in the current view for a simple request. [OpenAI Intelligent UI](https://openai.com/index/gpt-6-for-everyone/#how-intelligent-ui-works) · [Android TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system)

**One ordinary reading session.** “Save this. Those stars are like a portable landmark,” creates **Finding north** under *The Night Atlas*, Chapter 2. “Would that work under clouds?” adds a question to the existing note and makes it discoverable under Review. When Jeff sees **Reading the swell** from *The Lighthouse Log*, it can show both source notes under **Finding your bearings** and offer a comparison. “Keep this for book club” adds links to the project. The original note still opens in Chapter 2 and each view reads the same current revision.

## What a reading session should feel like

1. **Capture without breaking the rhythm.** While reading Chapter 2 on the G2, say “Jeff, make a note. The pointer stars are like a landmark I can carry with me. I wonder what you'd do under cloud cover.” Wordperch captures the dictation and the edition, chapter, and position at the start of the request. Jeff keeps the observation in your voice and saves the question separately. “Save this thought” is enough to keep a quick note with its source and an undo action. A quick capture can stay in the reader with a short receipt.
2. **Talk through the idea.** Say “Show that note on TV. Am I reading this correctly?” Jeff displays the draft and the passage together. If the evidence supports only part of your interpretation, Jeff identifies which part, points to the wording, and offers a separate revision. Unresolved readings stay open questions. If you select the second point on the remote and say “Make this more precise,” Jeff revises that block and shows what changed. You can say “Keep my original wording” or “Add both interpretations.”
3. **Save and return.** A conversational draft auto-saves as work in progress. Say “Save it” or press Save note when ready. Later, the iPhone opens the same revision with a jump to the cited passage. Jeff can carry a question forward to a later chapter, attach the newly read passage, and show how your thinking changed. The earlier note and wording remain in history.
4. **Find and connect later.** Say “Find my notes about finding my bearings without a compass.” Jeff retrieves the best matches across the books you have read, gives a reason grounded in each result, and lets you open the original passage. Say “Put the one about stars next to the one about waves.” The comparison opens on the TV in place. “Keep that connection” adds an explainable backlink to both notes. “How did my view change?” opens the relevant revisions or chronological comparison.
5. **Make something from your notes.** Ask “Review the questions I left open” to investigate them with Jeff, or “Quiz me on what I saved from this chapter” to practice recall. Ask “Who is related to this character so far?” to inspect a relationship view. The original notes retain their identities. Save a useful comparison or illustration as a linked board. An image request immediately shows Creating on the TV, and you can keep working while Codex generates it. The source panel distinguishes a generated illustration from evidence in the book.

**What appears on each device.** G2 starts the conversation and shows concise capture, save, clarification, and selection states. The Sony displays the requested artifact and handles D-pad navigation, comparison, save, and undo. The iPhone offers a readable notebook, history, offline captures, and the route back into the book. Voice comes from the G2 flow. Browsing a result on the TV leaves the reader at its existing position. An explicit Open in reader action can move the reader to the cited location.

## What belongs in a note

| Reading need | What Jeff records | Useful views |
| --- | --- | --- |
| Remember why a passage mattered | Short observation in your voice, exact excerpt, chapter, and location | Marginal note, passage inspector |
| Work through something confusing | Question, possible interpretation, evidence for or against it, and whether it is still open | Question list, passage comparison, later revision |
| Follow characters, events, or a world | Named entities with aliases, relationships, events, and where each detail was revealed | Character or family tree, event timeline, glossary |
| Evaluate an author's argument | Claim, reasons, examples, counterexamples, and your assessment | Argument outline, claim and evidence, side-by-side comparison |
| Carry an idea into another book or your own work | Cross-book link, rationale, source pair, and your takeaway | Compare sources, related notes, collection |
| Remember what you learned | Source-backed takeaway and a review question with answer and explanation | Chapter review, recall cards, existing chapter quiz flow |

Use the smallest structure that fits. A quick thought can be one sentence and a source. A multi-chapter argument can contain several claims with distinct evidence. Entries that describe your interpretation carry reader origin, Jeff's added inferences carry assistant origin, and quotations carry edition-specific source references. Jeff can offer a correction with a passage and ask you to keep it when it changes your meaning. A broad or uncertain connection can stay a suggestion. Zotero's route from an annotation back to the source, Readwise's passage-versus-document scope, Tana's structured fields and views, and Obsidian's linked and unlinked mentions are useful precedents for these choices. [Zotero annotations](https://www.zotero.org/support/pdf_reader) · [Readwise Ghostreader scopes](https://docs.readwise.io/reader/guides/ghostreader/custom-prompts) · [Tana structured notes](https://outliner.tana.inc/learn/features/supertags) · [Obsidian backlinks](https://obsidian.md/help/plugins/backlinks)

## Search that works months later

- **Let the request decide the scope.** “What did I think about this?” uses the active book and passage. “Find my notes about power across books” broadens the search. “Look in the chapter” fetches and searches the requested source text. If Jeff needs to resolve “Chapter 4,” first use the active edition or the selected TV book when the wording points to it. A real ambiguity gets one short question with specific options. Keep a scope line visible on search, with controls for this book or all books, chapter, note type, open questions, and notes versus passages.
- **Search evidence and reader ideas.** Index current saved note blocks by title, book, chapter, exact quote, body, alias, topic, and type. Search current-context drafts when the request calls for them. Show book passages in a separately labeled result group, using cached or authorized chapters on demand initially. Tie results to the exact note block or passage. A quoted phrase favors exact matches. Vague recollections such as “the time I wrote about trusting a pattern in the dark” use concept aliases and a semantic index when configured. Show the matched excerpt and a concise reason. [SQLite FTS5](https://www.sqlite.org/fts5.html)
- **Rank with a fast local baseline.** Use the gateway's SQLite FTS5 for exact phrases, keywords, and normalized aliases, with extra weight for explicit book or chapter names. Add a locally configured embeddings adapter for paraphrase retrieval and merge ranked candidates. Lexical search and accepted links work while embeddings are unavailable or being rebuilt. Keep personal-note embeddings inside the configured gateway environment. Cache a bounded text search of available notes on the iPhone. Report a known book with unavailable or unindexed source text as such, and offer to fetch the relevant chapter when reachable.
- **Respect what you've read.** Apply the spoiler boundary before retrieval, including relationship details and the content behind links. A future event stays hidden even when an earlier note links to it. Track reveal order by edition and keep it separate from the dates of events inside the story. Cross-book search uses your furthest confirmed reading location in each edition, including within the current chapter. An explicit “through Chapter 5” request can expand only that search or view. TV browsing leaves the default boundary at your reading position.
- **Keep the screen steady.** The Sony shows an initial small set of results with a preview of the focused item. Subsequent results can populate the next group while the current selection remains fixed. Returning from a source restores the query, filter, scroll, and focus. Duplicate provider copies resolve to their stable note or edition identity.

## Connections that actually tell you something

Jeff retrieves a small candidate set from current-note text, known aliases and entities, accepted links, and semantic matches. It proposes up to three useful edges with a brief reason and the two evidence excerpts, or shows the existing note on its own if the match is weak. Example link types include **supports**, **challenges**, **echoes**, **defines**, and **answers**. A glossary term can point to several usages, and a later note can answer an earlier question without changing the original record. Relationships between characters and events carry the chapter where the reader learned them.

Start with a focused comparison and a short Related ideas list. Each suggestion has a Keep action, and each saved link can be revisited or removed. Dismissing a suggestion prevents the same evidence pair from immediately resurfacing. A changed endpoint or invalidated citation sends the connection back for review and preserves its revision history. Reveal a small relationship map on demand when the user asks how several people, events, or ideas fit together. Treat an accepted connection as a record with two navigable endpoints and an explanation the reader can challenge.

## How Intelligent UI fits

Keep three independently versioned layers. **Content** stores the durable note, quotations, questions, and relationships. **View** is a recipe for displaying that content using a registered component catalog. **Actions** declare what a selected button or item can do, with the gateway applying domain rules and sending a receipt. A quote can appear beside a draft, in a search preview, or in a quiz using the same source ID. A finished TV board may retain its view recipe and pinned source revisions for later reference.

Use OpenAI's pattern of composing a visual around the question and streaming it where useful. Study CopilotKit's separation of model output and host actions, and Thesys's explicit component schemas and streamable compositions. Their public implementations are references for the contract. Prototype AndroidX A2UI with a Wordperch-owned Compose catalog and D-pad focus. Keep a compatible native renderer available until the A2UI prototype clears the Sony's focus, accessibility, build, and performance checks. The same contract supports iPhone and a compact G2 renderer. Existing Codex, Claude, Copilot, Antigravity, and other configured provider adapters can return the same typed result. Whole-response adapters can produce an immediate acknowledgement followed by a validated complete result. [OpenAI Intelligent UI](https://openai.com/index/gpt-6-for-everyone/#how-intelligent-ui-works) · [CopilotKit](https://github.com/CopilotKit/OpenIntelligentUI) · [Thesys](https://github.com/thesysdev/open-intelligent-ui) · [A2UI for Compose](https://developer.android.com/develop/ui/compose/agentic)

**First catalog.** Compose a document, source card, comparison, change review, result or choice list, linked-ideas list, and job status out of shared native components. Add timelines, relationship trees, and review cards from the same records after the note workflows pass. Give the model stable references and a layout purpose. The app chooses typography, safe areas, focus traversal, and confirmation states. Validated section updates stream in place. The app keeps focus and scroll stable and gives a plain readable view when a component version is unavailable. Screen layouts use the [TV focus guidance](https://developer.android.com/design/ui/tv/guides/styles/focus-system).

### Jeff's tools and context

Use the existing private Wordperch MCP relay and the same typed operations for TV controls, phone actions, and agent calls. The names below describe proposed tool groups. A single turn may chain read and write operations, using receipts from each step to plan the next.

| Tool group | Action and evidence returned |
| --- | --- |
| Inspect session | Current G2 reading position, TV screen and focused item, active draft and revision, allowed actions, connection state. “That” can resolve to a selected result, passage, image, or note section. |
| Find and read | Resolve book and chapter IDs, search notes or passages, fetch bounded original text and adjacent context, retrieve source resolution status, and return typed candidate choices. |
| Capture and author | Stage dictation with origin and reading anchor, create a note, propose a patch to selected blocks, show the diff, commit an expected revision, restore an earlier revision, and return durable save state. |
| Connect and review | Retrieve related blocks and links, propose an evidence pair, accept or dismiss a link, gather open questions, and build a source-bounded quiz or comparison. |
| Present and navigate | Open or patch the chosen view on the requested TV, surface source or history, start an image job, and report whether the TV acknowledged display. |

Separate the active book, TV selection, and conversational subject in the tool context. Resolve explicit book names first, then visible anchors and recent confirmed references. After “show my Chapter 3 note,” a follow-up about “the second point” gets the displayed note ID, its current revision, and the section ID. A stale selection prompts a refresh or a choice. Scope gateway calls to the paired session and authorized user's sources. A generic chat conversation can help shape a note and the notebook stores the resulting authored blocks plus references to relevant turns. Review and search work from the saved notebook even when old session transcripts are unavailable.

### Storage, sync, and ownership

- **Canonical record.** Store versioned structured notes in the gateway SQLite database. Give the note and its typed blocks stable IDs, and record parent revision, timestamps, contributor and origin, citation IDs, asset refs, accepted links, and immutable revision history. Write commit, search-index update, and replayable receipt in one transaction. Queue asynchronous embeddings, asset work, and export separately against that revision. Delete and archive propagate to the current search index.
- **Citations.** Resolve a source from the book and edition IDs, chapter or EPUB spine location, normalized text range, and excerpt fingerprint. Validate quoted text from the actual passage within the reader's allowed range. When an edition changes, only relink automatically on a unique confirmed match. Show the saved excerpt with a resolution state if the cited edition is unavailable. AI-generated interpretations and images carry their own provenance.
- **Offline and concurrent work.** Keep the existing iPhone capture queue. Persist a recording receipt and anchor before acknowledging local save. On reconnect, replay once by operation ID, transcribe, and attach Jeff's draft to the same note. Retry preserves the recording and reading location. Each focused revision carries a base revision and the target block IDs. Concurrent changes to the same content preserve both versions for Jeff to help reconcile. The user can undo a save or restore a past revision without erasing history. G2 voice capture and audio are verified separately on the supported iPhone configuration.
- **Obsidian compatibility.** Keep the existing two-way sync for legacy Markdown notes. Import them into search by stable note ID and preserve their vault paths and exact text. For new AI-authored notes, recommend an optional readable Markdown export with source links, plus a versioned portable bundle that retains typed blocks, revisions, relationships, and linked assets. If the user enables a vault round trip for a structured note, a changed export enters Wordperch as an external revision proposal against the recorded base. Jeff can compare and incorporate it with the reader. Store the original edit and surface conflicts. New notes each have one canonical head. Preserve the external file if an update races or import validation fails.
- **Synology recovery.** Keep the working database and its transactions on gateway local storage. Extend the existing verified snapshot to the Synology share to include the structured notebook, active drafts, relationships, attached assets, vault files, and a manifest of their hashes. Restore into a clean gateway to verify that a citation opens and a saved cross-book link still resolves. Derived indexes can rebuild. Report the most recent completed backup and distinguish it from the save receipt.

## Implementation and approval gates

Use the [shared implementation plan](implementation-plan.md#build-order-and-exit-criteria) for the rollout order. The stages below specify the notebook work and its own checks, including links into the chapter and character experience.

| Stage | Build against the existing app | Verify before moving on |
| --- | --- | --- |
| 1 · Capture, filing, and sources | Extend [the vault and assistant service](../../server/notebook.py) with additive SQLite schema and compatibility routes. Reuse the [chapter resolver](../../server/reader_epub.py) and the [iPhone queue](../../src/notebook.ts). Build filing precedence, stable IDs, and derived lists before integrating the authoring model. | Offline capture replays once. A confirmed book/chapter files without a prompt. Similar names, edition collisions, reassignment, archive, and legacy Obsidian edits behave correctly. Synology restores the note, draft, and saved links. |
| 2 · Author together | Add block authoring and revision tools to the [Reader Tools relay](../../server/reader_tools.py) and [turn handling](../../src/reading-assistant.ts). Render Notebook Overview, Books, draft, and source through [TV workspace](../../server/tv_workspace.py) and [native Compose](../../android-tv/app/src/main/java/com/wordperch/tv/MainActivity.kt). | Real G2 turn produces a draft on the Sony and files its approved note under the correct chapter. Remote-selected “change this” updates the right block. User can inspect, save, undo, and reopen on iPhone. A stale turn preserves the newer version and presents the proposed change. |
| 3 · Find and connect | Add FTS5, aliases, query scopes, optional local embeddings, and evidence-backed link suggestions. Ship result preview and comparison. Run the same shared fixtures on mobile and TV. | Curated exact lookups put the known item first. Set a target of at least 90% top-three recall on a labeled paraphrase set with plausible distractors. Run an alias collision, overlapping book editions, missing text, and false-link cases. Every visible quote resolves against the correct permitted source. |
| 4 · Dynamic study and polish | Add open-question review, timeline and relationship views, and connect to existing chapter quizzes and Codex image jobs. Verify the renderer with TV-size fixtures and install to the Sony for the private pilot. | A generated view can be explored with the remote, then continued by talking to Jeff on the G2. Focus survives streamed updates and the Back key restores the origin. Later-chapter spoilers never enter the model evidence or rendered surfaces during regression tests. |

Measure from accepted request to first meaningful TV state and keep the common pending/search response under one second at p95 on the home tailnet as a pilot target. Track local text lookup, optional reranking, provider turn, UI display, and save separately. The first hardware acceptance session follows the same saved note from G2 dictation through source review on the Sony, iPhone reading, cross-book search, a verified link, and a chapter review. Record how often readers correct automatic filing, how often weak links are dismissed, and how long it takes to reopen a known note using only the remote. Require no folder question for an unambiguous current-chapter capture and no duplicate records after a replay, export, or project link. Test ordinary Books and Ideas browsing with the model provider unavailable. Run offline and reconnect, two active books, conflicting edits, source replacement, and backup restore before promotion.

**Decision for approval.** Start with source-first filing, Notebook Overview, book chapters, and draft review. Follow with Ideas, Search, and Review. Use structured notes as Wordperch's source of truth and preserve existing Obsidian notes, with optional organized Markdown exports and reviewed inbound edits for new structured notes. Verify that one note appears through its book, topic, and review entrances without duplication before expanding the Intelligent UI catalog.
