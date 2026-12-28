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
| [Helpers](creations.md) | 300 ms, and 500 ms for a preview or a press | Home with three helpers, their list and a page, `POST /api/v2/me/helpers/preview` and a press. A run that comes due by itself has a second, and the server may grow by 60 MB |

Two commands check a build against them, on the binaries `tools/dev/rust-gate conformance-build` makes:

| Command | What fails it | Where it runs |
| --- | --- | --- |
| `tools/dev/rust-gate large-run` | A path takes more instructions or Kavita calls per request than its ceiling in `tests/integration/large_library.py` | The main gate's large lane, about a minute |
| `tools/dev/rust-gate large-time` | Any single request's p95 is over its path's budget | By hand, on a machine with nothing else to do |

The gate counts instructions because the builder it runs on is busy. The same request's p95 there moved several times over from one run to the next, so a check on time would fail at random or allow too much. The instructions a request takes don't depend on what else the machine is doing. Each ceiling is about a quarter above what the path took when it was set: room for a processor that picks other instruction sets, but not for one more pass over the library. Kavita calls are counted because waiting for Kavita takes no instructions. Work that follows the clock would make a slow run look different, so the measurement keeps it apart: the catalog doesn't refresh meanwhile, the server first finishes what a sync leaves it to do, and the background comparison of a kept copy with Kavita's file, at most one every ten seconds for each book, has a limit of its own. So does the server's own look whether Kavita can be reached, about once in five minutes. It carries no reader's key, so the stand-in Kavita counts it apart. Lower a ceiling after an approved improvement, and raise one only with a reason in the commit.

`large-time` reports the sample size, p50, p95 and p99 of each path. Helpers are measured by `tests/integration/helpers_large.py`, which `large-time` runs after the others. A reader without helpers is what `large-run` counts, so its ceilings also hold that they cost such a reader nothing that shows. It judges the slowest request by its own p95, so one slow order or query can't hide among fast ones. It then changes most of the library's series and measures again while the refresh runs. `tests/integration/conformance.py --load` still measures a reader's routes under load.

The latest figures are in [the performance baseline](rust-baseline.md#a-library-of-20000-books).

## The benchmark library

The library is generated from a seed, and served by a stand-in Kavita (`large` in `crates/testkit`). Nothing of it is committed. `crates/server/tests/large_library.rs` runs the real server on a smaller one, and changes the library while a reader pages, searches and browses.

- **Shape.** About 20,000 books in series of one to fourteen, by 2,400 made-up writers. A few writers have written a great deal, and most have written one or two books.
- **Hard cases.** Some titles repeat, some are long, and some are in other scripts (Cyrillic, Greek, Japanese, Korean) or carry accents. Some series skip numbers, and some books have no cover.
- **Two readers.** Some series are in a second library or rated for older readers. Reader 1 sees everything. Reader 2 sees only the first library, with an age limit, which checks that results stay separate per reader.

## Decision

- **Cursors carry a place, not a page number.** A shelf cursor holds the last book shown: its sort keys, its series and the book itself. It also holds the shelf's total. The next page starts after that book, at the place in its series it has by then, so a volume added or removed before it shifts nothing. A book added or removed meanwhile never makes another repeat or go missing, and later pages don't count the shelf again. The books being read are paged the same way, by when each was last read. Cursors stay encrypted, bound to the reader and their filters, and expire after 15 minutes. They can now be up to 1,024 characters.
- **Two-phase pages.** A page first sorts narrow rows (sort keys and the row ID), then reads each book's facts and writers for that page only. Before, every book's writers were looked up before sorting.
- **An agent's shelves are read the same way.** `get_shelf` leaves private books out in the query itself, so a page deep into a long shelf is one sort and one page of facts, whatever its `offset`.
- **Stored sort keys.** Each catalog book stores its first writer's name (`author_key`, V77) for the Author order. Each series stores its first book and main writer, set at sync, for the series list. Title sort keys are capped at 80 characters: titles that match that far are ordered by their series and place.
- **Search uses FTS5.** `catalog_search` indexes each book's title, its series' name and its writers, ignoring case and accents, and matches from the start of any word. Triggers keep it in step as a sync adds, removes or renames books and series. Search reads only the books, series and writers that match. The nearest-spelling suggestion reads only names, never whole books.
- **Age limits follow Kavita.** See [Age limits](library-identity.md#age-limits).
- **Incremental refresh.** The catalog was already incremental. A sync lists every series, one call per 200, and reads books again only for series whose revision changed, six at a time. The shelf, search and Home answer from the catalog meanwhile. The listing is stored a thousand series at a time and the books eight series at a time, so a reader's own saves don't wait long for the refresh.
- **Reading takes no turn at writing.** SQLite has one writer. Browsing used to take the writer's turn just to check whether a refresh was due, whether a loan had ended or whether today's Home was chosen, and so waited for the refresh's own writes. These checks now read first, and write only when something has to change.
- **Home reads a snapshot.** Once a reader's catalog is in, Home takes its newest series, the series being read and their writers from the catalog, not from Kavita. Kavita is still asked who the reader is and what they may see, and the catalog refreshes in the background, so a series added in Kavita reaches Home with the next refresh (at most 15 minutes). The curated rows come from an in-memory snapshot of every book with what Home picks from: titles, series, places, lengths, genres, tags and writers. A refresh builds the next snapshot in the background when it ends, and Home answers from the last one until then. Home now considers every book, not just the first 5,000. Each book's daily pick key is computed once, not on every comparison. A reader's curated rows are kept with what they were worked out from: the catalog version, the reader's libraries and age limit, their history, the day and hour, their reading speed and the edition's themes. Returning to Home with all of these unchanged shows the same rows without another pass over every book.
- **A new library looks again soon.** A catalog counts as fresh for 15 minutes after a sync. A library whose last sync found no book is asked again after one minute, so the first books an owner puts into Kavita show the next time the app is opened. Until all of those first books are stored, the shelf shows Kavita's own list, even when Kavita goes away halfway through.
- **One round trip to confirm the reader.** Every request asks Kavita for the reader's account and libraries. It now asks for both at once instead of one after the other. The libraries' answer is used only once the account is confirmed, and an account failure is still the one reported.
- **Reopening a book.** Opening a book confirms with Kavita that the reader may read it, as before. It also asks for the book's series in the same round trip as the reader's account, and for the series' files too unless the book was verified within the hour, when they aren't needed. The book's file is fetched again only when it may have changed:
  - after a reader opens a book, WordPerch notes the catalog's revision of its series;
  - while that revision is unchanged, for an hour at most, a later open uses the copy already prepared, with no download;
  - a file replaced in Kavita changes its series' revision, so the next open after the catalog's refresh (at most 15 minutes) fetches and checks the new file;
  - a fetched file whose digest matches the copy already prepared is not read again;
  - the server forgets these notes when it restarts, so the first open after a restart always fetches the file.
  - a reopen that uses the verified copy skips the background work of a full open. The open that verified the copy already fetched the next book in the series, and no new file needs older ones evicted.
- **Resuming reads Kavita's place in the same check.** Reading where a reader left off asks Kavita for its live place in the book while it confirms the reader may read it. Before, it confirmed the reader twice: once to read Kavita's place, then again for the edition.
- **What is being read is found without walking past the rest.** Every page asks which books have a page read. An index holds only those rows (`catalog_progress_read`, V145), so the answer no longer costs a look at every unread book. Every query writes the condition out as `pages_read > 0`. A bound number there would make SQLite prepare the query again on every run. Home, a catalog page and a search each take about 32 million instructions less.
- **Database connections are kept.** Opening a SQLite connection costs several milliseconds, and resuming a book reads many times. `wordperch-store` keeps one writer connection on its own thread and a pool of reader connections.
- **People in search.** Search also finds people in the books a reader has started. It now checks those books against the catalog, as it does the books it lists, and searches them all at once. Before, it asked Kavita about each book in turn.
- **Long replies are compressed.** See [Compressed replies](rust-server.md#compressed-replies).
- **Clients.** The cover grid was already a lazy grid keyed by book ID. It now loads the next page when the reader comes within 600 pixels of the end, with Show more kept for when a page fails. It also drops a book that arrives twice, because a repeated key would crash the grid. When a book is closed, the grid reads its first page again and then only the pages on screen, and each other page when it is scrolled to. It reads everything again, as it always did before, when the first page or the total has changed or a page's cursor has expired.

## Limits

- The Series and Authors lists still arrive whole. With stored summaries they fit the catalog-page budget at 20,000 books. Paging them would mean reworking their A–Z layout, so that is left until a library outgrows the budget.
- Until the first sync ends, the shelf pages by Kavita's page numbers. The cursor also names the last few series shown and the library's size, and the next page starts after them wherever they are by then. When none of them is on the page and the size has changed, the server looks on: up to ten pages further after additions, up to three pages back after removals. So nothing repeats or goes missing, and an unchanged library still costs one request a page. A library that changes by more than that between two pages can still repeat or miss a series until the sync ends.
- Prefix search doesn't find a word from its middle: "arbor" doesn't find "Harbor". Japanese and Chinese titles match from the start of each run of characters.
- The budgets time the server with Kavita on loopback. A Kavita across the network adds its own round trips to every request, and opening a book also waits for its file to download.
- The first sync asks Kavita for each series, so with a real Kavita it can take minutes for 20,000 books. Until then the shelf and search fall back to asking Kavita directly. Later refreshes read only the series that changed.
