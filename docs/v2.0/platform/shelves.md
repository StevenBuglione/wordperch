# Collections and smart shelves

[#135](https://github.com/StevenBuglione/wordperch/issues/135). Readers organize their library in two ways: collections they fill by hand, and smart shelves that fill themselves from saved rules.

## What a reader can do

| | Collection | Smart shelf |
| --- | --- | --- |
| Holds | Books the reader chose, in the reader's own order | Every book that matches all of its rules, read again each time it's opened |
| Made and changed | Library → Shelves on a phone, tablet or the web. Books are added from a book's menu (Details → ⋯ → **Add to collection**), and taken out or put in order under **Arrange** | Library → Shelves → **New smart shelf**. While the reader edits the rules, the editor shows how many books match |
| Shared | Optionally with the household, read-only | Never: its rules follow the reader's own reading and ratings |
| Home | Optionally, as a row after Up next | The same |
| TV | Browsed with the remote, never changed | The same |

Library lists the reader's own shelves in their order (**Arrange shelves**), then the collections other readers share. Home shows the ones the reader put on Home in the same order: after Up next, before Recently added when Up next is hidden, else last.

## Rules

Within a rule, any of its values matches. A shelf holds the books that match every rule it has.

| Rule | Values | Read from |
| --- | --- | --- |
| Author, series | Writer and series IDs from the catalog, picked by name | `catalog_writer`, the book's series |
| Genre | Names, without regard to case or a leading `#` | The genres Kavita read from the book |
| Format | EPUB, PDF, comics | `catalog_book.format` (V74), set from the book's files at sync |
| Read state | Not started, reading, finished | The reader's own reading, Kavita's reader and their finished marks |
| Rating | Loved it, liked it, not for me, not rated | `reader_book_rating` for that reader |
| Added | Within the last week, month, 3 months, year | The book's added date |
| Length | At least and at most, in hours | Word count at the device's reading speed (`wpm`, 250 by default). A book whose length isn't known matches no length rule |
| Library | Any of the reader's libraries | The book's library |

[`Catalog.ruleCondition`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/library/Catalog.kt) turns the rules into one SQL condition that the catalog's own query adds. Read state becomes the same included and excluded book sets the Reading and Finished filters use. A shelf is therefore paged, sorted and checked by the same query as the rest of the Library. It sees only the reader's libraries, within their age limit.

## API

Every route names the reader, so another reader, the owner and other apps can't list or change their shelves.

| Route | What it does |
| --- | --- |
| `GET /api/v2/me/shelves[?book=]`, `GET /api/v2/display/me/shelves` | The reader's shelves, the household's shared collections and the reader's libraries. With `book`, each collection says whether it holds that book |
| `GET …/me/shelves/{id}` | One shelf the reader may open |
| `POST /api/v2/me/shelves`, `PUT …/{id}`, `DELETE …/{id}` | Make, change or delete one of the reader's own. A shelf's kind never changes |
| `PUT /api/v2/me/shelves/order` | Puts every one of the reader's shelves in order |
| `POST /api/v2/me/shelves/{id}/books`, `PUT …/{id}/books/order` | Adds books to the end of a collection or takes them out, and orders all of them |
| `POST /api/v2/me/shelves/preview?wpm=` | How many books rules would hold now |
| `GET /api/v2/books?shelf=&wpm=`, `GET /api/v2/display/books?shelf=` | A shelf's books, paged like the rest of the catalog. `sort=shelf`, the default with a shelf, is the shelf's own order |

A reader may keep 200 shelves, and a collection may hold 5,000 books. Opening a shelf the reader may not see answers `shelf_not_found` (404), exactly like a shelf that doesn't exist.

## Storage, privacy and the reader's data

- `reader_shelf` and `reader_shelf_book` (V74) belong to one reader each. A shared collection is read by other active readers of the same library connection, and each of them sees only the books they may open themselves.
- Shelves go out in `wordperch.json` exports, collections with their books by ID, and come back on import. A shelf the reader already has, by kind and name, is left as it is.
- Deleting the profile removes them with the reader's other records. The upgrade walk ([`UpgradeContinuityTest`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/test/kotlin/wordperch/server/UpgradeContinuityTest.kt)) keeps them across migrations.
- V74 also raises the catalog's read format, so the next sync reads each series again once to fill in each book's format.

## Large libraries

Shelves add no search or paging of their own. They're a condition and an order on the catalog query that [#77](https://github.com/StevenBuglione/wordperch/issues/77) is moving to keyset cursors and full-text search. When that lands, its query builder takes `BookQuery.rules` as one more condition, and the "shelf" order as one more order. A collection's order key is `reader_shelf_book.position`, then the book ID.

## Checks

- Server: [`ShelvesTest`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/test/kotlin/wordperch/server/ShelvesTest.kt) covers:
  - each rule;
  - collection order and paging;
  - sharing with a second reader who sees a different library;
  - read-only access for that reader;
  - export and import;
  - profile deletion.

  The upgrade walk, the OpenAPI contract and the failure-status map cover the rest.
- UI: [`ShelvesTextTest`](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/screens/src/commonTest/kotlin/wordperch/ui/screens/ShelvesTextTest.kt) covers the editor's values, its problems, the rule summaries and where shelf rows go on Home.
- Renders: `shelves`, `shelves-arrange`, `shelf-collection`, `shelf-shared`, `shelf-smart`, `shelf-smart-edit`, `shelf-new-collection`, `shelf-arrange`, `home-shelves` and `book-menu-collections`, at phone, phone landscape, tablet, TV and web. A TV has no editing scenes.
- All test data is synthetic.
