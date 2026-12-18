# Reading statistics, goals and history

[#140](https://github.com/StevenBuglione/wordperch/issues/140). Settings → **Your reading** shows readers how much they read, when, and what they finished. It sits under the reader's name: on the phone as its own row beneath the profile card, and at the top of the sidebar on a tablet, the web and the TV.

## What is counted

Statistics come only from what a reader's devices already send while they read, so nothing new is tracked behind their back.

| Figure | Source |
| --- | --- |
| Time and words | Each confirmed-reading batch the server accepts adds the time since the previous batch and the words it covered to `reader_reading_time`. Batches come from the reader's own device ([`EvidenceWriter.acknowledge`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/reading/ReadingEvidence.kt)) or from a paired TV's shared reading ([`SharedReading`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/reading/SharedReading.kt)). Rows are kept per reader, book and hour. A batch counts at most 3 minutes, and never slower than 50 words a minute, so a page left open isn't counted as reading. |
| Chapters | Completed chapters ([#181](https://github.com/StevenBuglione/wordperch/issues/181)) count as reading on their day. Rows backfilled from coverage when chapters were introduced have no real date, so they're left out. |
| Finishes | `reader_finish_event`, kept since V43 for every finish, rereads included. |
| Ratings | The reader's own ratings. |

Reading before V69 isn't invented. The screen says when counting began.

Days follow the reader's time zone, which each device sends as an IANA name (`?zone=`). Hours are stored in UTC, so a zone with a half-hour offset can put the edge of an hour on the neighbouring day. Pages are words ÷ 300. Speed is words ÷ minutes over the last 30 days, shown once there are at least 10 minutes, next to the pace the reader set on that device.

A streak counts days with reading and forgives one missed day at a time: two missed days in a row end it. Today isn't missed until it's over.

## Goals and history

The goals are an optional number of books a year and minutes a day (`PUT /api/v2/me/stats/goals`, guarded by a revision). Progress shows as a quiet ring. WordPerch never sends a reminder or notification about them.

Each book's page lists its finishes. The reader can move one, remove one, or add one, such as a reread or a book read before WordPerch (`POST /api/v2/me/stats/finishes`). A date the reader types is stored as noon UTC that day, which is the same date in every zone from UTC−12 to UTC+11. Correcting history leaves the book's Finished mark alone, so Home and the library don't change. Short reviews and a private journal per book are a follow-up.

## Privacy and portability

- **Who sees them:** statistics are each reader's own. `GET /api/v2/me/stats` answers only for the signed-in reader. A paired TV reads its reader's statistics at `/api/v2/display/me/stats` and can't change them. No owner or admin route shows them.
- **Export and import:** `wordperch.json` carries `readingTime`, `finishes` and `goals`, and import puts back what isn't already there. A one-book export has that book's time and finishes, without goals.
- **Removal:** forgetting a book removes its time and finishes. Deleting the profile removes everything.
- **Backups:** `backup export-since` carries reading time, goals and finish changes through a rollback.

## Verification

- `ReadingStatsTest` (server) covers:
  - time from accepted batches only, with pauses capped;
  - days, periods, streak and speed in UTC and Paris;
  - goal revisions and finish edits;
  - export, import, forgetting and deletion;
  - the routes: the reader, their read-only TV, another reader and a cross-site request.
- `ReadingStatsTest` (core) checks the streak and calendar arithmetic.
- `ReadingStatsTextTest` (screens) checks the words the screen shows.
- `UpgradeContinuityTest` seeds and reads back both new tables at V69.
- The Playground renders `reading-stats`, `reading-stats-year` and `reading-stats-book` on phone, tablet and web, and the first two on TV.
