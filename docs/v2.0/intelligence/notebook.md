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
| `notebook_page` | A page: its reader, title, kind (`page`, `idea`, `person`, `question`, `story`, `book`), book if it has one, layout, revision and times. A page needs no book. |
| `notebook_block` | One block of a page: a stable id, its order, kind, text, fields, author (`reader` or `agent`), the scrap or passage it came from, and the furthest place it depends on |
| `notebook_link` | A link from a block to another page, so a page can list what links to it |
| `notebook_change` | One change: who made it (`reader`, `talk`, `chat` or `tidy`), one line about it, what it did, how to undo it, and whether it was undone |

Block kinds match what the app's editor already has: paragraph, heading, list, numbered list, checklist, callout, divider, passage, link, person, table and question. A `picture` block holds one of [the live stage's pictures](live-stage.md) with its plain text, so what the agent drew while talking can stay on the page. An app that doesn't know a kind shows its text.

**Changes, not whole pages.** The app and the agent send small operations (`insert`, `change`, `move`, `remove`, `title`, `layout`) with an operation id and the revision they started from. The server applies them all or none. Operations on blocks nobody else touched are accepted even if the page moved on. A block changed since is a conflict: the server returns the current one and the app keeps the reader's text. Sending the same operation id again changes nothing.

Alternatives considered:

- **One document per page, saved whole.** Simpler, but typing while the agent writes would lose one side, and there would be no author for each block.
- **A CRDT.** It would merge offline edits from several devices without conflicts. It adds a large dependency on both sides, for a notebook one person writes in. The operations above leave room for it.
- **Turning every existing note into a page.** It risks old notes and breaks installed apps, and scraps are useful as they are.

## API

| Route | Does |
|---|---|
| `GET /api/v2/me/notebook` | What the Notes tab shows: recent pages, a journal for each book and one thing worth knowing |
| `GET /api/v2/me/notebook/pages?q=&book=&kind=&before=` | Finds pages, newest first |
| `POST /api/v2/me/notebook/pages` | Makes a page |
| `GET`, `DELETE /api/v2/me/notebook/pages/{id}` | One page with its blocks and what links to it |
| `POST /api/v2/me/notebook/pages/{id}/changes` | Applies operations and returns the new revision and the change |
| `GET /api/v2/me/notebook/pages/{id}/changes` | What was changed, newest first |
| `POST /api/v2/me/notebook/changes/{id}/undo` | Undoes one change, across every page it touched |
| `GET /api/v2/me/notebook/books/{book}` | A book's journal: its pages, open questions and scraps not filed yet |

The task stream sends `{"type": "notebook", "page": "…", "revision": 7, "change": "…"}` to that reader. Installed apps skip event types they don't know. Pages are in search, the account export and backups, and are deleted with the account. Markdown export keeps links as `[[Title]]`.

## The agent's tools

Typed chat and live talk get the same tools: `list_pages`, `read_page`, `write_page`, `change_page`, `link_pages` and `undo_page_change`. A tool that writes works only when the reader's newest words ask for it, or while they are talking to an open page. Every write is a `notebook_change`, so all of them can be undone. Tidying has no tools. It returns its operations as data, and the server checks them against the rules before applying any.

## Later

Editing offline on several devices, tables of data, blocks from plugins, sharing a page and two-way sync with Obsidian. One-way export to Obsidian already exists.

## The visual pieces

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

Open it with `?book=novel&part=whole`. `book` is `novel`, `essay`, `sparse` or `stress`. `part` is `whole`, `tidy`, `quiet`, `talk` or `layout`. Add `theme=paper`, `scale=2` or `motion=reduced`. In the console, `wpNotebook('tidy')`, `wpNotebook('chapter:12')` and `wpNotebook('slow:10')` drive it, and `wpNotebookFrames()` returns build, raster and frame times in microseconds.
