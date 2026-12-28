# Chapter names

**Implementation record · December 24, 2026 · [#370](https://github.com/StevenBuglione/wordperch/issues/370).** WordPerch names chapters from the book's own table of contents. A name is never made up: where the book gives none, the server sends none, and the app shows how the section [begins](#sections-without-a-name).

The code is `crates/content/src/contents.rs` (the rules), `crates/content/src/epub/outline.rs` (EPUB and FB2) and `crates/http/src/api/prepare/contents.rs` (keeping and serving).

## What each format gives

| Format | Where names come from | What stays without a name |
| --- | --- | --- |
| EPUB 3 | The navigation document's `toc` list. If it has no usable entry, the NCX. | Files the list doesn't mention. |
| EPUB 2 | The NCX `navMap`. | The same. |
| KEPUB | The same as its EPUB. Kobo changes neither file. | The same. |
| FB2 | Each section's `<title>`, at every level, from the converted book. | Sections without a title. The converter's own "Chapter N" labels are not used. |
| PDF | The bookmarks, up to three levels. They work for scans too, where they name pages. | A PDF without bookmarks, and pages before the first one. |
| CBZ, CB7, CBR | `Bookmark` on a page in ComicInfo.xml. Few comics have it. | All other pages. |

## Library sources

The names always come from the server's own copy of the book, whichever source it came from.

- **Kavita** can list an EPUB's chapters, but WordPerch doesn't ask it. Preparing a book already downloads the original, which has the same table of contents. Reading it there takes no further request, works while Kavita is away, and gives each entry's exact place in the stored text.
- **Folders** and every other source hand over the file itself, and no table of contents.

## How entries and sections are matched

A *section* is one file of an EPUB, one part of a PDF or one page of a comic. A book's entries and sections often don't match one to one, so book detail has both:

- `contents` is the table of contents in the book's own order. Each entry has a `title`, a `depth` (0, 1 or 2), and its place as `href` and `offset`.
- `sections[].title` and `depth` name a section, when an entry begins at the section's start.

| Shape | What the server sends |
| --- | --- |
| An entry into the middle of a file | It is in `contents`, at the place its fragment marks. It doesn't name the section, unless no more than 256 characters come before it. |
| Several entries in one file | All are in `contents`. The first names the section. |
| Entries at the same place, such as a part and its first chapter | Both are in `contents`. The deepest names the section. In a PDF the first does, since bookmarks there only say which page. |
| A part that isn't a link | It begins where its first linked entry does. Without one it is left out. |
| A file without an entry | No name. It may be the rest of the chapter before it, a dedication or an advertisement, and the book doesn't say. |
| Front matter before the first entry | No name. |
| A fragment that isn't in its file | The start of the file, as other readers do. |
| An entry that leads outside the reading order | Left out. |

A single place, such as a bookmark, a note or a line in the notebook, takes the last entry at or before it. So a note on a part's own page says the part, never the chapter after it, and a note before the first entry has no name. Every screen says it with the same words: `chapterSpoken` in `apps/flutter/lib/reader/chapter_name.dart`.

Three kinds of name are left out because they say nothing: a name without a letter or digit, a name that is only the file's (`index_split_003`), and a name that three or more entries share when they make up over half of the list (a book that calls every chapter "Chapter").

## Sections without a name

A section that the book gives neither a name nor a number was called "Chapter N" before, after the count of its file. A reader who looks for Chapter 5 of the printed book then ends up somewhere else, so the count is never shown. The section is told by what is in it:

| The section | Field | What the app shows |
| --- | --- | --- |
| Has words | `sections[].opening` | Its first line in quotation marks, “The tide was out…”. A line longer than 48 characters is cut at a word. |
| Has a picture and no words | `sections[].picture` | "Picture" |
| Is empty, or its contents haven't been read | none | Its place, "3 of 30" |

- The server sends both in book detail and when a TV opens a book. It sends them for every section of a book without any names. In a book with names it sends them for unnamed sections of 1,000 characters or more. A shorter one is still "Opening pages" or the chapter before it, "continued".
- The words are read from the stored text and the picture from the book's file, once while the server runs (`crates/http/src/api/prepare/contents/beginnings.rs`). A page without words in a PDF or a comic is a picture. Without the file, nothing is said about a section without words.
- Only a reader who may open the book gets them. WordPerch Intelligence and other agents never do.
- The app has one function for it, `sectionName` in `apps/flutter/lib/reader/chapter_name.dart`. Contents, Find in book, the TV's Contents and chapter cards, the TV remote on a phone, "Read next", the player and the lock screen all take it from there.
- A copy saved on a phone gets the first words when it is opened with a connection, like names.

## Where names appear

| Place | Field |
| --- | --- |
| Contents and the reading screens | `contents`, `sections[].title` and `sections[].depth` in book detail. A TV gets the section names when it opens a book. |
| The book's page and Home | `chapterTitle` beside `chapter` |
| Bookmarks and highlights | `chapterTitle` beside `chapter` |
| Highlights and notes, for one book and in the list of all | `chapterTitle` beside `chapter` |
| Citations in a chat | `chapterTitle` beside `chapter`, when a chat is read |
| The notebook | `chapterTitle` beside `chapter` on a page's card, a question and a scrap. An opened page has `chapterTitles`, the names by the block they belong to. In a book's journal, notes of a chapter without a number stand under its name, in the book's order: `unnumbered` says after which number each comes. |
| "Where You Stopped" | `lastLinesTitle` in the book's `catch-up` |
| Automations | `chapter.name` and `highlight.chapterName` for a webhook, and above the notes in a Markdown export. A plugin's hook [hears it](automations.md) through `event-chapters`. |
| Recaps | The `title` of `recap-scopes`. In a book with printed numbers it is the title of the chapter with that number, not of the file with that count. Without a name it is still taken from the chapter's heading, as before. |
| Study pages | `chapterTitle` beside a source's `chapter`, only where the book prints no number for it. |

All of these fields are optional, so an older app or plugin ignores them. The name of a chapter the reader hasn't reached can give the story away, so it is never sent to a model or shown in an answer. What WordPerch Intelligence is told about a book's sections, and a notebook page it reads, have the [printed number](#printed-numbers) only. The headings it knows are those in the text the reader has read.

A live voice says the printed number of a chapter it moved to. Where the book prints none, it says the name if the reader has reached the chapter, and otherwise "a later chapter" (`called` in `crates/intelligence/src/voice/places.rs`). The picture of the book's edge needs numbers, so a book without them shows the passage instead. A reply that waits in the Inbox follows the same rule. It says "Chapter 5" only where the book prints that number, and otherwise "a later chapter", never the name (`held` in `crates/reading/src/inbox.rs`).

## Printed numbers

A chapter's number is the one the book prints ([#385](https://github.com/StevenBuglione/wordperch/issues/385)). Counting files was wrong where one file holds several chapters: Chapter 23 of *Pride and Prejudice* was "chapter 6". [Which chapter](../intelligence/test-me.md#which-chapter) has the rule for reading numbers from a table of contents. `tests/fixtures/printed-chapters.json` has its cases, which the app's tests read too.

`reading_chapter` keeps the result for each edition, as stretches of text in the book's order:

| Column | Meaning |
| --- | --- |
| `href`, `utf16_offset`, `ends` | Where the stretch is. Every file has one at 0, and together they cover the book. |
| `number` | The printed number. NULL for a preface, a part's own page, and a book whose numbers can't be trusted. |
| `title` | The heading as the table of contents writes it. |
| `starts` | 1 where a chapter begins, 0 where it goes on. A part's own page opens the chapter after it: the page is 1 and has the part's title and no number, and the chapter's heading is 0. |
| `listed` | 1 for what a list of chapters shows. Covers, parts and licences are 0. |
| `words` | The file's words times the stretch's share of its text. |

- The rows are written when a book's table of contents is first read. In the background the server does the same for books with a note or a reading place: one book at a time, after nobody has read or listened for five minutes. `reading_chapter_look` says which books were looked at, so it goes on after a restart and tries a missing file once, until the book is opened again.
- Raise `RULE` in `rules/numbers.rs` when the rule changes, and every book is looked at again. Nothing here is a reader's, so the rows can always be made again.
- In a list of chapters and for the time left, a part's page counts as the beginning of the chapter it opens. `whole_chapters` in `crates/reading-api/src/printed.rs` puts the two together, with the chapter's number and title.
- Until then there are no rows, and no number is shown. No number is better than a wrong one.

Notes, highlights, bookmarks and notebook sources keep the number they were stored with, but it is never shown. Their number is looked up by their place whenever they are listed, exported or given to a model, and a number that an app sends back is ignored. Something without a place has no number.

In what WordPerch Intelligence reads, a part without a number has a key of its own: 0 before chapter 1, and -3 after chapter 3. The key only tells parts apart in the tools. It is never sent to an app as a chapter. In a book without any printed numbers the files are counted, and the tools tell the model never to say those numbers. X-Ray and Search then say only how often someone is mentioned: the server sends 0 as their first chapter, and the app leaves it out.

A study page, `recap-scopes` and the X-Ray say `numbered: false` for such a book. Their chapters are then counted files, which an app uses to ask again and never shows. The field is left out for every other book, so an older app reads the same answer as before. The app asks one function whether a number may be shown, `printedChapter` in `apps/flutter/lib/domain/study_page.dart`. Without a number a study page shows the chapter's name, and without a name it says "This chapter", "Passage" or "So far". Exports, webhooks and the Inbox don't count files either: a place in a book whose contents haven't been read has no chapter there.

## Books prepared earlier

Names are read from the kept original, not stored with the text, so an earlier book gains them without being prepared again. The text, the reader's places and the coverage don't change. The database only gains the [printed numbers](#printed-numbers).

The result is kept as `staging/pages/<digest>/contents-1.json`, and stays when the original is evicted. Raise `VERSION` in `contents.rs` when the rules change, and every book is read again.

- Preparing a new book reads its names at once, so lists have them from the start.
- Opening a book or its page reads the names if they aren't kept, and waits at most two seconds. After that it answers without them, and the reading goes on for next time.
- Lists never wait. They use the names already kept, and the server reads the others afterwards.
- A book whose original was evicted before its names were read has none until it is opened and downloaded again.
- A book saved on a phone gets new names when it is opened with a connection. Only the names and the rest of the book's detail are replaced, and no text is fetched again (`renameChapters` in `lib/data/offline/saved_books.dart`). An answer without names never removes the ones the phone has, and a copy of another edition stays as it is.

## Untrusted input

A table of contents is somebody else's file. A bad one never stops a book from opening. The limits are 1 MiB for the file, 2,048 entries, three levels and 200 UTF-16 units for a title. HTML tags, control characters, and invisible and direction-changing characters are taken out of titles. Links are resolved inside the book only. PDF bookmarks and CBR archives are read in the sandboxed content helper.

## Tests

`tests/fixtures/contents.py` writes a synthetic book for each shape above, including one without a table of contents, one whose entries are all called "Chapter" and a hostile one. Run it with `--check` to confirm the committed files match. `crates/content/tests/contents.rs` reads them, and `crates/http/src/api/prepare/contents/tests.rs` checks a book prepared earlier.

## Cost

Measured with release builds on December 24, 2026, on synthetic books. The first column is the time to read a book's text when it is prepared, for scale.

| Book | Reading the text | Reading the names, once | Afterwards |
| --- | --- | --- | --- |
| EPUB, 40 files of 25 kB, entries without fragments | 16 ms | 0.3 ms | 0.02 ms |
| The same, every entry with a fragment | 16 ms | 15 ms | 0.02 ms |
| EPUB, 100 files of 75 kB, every entry with a fragment | 119 ms | 110 ms | 0.04 ms |
| PDF, 600 pages, 6 bookmarks | 217 ms | 8 ms | not measured |

A fragment costs more because its file is read again to find the place. Afterwards means reading the kept result from its JSON. While the server runs, it usually has it in memory.
