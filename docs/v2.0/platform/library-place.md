# Places from the library

**Implementation record · December 24, 2026 · [#387](https://github.com/StevenBuglione/wordperch/issues/387).** A reader can start a book in their library's own reader, such as Kavita, and go on in WordPerch. Every screen shows the percentage of the place the book opens at.

The rules are in `crates/core/src/reading/library_place.rs` and `kavita.rs`. `library_progress` in `crates/library/src/catalog/states/library_place.rs` is the only calculation. Lists, Home, the book's page, the reader and the TV all call it.

## What a library's page means

| Book | A page in the library | Where it opens here |
| --- | --- | --- |
| EPUB, KEPUB, FB2 | One file of the book, counted from 0 | The start of that file, or the paragraph when the library names it |
| PDF with text | A real page, counted from 1 | The start of that page's text |
| Scanned PDF | A real page, counted from 1 | That page |
| Comic | A page, counted from 0 | That page |

Three cases are less exact. If the library counts another number of files than the book has here, the page is scaled to the files. If the book is one file here and the library counts more than 10 pages, it opens at that share of the text. With fewer pages, the others are taken for a cover and title pages. If a PDF's page starts aren't known, it opens at the start of the chapter that holds that share of the text.

Kavita counts a comic's pages from 0, as the [library protocol](library-protocol.md) asks. Nothing in an answer says so, so a library that counts them from 1 opens one page late.

The percentage is the share of the text before the opening place, exactly as for a place saved here. A library's own percentage is a share of its pages, so a long file and a one-line title page count the same there. The two can differ by 20 points.

## What the reader sees

| State | Reply |
| --- | --- |
| Started in the library, never opened here | `startedIn` has the library's name. The text isn't known yet, so there is no real percentage. `progressPercent` is still the library's share, for apps that don't know `startedIn`. |
| Every page read there | Finished, at 100%. |
| Its text was prepared, but the reader never opened it here | The same as above. |
| The reader opened it here, and no place is saved | It opens at the library's place, with `estimate: true` and revision 0. |
| A place is saved here | It opens there. The library never replaces it. |
| A place is saved here, and the library has a newer one further away | It opens at the place saved here. `library` in the progress reply has the other place, its percentage, its chapter's name and the library's name. |

While it opens a book, the server asks the library for the reader's current page and paragraph. It waits at most 4 seconds. If the library doesn't answer, the place from the last sync is used. This is one request more for each opening, 7 instead of 6 in the [large-library check](large-libraries.md).

A newer place is offered only when it is further away than it could be wrong by: the length of its file or page, or 2,000 characters when the library names a paragraph. Reading on here saves a newer place, which ends the offer. Nothing has to record that it was shown.

On a phone, the app shows the offer in the one notice above the controls: "In Kavita you’re at The far bank, about 71%", with "Continue from Kavita". It stays until the reader turns on, and leaves by itself. The device remembers which place it has shown (`readAt`), so each new place is offered once. Opening a particular passage offers nothing. After taking it, the notice has Undo. `offerLibraryPlace` in `apps/flutter/lib/reader/library_offer.dart` does this. The TV and the wide web layouts don't show the offer yet.

Lists, Home and the book's page say "Started in Kavita" while `startedIn` is there, and "About 39% read" for an estimate. `BookStanding` in `apps/flutter/lib/reader/book_standing.dart` has the words.

To take the offer, an app saves that place as it saves any other. To undo it, the app saves the earlier place again.

Opening a book saves no place, counts nothing as read and writes nothing to the library. A borrowed book never opens at the lender's place.

## What counts as opening

Some work needs a book's text without anyone reading it: looking at the book's page, an offline download, an export, a note, a question about the book, or the next book of a series. That work prepares the book with `Purpose::Background` or `Purpose::NextInSeries`, and an app sends `opening=false` to `prepareBook`. The place and percentage shown stay the library's own. `library_standing` decides this for every screen from `reader_open_edition.opened_at`, which is 0 until the reader opens the book.

A search never prepares a book. It looks for people only in books whose text is already here.

## What is stored

- `catalog_progress.anchor` is the paragraph the library named. It belongs to the page in the same row, so a sync that brings another page clears it. The place the server hears while opening a book is kept in this row too, so Home shows the same one afterwards.
- `catalog_book.only_chapter` is the library's own ID for the only book of a series. A sync writes it. When it is missing, the server asks for it once, the next time the book is opened.
- `reading_page` is where each page of a PDF begins in its text. An edition prepared earlier gets its rows the next time the book is opened.

The migration only adds these. Existing places, text and coverage stay as they are.

## Checks

`tests/integration/library_place.py` runs a server on a synthetic library and compares every screen's percentage with the opening place. The rules are tested in `crates/core/tests/reading_rules/library_place.rs`, and the calculation in `crates/library/tests/library_place.rs`.
