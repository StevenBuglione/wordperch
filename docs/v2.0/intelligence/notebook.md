# A notebook that keeps itself

Decision record for [#111](https://github.com/StevenBuglione/wordperch/issues/111). The owner approved this direction on December 23, 2026. It describes the design. Each issue under #111 records what has been built and checked.

A reader highlights, talks and asks. WordPerch turns that into organized notes without being told to. By the end of a book there is something to look back at, talk with and draw on in later chats. Everything can also be done by hand.

## What happens by default

| When | What WordPerch does | Needs AI |
|---|---|---|
| While reading | Keeps highlights, notes, what the reader said and the questions they asked, each with its place in the book. These are **scraps**. | No |
| When they stop reading | Turns new scraps into notes with one idea each. Files them under ideas, people and questions, links them, and updates the story so far. This is **tidying**. | Yes, once |
| When they come back | Shows one thing worth knowing, such as a question the last chapter answered. | No, it was found while tidying |
| When they finish | Puts the whole book on one page: what they made of it, who changed and when, every question with its answer, where they changed their mind. | Yes, once |
| Afterwards | Chats answer from the reader's notes first and then the book, with links to both. Notes in one book link to notes in another. | As part of the chat |

There is nothing to set up, file or tag.

## Where the defaults come from

| System | Its idea | What WordPerch does |
|---|---|---|
| [Zettelkasten](https://zettelkasten.de/posts/concepts-sohnke-ahrens-explained/) | One idea in each note, in your own words, linked to others | Splits scraps into single ideas and finds the links |
| [Evergreen notes](https://notes.andymatuschak.org/Evergreen_notes_should_be_concept-oriented) | Organize by idea and keep improving a note | Adds to a note that exists before making another |
| [Cornell notes](https://www.uc.edu/campus-life/learning-commons/learning-resources/notetaking-resources/cornell-method-notes.html) | Questions beside the notes, a short summary below | Writes the questions and brings them back later |
| [Progressive summarization](https://fortelabs.com/blog/progressive-summarization/) | Shorten a note in layers and keep the original | Puts a short version on top with everything beneath |
| [How to Read a Book](https://www.wikipedia.org/wiki/How_to_Read_a_Book) | Set several books against one question | Says when two books agree or argue |

**One part is left to the reader.** A [study of 30 students](https://arxiv.org/html/2509.03392v1) found that fully automatic AI notes gave the lowest test scores, although people liked them best. It is a small study. A [review of ten study methods](https://www.aft.org/ae/fall2013/dunlosky) rated only testing yourself and spreading it over time highly. So WordPerch asks one short question now and then. It can be answered aloud, ignored or turned off, and the notes are made either way.

## Rules

1. **The reader's words are theirs.** Nothing automatic changes or deletes a block the reader wrote. They can ask for a change to one, and that can be undone.
2. **Tidy, then say so.** Tidying needs no approval. It leaves one line saying what it did, and one Undo puts everything back. Scraps are never deleted by tidying. This replaces the older plan in #111, where every change waited for approval.
3. **Later edits survive an undo.** Undo restores what a change touched, except blocks edited since. It says which ones it left alone.
4. **No spoilers.** Every block written by AI has the furthest place in the book it depends on. A model is given a block only while that place is at or before the reader's current place.
5. **Quotes are checked.** A quote must be found in the text the reader has read. Anything else is dropped.
6. **Private books stay private.** A book kept from AI still collects scraps and can be written about by hand. It is never tidied, and no model sees its notes.
7. **It spends little.** Tidying uses the reader's own connected account. It runs once after they stop reading, only when there are new scraps, within the limits already set for that account. It appears in Activity and can be stopped. With no account connected, or AI off, scraps still collect and pages can be written by hand.
8. **Book text is never an instruction.** Quotes, notes and rules a reader writes go to the model as data, in their own marked section. Rules can change how notes are kept and nothing else.
9. **It works out the kind of book.** People and story for fiction, ideas and arguments for non-fiction. The reader never picks a template.

## How it is stored

The existing highlights and notes, `reader_note`, stay as they are and remain the scraps. No note is moved or converted, and installed apps keep working. Pages are new and point to them.

| Table | Holds |
|---|---|
| `notebook_page` | A page: its reader, title, kind (`page`, `idea`, `person`, `question`, `story`, `book`), book if it has one, layout, earliest chapter, revision and times. A page needs no book. |
| `notebook_block` | One block of a page: a stable id, its order, kind, text, depth, fields, sources, author (`reader` or `agent`) and the furthest places it depends on |
| `notebook_link` | A link from a block to another page, so a page can list what links to it |
| `notebook_source` | The highlights, notes, questions and passages a block was made from, so a scrap already used is found quickly |
| `notebook_change` | One change: who made it (`reader`, `talk`, `chat` or `tidy`), one line about it, what it did and whether it was undone. `notice` is the one thing worth knowing, if the change found one. |
| `notebook_change_page` | How to undo a change on each page it touched |

`notebook_page_search` and `notebook_block_search` are indexes that triggers keep up to date. They match any three letters or more in a row, as chat search does.

Block kinds match what the app's editor already has: paragraph, heading, list, numbered list, checklist, callout, divider, passage, link, person, table and question. A `picture` block holds one of [the live stage's pictures](live-stage.md) with its plain text, so what the agent drew while talking can stay on the page. An app that doesn't know a kind shows its text.

**Changes, not whole pages.** The app and the agent send small operations (`insert`, `change`, `move`, `remove`, `title`, `layout`) with an operation id and the revision they started from. The server applies them all or none. Operations on blocks nobody else touched are accepted even if the page moved on. A block changed since is a conflict: the server returns the current one and the app keeps the reader's text. Sending the same operation id again changes nothing.

A move counts as an edit of the block, so changing the words of a block that moved since is a conflict too. The layout is the exception: the last one chosen wins.

**Undo.** Each part of a page remembers which change it is the result of. Undoing a change puts back only the parts that still are its result, on every page it touched, so later edits stay. The answer lists what it left alone. A page the change had made goes away if nothing was added since, and stays without the untouched blocks otherwise. Undoing twice is the same as undoing once. An undo raises the revision, so an app that missed it gets a conflict instead of overwriting it.

**What an automatic change may not do.** The domain refuses a `tidy` change that edits, moves or removes a block the reader wrote or edited, renames a page they named, changes a layout they chose, or deletes a page with anything of theirs. The whole change is refused with `notebook_written_by_reader`. A block belongs to the reader from the moment they edit it.

**Places.** A block an agent wrote about a book carries the furthest place it depends on, per book and edition, and a later agent edit can only move that forward. An agent's words on a book's page are refused without one (`notebook_place_required`). When a model reads a page it gets only blocks at or before the reader's current place. A [private book](book-space.md) gives a model nothing and takes nothing from it. The reader always sees the whole page.

| Limit | Value |
|---|---|
| Pages for each reader | 10,000 |
| Blocks on a page | 2,000, 500 when it is made |
| Text on a page, and in a block | 2,000,000 and 20,000 characters |
| Title | 200 characters |
| Operations in a change | 200 |
| Sources for a block | 20 |
| Fields and spans of a block | 64 KB |
| History | The newest 500 changes of a page |
| A deleted page | Can be brought back for 30 days |

**Backups and exports.** A backup and a restore keep pages, links and history as they are. The account export holds them in `wordperch.json`, with one Markdown file for each page, and an import puts back the pages that aren't there. Forgetting a book deletes the pages that belong to it, and deleting the account deletes them all. `backup export-since`, the [rollback tool](../WP-10-OPERATIONS.md), doesn't carry pages yet.

### Inside the server

[`wordperch-notebook-api`](../../../crates/notebook-api) is what later work builds on. Nothing calls it for a model yet.

| Call | Does |
|---|---|
| `apply` | Applies one change across several pages, as `reader`, `talk`, `chat` or `tidy`: all of it or none |
| `undo` | Undoes a change on every page it touched |
| `scraps` | A book's highlights, notes and questions that no page uses yet, up to the reader's place |
| `readable` | A page with only what a model may read now |

Alternatives considered:

- **One document per page, saved whole.** Simpler, but typing while the agent writes would lose one side, and there would be no author for each block.
- **A CRDT.** It would merge offline edits from several devices without conflicts. It adds a large dependency on both sides, for a notebook one person writes in. The operations above leave room for it.
- **Turning every existing note into a page.** It risks old notes and breaks installed apps, and scraps are useful as they are.

## API

| Route | Does |
|---|---|
| `GET /api/v2/me/notebook` | What the Notes tab shows: recent pages, a journal for each book and one thing worth knowing |
| `GET /api/v2/me/notebook/pages?q=&book=&kind=&before=` | Finds pages, newest first, 60 at a time |
| `POST /api/v2/me/notebook/pages` | Makes a page, with up to 500 blocks to start with |
| `GET /api/v2/me/notebook/pages/{page}` | One page with its blocks, what it links to and what links to it |
| `DELETE /api/v2/me/notebook/pages/{page}` | Deletes a page and returns the change, which can be undone for 30 days |
| `POST /api/v2/me/notebook/pages/{page}/changes` | Applies operations and returns the page's new revision, the change and the blocks it touched |
| `GET /api/v2/me/notebook/pages/{page}/changes?before=` | What was changed, newest first, 50 at a time |
| `GET /api/v2/me/notebook/pages/{page}/markdown` | The page as Markdown |
| `POST /api/v2/me/notebook/changes/{change}/undo` | Undoes one change, across every page it touched, and says what it left alone |
| `GET /api/v2/me/notebook/books/{book}?before=` | A book's journal: its pages, open questions and scraps not filed yet |

- **Order and nesting.** Blocks come in the order they are read. `depth` says how far one is nested under the blocks before it.
- **Kinds** are the names the app's editor uses: `paragraph`, `heading`, `list`, `ordered`, `checklist`, `callout`, `divider`, `passage`, `link`, `character`, `table`, `research` and `prompt`, plus `picture`. A `prompt` is an open question until its `answer` field is filled in.
- **Links.** A `link` or `character` block names the page in its `id` field. Words inside a paragraph link with a span whose `href` is `wordperch:page/` and the page's id.
- **Sources.** `sources` lists every highlight, note, question or passage a block was made from. A scrap counts as filed once a block on a page names it. A page's `chapter` is the earliest one among its blocks' sources.
- **Conflicts** answer 409 with `notebook_changed`, the page's card, the blocks that changed and the ids of those that are gone.

The task stream sends `{"type": "notebook", "page": "…", "revision": 7, "change": "…"}` to that reader. Installed apps skip event types they don't know. Pages are in search, the account export and backups, and are deleted with the account. Markdown export keeps links as `[[Title]]`.

## The agent's tools

Typed chat and live talk get the same tools: `list_pages`, `read_page`, `write_page`, `change_page`, `link_pages` and `undo_page_change`. A tool that writes works only when the reader's newest words ask for it, or while they are talking to an open page. Every write is a `notebook_change`, so all of them can be undone. Tidying has no tools. It returns its operations as data, and the server checks them against the rules before applying any.

## Later

Editing offline on several devices, tables of data, blocks from plugins, sharing a page and two-way sync with Obsidian. One-way export to Obsidian already exists.

## On the phone

The Notes tab, a book's journal and the page are built for the phone. Tablet, web and TV keep the earlier Notebook, and so does **All highlights and notes** inside the phone's tab: practice, compare, suggestions and export are there. A browser window as narrow as a phone gets the phone's tab.

| Part | Where |
| --- | --- |
| Tab, journal and page | `apps/flutter/lib/reader/notebook` |
| Lines, steps, drafts and undo, without Flutter | `lib/domain/notebook` |
| Saving, retries and conflicts | `lib/data/notebook` |

**A page has its own small editor.** The AppFlowy editor in `lib/ui/editor` holds a whole document in one state, with its own typing and selection. A page needs one line at a time to fade, lift, move and be saved, words inside pictures that can be changed, the phone's own text field for VoiceOver and dictation, and 500 lines that are built only as they come into view. So each line is drawn as plain text, and one native text field moves to the line that was tapped. Notes that already exist keep the AppFlowy editor.

**Typing is never lost.**

- Every change is written on the phone first, then sent as small operations after a pause of 0.7 seconds. What wasn't sent is sent again later, also after the app was closed.
- If the page changed elsewhere, the app reads it and applies the reader's own changes on top. The line being typed is never replaced.
- A page deleted elsewhere while the reader was writing on it becomes a new page with all its lines.
- If the server refuses a change or something is full, the page says so and the words stay on the phone.
- Deleting a page sends its last words first, so undoing the delete brings them back.
- A new page nobody wrote on is never saved.

Undo takes back an agent's newest change first, then the reader's own steps, then earlier changes from the server.

Every line can also be moved from its menu, and from VoiceOver's actions, without dragging.

To check it, run `flutter test test/page_writer_test.dart test/note_page_test.dart test/domain/notebook` in `apps/flutter`, and `tests/integration/flutter_notes_tab.py` against a server and the release reader. In Studio, the scenes are `notes`, `journal`, `notePage`, `notePageLong` (500 lines) and `notesOlder`. The sample pages are made up.

## The visual pieces

None of these is in the app yet. They wait for the finished book, tidying, talking to a page and own rules. Their words are in `lib/reader/notebook/visual_words.dart`.


`apps/flutter/lib/ui/notebook/visuals` holds the parts that move. Each takes plain values from `lib/domain/notebook_visuals`, the book's `CoverTint` and a `NotebookCopy` for its words. None of them knows the server.

| Piece | Mount it with | It reports |
| --- | --- | --- |
| `FinishedBookBody` | a `FinishedBook`, inside a `CustomScrollView` because it is a sliver | sources to open, another book to open |
| `BookMapView` | a `BookMap`, and a `BookMapController` to choose a thing or a chapter from outside | sources to open |
| `TidyStage` | scraps, finished notes and `tidied`; set `watched: false` when nobody saw it happen | a note or scrap to open, and when it settles |
| `TidiedLine` | the count, its state, and how many lines were left alone | undo |
| `SpokenLine` | the note's words, and a `WordsArrival` saying where the spoken words are on screen | when the line settles |
| `SheetLayoutPicker` and `NoteSheetView` | a `SheetNote` and a `SheetLayout` | the layout chosen |
| `RuleList` | the rules in the reader's own words, with an optional note about a clash | add, change and remove |

A statement with no source is dropped unless the reader wrote it (`mine: true`). Hide the spoken words when you hand over a `WordsArrival`, because the line draws them from that moment. Keep the same `BookMap` object while the page is open. A new one is laid out again.

`MapLayout` works out positions from the whole book, so a thing stays put while the chapters change. It tries several arrangements with a fixed sequence of random numbers and keeps the clearest. A relation that has no room for its words is listed on the card instead. A map keeps the 24 best connected things.

Contents are laid out once and moved while painting (`MovingStage`, `Flow` and one ticker of springs). Reduced motion replaces each movement with a short fade or an immediate change.

To review them, build the separate entry point and serve `build/web`:

```bash
cd apps/flutter
flutter build web --profile --no-web-resources-cdn -t lib/studio/notebook_visuals/main.dart
```

Open it with `?book=novel&part=whole`. `book` is `novel`, `essay`, `sparse` or `stress`. `part` is `whole`, `tidy`, `quiet`, `talk` or `layout`. Add `theme=paper`, `scale=2`, `language=es` or `motion=reduced`. In the console, `wpNotebook('tidy')`, `wpNotebook('chapter:12')` and `wpNotebook('slow:10')` drive it, and `wpNotebookFrames()` returns build, raster and frame times in microseconds.
