# Large libraries

Decision record for [#77](https://github.com/StevenBuglione/wordperch/issues/77). A library of tens of thousands of books stays quick to browse, search and resume.

## Budgets

These are server times at the 95th percentile on the development workstation, measured against a generated library of 20,000 books.

| Path | Budget | What is timed |
| --- | --- | --- |
| Home | 300 ms | `GET /api/v2/home` for a reader with books in progress |
| Catalog page | 150 ms | `GET /api/v2/books` in every order, first pages and pages deep into the shelf; `GET /api/v2/series`; `GET /api/v2/authors` |
| Search | 200 ms | `GET /api/v2/search` for titles, series, writers, other scripts, accents and a word that matches nothing |
| Resume | 100 ms | `POST /api/v2/books/{id}/prepare` for a prepared book, then `GET /api/v2/editions/{id}/progress` |

`LargeLibraryBenchmarkTest` in the Kotlin server failed when a path went over its budget. It wrote a report with the sample size and the p50, p95 and maximum for each path (`WP_BENCHMARK_REPORT` kept a copy). M10 archived it with the Kotlin server; the Rust server has no budget test yet ([Kotlin test ledger](kotlin-test-ledger.md)).

## The benchmark library

`LargeLibrary` is a stand-in Kavita that the test generates from a seed each time. Nothing is committed.

- **Shape.** About 20,000 books in series of one to fourteen, by 2,400 made-up writers. A few writers have written a great deal, and most have written one or two books.
- **Hard cases.** Some titles repeat, some are long, and some are in other scripts (Cyrillic, Greek, Japanese, Korean) or carry accents. Some series skip numbers, and some books have no cover.
- **Two readers.** Some books are in a second library or rated for older readers. Reader 1 sees everything. Reader 2 sees only the first library, with an age limit, which checks that results stay separate per reader.

## Decision

- **Cursors carry a place, not a page number.** A shelf cursor holds the last book's place in the order: its sort keys, then its series and place in the series. It also holds the shelf's total. The next page starts after that book. A book added or removed meanwhile never makes another repeat or go missing, and later pages don't count the shelf again. Cursors stay encrypted, bound to the reader and their filters, and expire after 15 minutes. They can now be up to 1,024 characters.
- **Two-phase pages.** A page first sorts narrow rows (sort keys and the row ID), then reads each book's facts and writers for that page only. Before, every book's writers were looked up before sorting.
- **Stored sort keys.** Each catalog book stores its first writer's name (`author_key`, V77) for the Author order. Each series stores its first book and main writer, set at sync, for the series list. Title sort keys are capped at 80 characters: titles that match that far are ordered by their series and place.
- **Search uses FTS5.** `catalog_search` indexes each book's title, its series' name and its writers, ignoring case and accents, and matches from the start of any word. Triggers keep it in step as a sync adds, removes or renames books and series. Search reads only the books, series and writers that match. The nearest-spelling suggestion reads only names, never whole books.
- **Incremental refresh.** The catalog was already incremental. A sync lists every series, one call per 200, and reads books again only for series whose revision changed. The benchmark checks that a refresh after 25 series change reads exactly those 25.
- **Home reads a snapshot.** Once a reader's catalog is in, Home takes its newest series, the series being read and their writers from the catalog, not from Kavita. Kavita is still asked who the reader is and what they may see, and the catalog refreshes in the background, so a series added in Kavita reaches Home with the next refresh (at most 15 minutes). The curated rows come from an in-memory snapshot of every book with what Home picks from: titles, series, places, lengths, genres, tags and writers. The snapshot is rebuilt when the catalog changes. Home now considers every book, not just the first 5,000. Each book's daily pick key is computed once, not on every comparison. A reader's curated rows are kept with what they were worked out from: the catalog version, the reader's libraries and age limit, their history, the day and hour, their reading speed and the edition's themes. Returning to Home with all of these unchanged shows the same rows without another pass over every book.
- **One round trip to confirm the reader.** Every request asks Kavita for the reader's account and libraries. It now asks for both at once instead of one after the other. The libraries' answer is used only once the account is confirmed, and an account failure is still the one reported.
- **Reopening a book.** Opening a book confirms with Kavita that the reader may read it, as before. It also asks for the book's series, and the series' files, in the same round trip as the reader's account. The book's file is fetched again only when it may have changed:
  - after a reader opens a book, WordPerch notes the catalog's revision of its series;
  - while that revision is unchanged, for an hour at most, a later open uses the copy already prepared, with no download;
  - a file replaced in Kavita changes its series' revision, so the next open after the catalog's refresh (at most 15 minutes) fetches and checks the new file;
  - a fetched file whose digest matches the copy already prepared is not read again;
  - the server forgets these notes when it restarts, so the first open after a restart always fetches the file.
  - a reopen that uses the verified copy skips the background work of a full open. The open that verified the copy already fetched the next book in the series, and no new file needs older ones evicted.
- **Resuming reads Kavita's place in the same check.** Reading where a reader left off asks Kavita for its live place in the book while it confirms the reader may read it. Before, it confirmed the reader twice: once to read Kavita's place, then again for the edition.
- **Database connections are kept.** Opening a SQLite connection took about 5 ms on the loaded workstation, and resuming a book asked for more than 20 of them. `Store` now keeps up to 8 connections for the next caller. It keeps one only if it was handed back outside a transaction: its statements are closed, so it holds no old view of the data. A connection left in a transaction or failed is closed instead, and one idle for 30 seconds is closed. Pooling cut resuming a book in half.
- **People in search.** Search also finds people in the books a reader has started. It now checks those books against the catalog, as it does the books it lists, and searches them all at once. Before, it asked Kavita about each book in turn.
- **Clients.** The cover grid was already a lazy grid keyed by book ID. It now loads the next page when the reader is 18 covers from the end, with Show more kept for when a page fails. It also drops a book that arrives twice, because a repeated key would crash the grid.

## Limits

- The Series and Authors lists still arrive whole. With stored summaries they fit the catalog-page budget at 20,000 books. Paging them would mean reworking their A–Z layout, so that is left until a library outgrows the budget.
- Prefix search doesn't find a word from its middle: "arbor" doesn't find "Harbor". Japanese and Chinese titles match from the start of each run of characters.
- The benchmark times the server in process, with Kavita on loopback. A Kavita across the network adds its own round trips to every request, and opening a book also waits for its file to download.
- The first sync of a 20,000-book library takes several minutes, because Kavita is asked for each series in turn. Until then the shelf and search fall back to asking Kavita directly. Later refreshes read only the series that changed.
