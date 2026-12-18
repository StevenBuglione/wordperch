# Owned, read and missing volumes

[#136](https://github.com/StevenBuglione/wordperch/issues/136). A series page shows every volume of the series in order, and marks which the reader has read, is reading, hasn't started, or doesn't have.

## What a reader sees

| Place | What it shows |
| --- | --- |
| Series page | Volumes in series order by their numbers: 1, 2, 2.5, 4, with unnumbered books last. Each owned book is **Read**, **Reading · 34%** or **Unread**. A volume the reader's libraries lack is a dimmed placeholder with its number, marked **Missing**. The header counts them all: "4 of 7 owned · 1 read", or "4 books · 1 read" when nothing is missing. The progress line counts by the book's own number: "Book 2 of 7". |
| Placeholders | Placeholders never open a reader, fetch a cover, or make a request. A TV remote's focus moves across them as it does across covers, and Select does nothing. Screen readers hear "Book 3, not in your library". |
| Home | Next in your series goes to the next book the reader owns. When it passes over volumes the reader lacks, the card says so: "Book 3 isn't in your library". |
| End of a comic | Read next issue goes to the next issue in the library and says which it passes over: "Issues 2 and 3 aren't in your library". The TV says the same. |
| Settings | Library and server → Series → **Hide missing volumes**. This per-reader setting (`library.missingVolumes`, `show` or `hide`) is kept on the server, so it applies on every device. Hidden, the placeholders, the "of 7" and the notes about skipped volumes all disappear. |

## Where missing volumes come from

[`SeriesVolumes`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/shared/core/src/commonMain/kotlin/wordperch/reader/SeriesVolumes.kt) in `shared/core` decides, so the server and every client agree. It reads only what the library already has:

1. **The series' own numbering.** Every whole number from 1 up to the highest volume owned that no owned book carries. A fractional volume (2.5) counts as owned but never implies another fraction is missing. Volume 0, a prologue, is never asked for.
2. **The series' expected count.** Library providers may now report `SeriesMetadata.totalCount`. Kavita fills it from ComicInfo's `Count` ([library contract](../../../contracts/library/v1.openapi.json)). Volumes after the last one owned, up to that count, are missing too. The server reads it when a reader opens the series, with the reader's own key, and waits at most 2.5 seconds. It keeps the count on `catalog_series` (V76) and reads it again once the series changes or a week has passed. A slow or failed read keeps the last count known, and the page still opens. Only this server's own library is asked, so a series from another connected library uses its numbering alone.

Nothing is looked up on the web. Outside metadata sources ([`MetadataSource`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/api/src/main/kotlin/wordperch/plugin/api/Extensions.kt)) only suggest per-book metadata for the owner to review, so they don't supply series counts yet. A granted source could later add one, through the same `SeriesMetadata.totalCount`.

Numbering that can't be a run of volumes adds no placeholders. That covers numbers above 1,000, such as years or catalog codes, and more than 100 gaps.

Missing is counted against the reader's own libraries and age limit. A volume another reader can open, but this one can't, shows as missing to this reader, and the server says nothing about why.

## API

| Field | Where |
| --- | --- |
| `SeriesDetail.missing` | `GET /api/v2/series/{id}` and `/display/series/{id}`: the whole volume numbers missing, or empty when the reader hides them. Books are listed by number. |
| `NextIssue.skipped` | `GET /api/v2/books/{id}/next-issue`: the issues between this one and the next that the library lacks |
| `HomeBook.note` | `GET /api/v2/home`: the line under a book in Next in your series |
| `library.missingVolumes` | `GET/PUT /api/v2/me/preferences` |

## Checks

- Server tests:
  - [`SeriesVolumesTest`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/test/kotlin/wordperch/server/SeriesVolumesTest.kt) covers numbering out of order, gaps, the expected count and its caching, a failed count, a second reader without the library, next-issue skips and the setting.
  - `HomeShelvesTest` covers Next in your series' note.
- Core: `SeriesVolumesTest` covers the rules and their wording.
- UI: `SeriesVolumesTextTest` covers the volume order and status words.
- Renders:
  - `series-gaps`, `series-tab`, `series-gaps-hidden`, `home-curated-series-gap` and `reader-comic-end-gap`, at phone, phone landscape, tablet, TV and web.
  - On a TV, `series-gaps` checks that focus lands on a placeholder and that Select opens nothing.
- All series are synthetic.
