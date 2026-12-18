# Home's curated rows

Home keeps itself fresh without anyone maintaining it ([#99](https://github.com/StevenBuglione/wordperch/issues/99)). It has two parts:

- **Each reader's own rows,** from their library and reading history.
- **The household edition's themed rows,** from the calendar, the owner's dates and the library's own genres and tags.

The server builds the rows as data. Clients draw them with the design system's existing rows, so neither the rules nor the model design a screen.

| Part | Code |
| --- | --- |
| A reader's rows, and how an edition's rows narrow to them | [`HomeShelves`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/library/HomeShelves.kt) |
| Holidays, seasons and theme words | [`HomeCalendar`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/library/HomeCalendar.kt) |
| Editions, rotation, tagging and the model | [`HomeEditions`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/library/HomeEditions.kt) |
| The owner's controls | [`HomeRoutes`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/library/HomeRoutes.kt) |

`GET /api/v2/home` and `/api/v2/display/home` return the rows as `shelves`.

## A reader's rows

| Row | What it holds |
| --- | --- |
| Next in your series | For each series where the reader finished a book, the next book they haven't started. A started book stays in Continue reading. |
| Unread from authors you finish | Unread books by writers the reader finished at least one book from. From a series, only its first book, and only when the reader hasn't begun that series. |
| Short reads for tonight | Unread books that take under 2 hours at the reader's Reading speed. The app sends the speed as `wpm`. Out-of-range values use 250. |
| Back on your shelf | Books the reader started and hasn't touched for 6 months or more, most recently read first. When this row shows, they leave Continue reading. |
| Because you read | Books sharing genres with the book the reader finished most recently, closest match first. It leaves out that book's series and writers. |
| Seasonal and themed | The household edition's themed rows, narrowed to what this reader may open and hasn't read. |

Each row has a short "Why this row" line, such as "Under two hours at your reading speed" or "Halloween is on October 31".

### Rules

- **Size.** Each row needs at least 3 books, or it's left out, and holds at most 12. A book appears in only one curated row.
- **At most five curated rows.** When more qualify, they're kept in this order:
  1. A pinned or leading theme.
  2. Back on your shelf, Next in your series, Unread from authors you finish, and Because you read.
  3. The edition's other themes.
  4. Short reads for tonight.

  Catch up, Also reading, Up next and Recently added are unchanged. Borrowed, the books other readers lent this one ([lending](lending.md)), comes before Recently added and isn't one of the five.
- **The same all day.** The choice and order come from the reader, the date and each book's ID. Home doesn't reshuffle on every open, and it may change the next day. The date is the reader's own: the app sends its clock's offset from UTC as `utcOffset`, in minutes. Without one, or out of range, the server's time zone is used.
- **The reader's taste.** A themed row puts first the books whose genres come up most among the books the reader finished. Ties keep the edition's order.
- **Access.** Rows draw only on books the reader may open, through the catalog's library and age filters. An edition can list books from every library, but a reader only ever sees the ones they could open anyway. Finished books, hidden books and the Up next queue are left out.
- **When rows are built.** Only once the catalog has synced, and never for a search.

## The household edition

Each day has one edition: the themed rows in order, each with:

- a title;
- a "Why this row" line;
- a theme accent;
- whether it leads Home or is pinned;
- up to 40 candidate books.

Editions are saved, so an edition is the same for everyone on that day. A reader's Home never waits for one: a day without an edition gets the rules' edition at once.

### Themes

US holidays ramp up. Each shows from the start of its window, leads the themed rows from its peak, and is gone the day after.

| Theme | Window | Leads from |
| --- | --- | --- |
| For October nights | October | October 24 |
| Cozy reads for Thanksgiving | November 1 to Thanksgiving | 6 days before |
| Holiday reads | The day after Thanksgiving to December 26 | December 15 |
| A fresh start | December 27 to January 10 | December 31 |
| Love stories | February 1 to 14 | February 8 |
| Back to school | August 15 to September 15 | Never |
| Winter, spring, summer and autumn reads | Each meteorological season | Never |

The owner can add dates, such as a book club meeting, with a window of up to two months. Each date has words that match its books. An owner's date leads for its whole window.

A theme matches a book when one of its words appears as a whole word or phrase in the book's library genres or tags. So "Winter" and "Snow Stories" match winter, while "Fallout" doesn't match autumn. The catalog keeps each book's Kavita tags beside its genres (catalog format 6). The library protocol's `BookListing.tags` carries them, and the field is optional for other libraries. A row also needs at least 3 matching books.

### Rotation

Books featured in an edition sort last for the next 14 days, so a long season keeps changing. The rest are ordered from the date.

### The household model

The owner can let the household's pinned local Ollama model help in **Admin > Home**. It is off by default, and only a pinned local model is used. It does two jobs.

- **Tagging.** It tags books from their metadata, choosing from a fixed list: spooky, cozy, holiday, fresh-start, romance, school, winter, spring, summer and autumn.
  - It sees the title, genres, tags and up to 400 characters of the description. It never sees a book's text.
  - A book is tagged once. It is tagged again only when that metadata changes.
  - Each hourly run tags at most 64 books, 8 per request.
- **Arranging.** It chooses and orders the day's themed rows, and writes their titles and lines.
  - It sees only the themes, their reasons, book counts and common genres. It never sees a title, writer or description.
  - It may add up to two combined rows, each a theme with the genre most of its books share, such as "winter" and "mystery".
  - A pinned or leading theme stays first, whatever the model says.

Core checks every answer:

- Each row ID is one it offered, and appears only once.
- There are at most six rows.
- Titles are 3 to 40 characters and lines 8 to 80.
- Neither contains:
  - control characters, emoji, markup or links;
  - the title or writer of any book in the day's themes.

Anything wrong, a timeout, or the model being off or missing, means the rules' edition is used.

The server works on this hourly, starting soon after it starts.

- **Today's edition** holds once saved.
- **Tomorrow's edition** is tried with the model each hour until it passes, so the model's titles arrive with the next day.

### The owner's controls

**Admin > Home** (`/api/v2/admin/home`) shows today's and tomorrow's editions, with each row's books, line and source. From there the owner can:

- turn the household model on or off;
- turn any theme or date off;
- pin one, so it shows every day, first among the themes;
- freeze today's layout until they unfreeze it;
- add and remove their own dates.

A change shows on Home at once, except the model's titles, which arrive with the next day's edition.

## Clients

Each curated row is a Home row like the others. Settings > Reading > Home turns it on or off and sets its order on that device. All themed rows share **Seasonal and themed**. A themed row that leads today comes right after Continue reading, which is Catch up and Also reading. A row the server didn't send today stays out of the way.

Phones, tablets and the web show horizontal shelves, and a TV shows focusable rails. Under each title is the "Why this row" line, after a dot in the theme's accent. The accents are design tokens (`color.accent.*`: ember, amber, pine, frost, rose, bloom, tide and ink), with values for each colour mode.

## Verification

- `HomeShelvesTest` covers each reader rule, the limits and their priority, taste, Because you read, and narrowing an edition to what a reader may open.
- `HomeEditionsTest` uses a synthetic catalog and a scripted model to cover:
  - holiday windows and peaks, whole-word matching, and the owner's dates;
  - turning themes off, pinning, rotation and freezing;
  - the model's titles, order and combined rows;
  - what the model is sent, and each rejected answer;
  - tagging once per change;
  - the model staying silent while it is off.
- `CatalogTest` checks that Kavita's tags reach the catalog.
- `HomeRouteTest` checks that the first Home of the day makes and keeps the edition and still answers, for a reader whose Home writes as it reads.
- `HomeRowOrderTest` covers where leading themed rows go.
- These render scenes run at every size:
  - `home-curated`: the why lines, and the leading row placed before Next in your series;
  - `home-curated-off` and `home-curated-settings`;
  - `admin-home`: a theme turned off, one pinned, and the layout frozen.

The Playground's sample server sends three curated rows, the holiday one leading.
