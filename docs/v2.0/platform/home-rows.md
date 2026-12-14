# Home's curated rows

Home curates its rows from each reader's own library and reading history. Plain rules choose them, with no AI and no maintenance. This is phase 1 of [#99](https://github.com/StevenBuglione/wordperch/issues/99). The household-wide edition, AI-written titles and admin previews are later phases.

The rules live in [`HomeShelves`](../../../services/server/src/main/kotlin/wordperch/server/library/HomeShelves.kt). `GET /api/v2/home` and `/api/v2/display/home` return the rows as `shelves`.

## Rows

| Row | What it holds |
| --- | --- |
| Next in your series | For each series where the reader finished a book, the next book they haven't started. A started book stays in Continue reading. |
| Unread from authors you finish | Unread books by writers the reader finished at least one book from. From a series, only its first book, and only when the reader hasn't begun that series. |
| Short reads for tonight | Unread books that take under 2 hours at the reader's Reading speed. The app sends the speed as `wpm`. Out-of-range values use 250. |
| Back on your shelf | Books the reader started and hasn't touched for 6 months or more, most recently read first. When this row shows, they leave Continue reading. |
| Seasonal | Unread books whose library genres match the season. Only shown when at least three match. |

The seasons are US ones:

- October: spooky, horror and ghost stories.
- 20 November to 31 December: holiday reads.
- December to February: winter reads.
- June to August: summer reads.

In December, a holiday row comes before a winter one.

## Rules

- Each row needs at least 3 books, or it's left out, and holds at most 12. A book appears in only one curated row.
- There are at most five curated rows. Catch up, Also reading, Up next and Recently added are unchanged.
- The order and the books chosen come from the reader, the date and each book's ID, so Home is the same all day. It doesn't reshuffle on every open, and it may change the next day.
- Rows draw only on books the reader may open: their libraries and age limit, through the catalog. Finished books, hidden books and the reader's Up next queue are left out.
- Rows are built only once the catalog has synced, and never for a search.

## Clients

Each row is a Home row like the others. Settings > Reading > Home turns it on or off and sets the order on that device. A row the server didn't send today stays out of the way. Phones, tablets and the web show horizontal shelves. A TV shows focusable rails.

The render scenes `home-curated`, `home-curated-off` and `home-curated-settings` cover every size. The Playground's sample server sends three curated rows.
