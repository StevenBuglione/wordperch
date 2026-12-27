# Home's curated rows

Home keeps itself fresh without anyone maintaining it ([#99](https://github.com/StevenBuglione/wordperch/issues/99)). It has two parts:

- **Each reader's own rows,** from their library and reading history.
- **The household edition's themed rows,** from the calendar, the owner's dates and the library's own genres and tags.

The server builds the rows as data. Clients draw them with the design system's existing rows, so the rules never design a screen.

| Part | Code |
| --- | --- |
| A reader's rows, and how an edition's rows narrow to them | [`wordperch_library::home::shelves`](../../../crates/library/src/home/shelves.rs) |
| Holidays, seasons and theme words | [`wordperch_library::home::calendar`](../../../crates/library/src/home/calendar.rs) |
| Editions, rotation and special days | [`wordperch_library::home::editions`](../../../crates/library/src/home/editions.rs) |
| The owner's controls | [`crates/http/src/api/home`](../../../crates/http/src/api/home) |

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

US holidays ramp up. Each shows from the start of its window, leads the themed rows from its peak, and is gone the day after. Holiday reads and A fresh start stay on after their day, and their line then says "It's still the holidays" and "It's a new year" instead of naming the date.

| Theme | Window | Leads from |
| --- | --- | --- |
| For October nights | October | October 24 |
| Cozy reads for Thanksgiving | November 1 to Thanksgiving | 6 days before |
| Holiday reads | The day after Thanksgiving to December 26 | December 15 |
| A fresh start | December 27 to January 10 | December 31 |
| Love stories | February 1 to 14 | February 8 |
| Back to school | August 15 to September 15 | Never |
| Winter, spring, summer and autumn reads | Each meteorological season | Never |

The admin can add [special days](#special-days), such as a birthday or a book club meeting. Such a date leads for its whole window.

A theme matches a book when one of its words appears as a whole word or phrase in the book's library genres or tags. So "Winter" and "Snow Stories" match winter, while "Fallout" doesn't match autumn. The catalog keeps each book's Kavita tags beside its genres (catalog format 6). The library protocol's `BookListing.tags` carries them, and the field is optional for other libraries. A row also needs at least 3 matching books.

### Rotation

Books featured in an edition sort last for the next 14 days, so a long season keeps changing. The rest are ordered from the date.

### No AI

Home never asks an AI. An earlier server could let a local model write row titles and tag books, off unless the owner turned it on. The Rust server never took that over: it refuses the setting, sends nothing, and no page has a switch for it. `ai` and `aiAvailable` stay in the API, always false, for older apps. Tags an earlier server saved still help a theme find its books.

The server prepares today's and tomorrow's editions every hour, starting soon after it starts.

### Special days

**Your server → Special days** has the server's own dates and one switch, **Show holidays**.

- **A date** has a name and a day, and can come back every year. A day of February 29 is February 28 in other years. A date saved before, or through the API, can last up to two months. It keeps its length when it's moved.
- **Its books** match the words saved with it. The page doesn't ask for words, so a new date uses its name: "Mystery club" shows mysteries. When fewer than three books fit, it shows any of the server's books, in the usual rotation.
- **Show holidays** covers Halloween, Thanksgiving, the winter holidays, New Year and Valentine's Day. Back to school and the seasons aren't holidays, so they stay.

A change shows on Home at once.

Freezing Home, pinning a row, turning off a single theme and tomorrow's preview left the app on purpose, with the simpler settings. `/api/v2/admin/home` still has them. On a server with a saved value, **Advanced** shows **Go back to the usual Home**, which clears it.

## Clients

Each curated row is a Home row like the others. Settings > Reading > Home turns it on or off and sets its order on that device. All themed rows share **Seasonal and themed**. A themed row that leads today comes right after Continue reading, which is Catch up and Also reading. A row the server didn't send today stays out of the way.

Phones, tablets and the web show horizontal shelves, and a TV shows focusable rails. Under each title is the "Why this row" line, after a dot in the theme's accent. The accents are design tokens (`color.accent.*`: ember, amber, pine, frost, rose, bloom, tide and ink), with values for each colour mode.

## Verification

- The unit tests in `wordperch_library::home` cover holiday windows and peaks, seasons across the year and whole-word matching.
- The conformance suite (`crates/conformance/src/suite/home.rs`) covers Home for a reader and their TV, the owner's controls (a theme turned off, one pinned, the layout frozen) and the owner's dates.
- `crates/library/tests/home_rows/editions.rs` covers dates saved before yearly dates, yearly dates, dates with only a name and holidays turned off. `apps/flutter/test/special_days_page_test.dart` covers the page, and a saved date on Home on a phone, an iPad, a wide window and a TV.
- `apps/flutter/test/reader_shelves_test.dart` covers the device's row settings and their order.

The Playground's sample server sends three curated rows, the holiday one leading.
