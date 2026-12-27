# Several libraries: work, edition and copy

[Provider contract](library-provider.md) · [Core boundary](core-boundary.md) · [Server map](../../contributing/rust.md#server-map)

**Decision record · December 14, 2026 · [#90](https://github.com/StevenBuglione/wordperch/issues/90), building on [#89](https://github.com/StevenBuglione/wordperch/issues/89) and [#173](https://github.com/StevenBuglione/wordperch/issues/173).** This record covers how WordPerch tells books apart when several libraries are connected and the same book turns up in more than one. It sets the identity model, the matching rules, how notes and reading carry between editions, the database migration, and how the catalog shows duplicates. [#133](https://github.com/StevenBuglione/wordperch/issues/133) (folders without Kavita), [#91](https://github.com/StevenBuglione/wordperch/issues/91) (account links) and [#92](https://github.com/StevenBuglione/wordperch/issues/92) (sync) build on it. The owner delegated the decision to the planning session, which approved this record.

## Running the combined catalog

[Issue #303](https://github.com/StevenBuglione/wordperch/issues/303) brings together the existing active connection, [local folders](folder-library.md) and any enabled connections linked to the signed-in WordPerch reader. The sections visible to the reader are the intersection of upstream access and the owner's grants. The server checks those grants before opening an edition. It keeps offline permissions separate from durable notes and checkpoints. An unavailable source can disappear from a combined catalog without changing the account or another library.

- An existing installation keeps its IDs. Additional remote IDs use `@<connection key>/<external ID>`. Local series and writers use `@_/<ID>`. A legacy ID beginning with `@` escapes as `@/<ID>`. Local section IDs identify the registered folder. Use IDs as returned by the server and URL-encode them when passing them as path segments.
- The catalog selects one authorized copy per work. A saved checkpoint can prefer a previously read edition at open time. Each prepared copy has a recorded edition binding. Reuse checks the copy as well as the revision. A different file may only carry a position when its anchor can be verified.
- An explicit grouping keeps original work IDs and reader rows. The owner can reverse the decision. A folder item also keeps its identity across renames and series corrections.
- Verify with `tests/integration/unified_library.py` after building the Rust server, content helper and Flutter web reader. The script creates two loopback catalogs with the same external identifiers, a fresh account installation and disposable folders. It uses synthetic text, local study and no personal inference.

The sections below retain the design history. The deployed schema and the current behavior above take precedence over earlier rollout notes.

## Decision

1. **Three levels.**
   - A **work** is the book as a title. Its ID is the WordPerch book ID that clients, notes, marks, ratings, study, Intelligence policy and the inbox already use.
   - An **edition** is one exact text of a work: the work, the SHA-256 of its file, and the text version of core's parser.
   - A **copy** is one file in one library: a connection plus the provider's series and book IDs.
2. **Today's book ID becomes the work ID.** Every table keyed by `book_id` keeps its rows and meaning. The migration only adds copies; nothing is re-keyed.
3. **Same file, same edition.** Two copies of one work with the same hash share an edition, and so share notes, position and confirmed reading, because all three are already keyed by edition or work.
4. **Different editions meet through text anchors.** Notes and position move to another edition only when their passage is found word for word, as core already does when Kavita replaces a file (`NoteCarryOver`). Nothing moves on a guess.
5. **A match core can't prove is a suggestion.** Matching identifiers link a copy to a work automatically, and any reader can split it. Matching title and author is only ever offered. Matching hashes link automatically while the work has no reading state yet.
6. **Removing a library never removes a reader's books.** Its copies are marked missing. A work with no available copy shows as unavailable and keeps its notes and history.
7. **Provider IDs are text.** Core's mirror stores provider identifiers as text, as the contract has always described them. Upgrading changes nothing for Kavita's integer IDs.

## The model

| Level | Table | Key | What hangs off it |
| --- | --- | --- | --- |
| Work | `library_series` (name kept from history) | `id`, the book ID | Notes (`reader_note.book_id`), marks, ratings, finishes, the inbox, study, Intelligence policy, feedback, Ask history |
| Edition | `reading_edition` | `(series_id, source_sha256, text_version)` | Checkpoints, confirmed reading, blocks, resources, bookmarks, metadata, saved study |
| Copy | `library_copy` (new) | `(connection_id, upstream_series, upstream_chapter)` | The catalog row (`catalog_book.copy_id`), the provider's progress, preparing and downloading the file |

- A work has one or more copies. A copy belongs to exactly one work. A copy's link records why it belongs there: `origin`, `identifier`, `hash` or `confirmed`.
- Opening a book prepares the file of one copy, hashes it, and finds or creates the edition `(work, hash, text version)`. Two libraries that hold the same file therefore lead to the same edition.
- The catalog lists copies, which carry each library's metadata. The work card shows one entry per work (see [Duplicates in the catalog](#duplicates-in-the-catalog)).

### Alternatives considered

| Option | Verdict |
| --- | --- |
| **Book ID is the work; add copies** | **Chosen.** About 30 tables already key reader data by book or edition. None of them changes, and every existing ID stays valid, so clients and household data upgrade without a rewrite. |
| Book ID is the copy; add works and re-key reader tables to `work_id` | Rewrites every reader table in one migration, invalidates the IDs clients cache, and still needs a work level for notes. Rejected. |
| Book ID is the edition | Notes and marks belong to the book, not one file. A replaced file would orphan them, and that is the problem `NoteCarryOver` already solves at the work level. Rejected. |
| One household-wide edition per hash, with no work level | Two copies of the same file in unrelated works would merge silently, and different editions of one book would have nothing to join on. Rejected. |

## Matching the same book across libraries

When a catalog sync finds a copy the mirror has not seen, core asks whether it is a copy of a work it already knows. It checks the signals in this order and stops at the first that decides:

| Order | Signal | When it is available | Effect |
| --- | --- | --- | --- |
| 1 | **Identifier**: ISBN-13 (ISBN-10 converted, hyphens and spaces removed, check digit valid), or another identifier the provider reports with a scheme (for example `urn:uuid` from the package) | At catalog time, from the provider's metadata | Links the copy to the work with the same identifier, automatically, as `identifier`. An identifier shared by two or more existing works decides nothing and falls through to the next signal. |
| 2 | **Normalized title and author**: Unicode NFKC, case-folded, leading articles and punctuation removed, series number kept; author family names compared as a set | At catalog time | Never links on its own. It creates a **suggestion** between the new copy's own work and the candidate. |
| 3 | **File hash**: SHA-256 of the file core downloaded | When a copy is first prepared | If an edition with the same hash and text version exists under another work, and the new copy's work has no reading state yet (no checkpoint, note, mark, rating, study or confirmed reading), the copy moves to that work as `hash`. Otherwise it creates a suggestion. |

- **Only the owner decides.** Readers never see a suggestion or answer one; works are shared by the household, so the owner settles them in Admin (decided for #137, which replaces the reader-facing **Same book** and **Different books** first planned here).
  - `GET /api/v2/admin/works/matches` lists the automatic `identifier` and `hash` links, the likely pairs strongest first (the same file, then ISBN, then title and author, then title alone), and every decision. A pair of works that one library lists apart is marked `sameLibrary`: it is only ever a suggestion.
  - `POST /api/v2/admin/works/{work}/copies/{copy}/split` moves a copy that joined by itself to a new work of its own, and records the two as `different`.
  - `POST /api/v2/admin/works/decisions` records two works as `different`, so they are never suggested or matched again. `DELETE /api/v2/admin/works/decisions/{a}/{b}` takes a decision back; copies stay where they are.
  - Merging two works the owner says are the same is #137's, as described under [Merging two works](#merging-two-works).
- **Splitting** moves a copy to a new work of its own. A reader's notes and reading stay with the work they were made on.
- **Within one library** nothing changes: Kavita's series and chapters still decide books, and an identifier links a copy only to a work that has no copy in the same library.
- **What is built (#187, first part).** Catalog sync stores each entry's checked ISBN-13 (`catalog_book.isbn13`, filled once for entries stored before it), and links a new copy as `identifier` when exactly one work has that ISBN-13. Lists, Search and Home show one entry per work, from the first library in the owner's order that the reader sees, and opening a book tries its copies in that order. A series listed live before the catalog read it already has a work of its own; the first time the catalog lists that copy, it joins the identified work too, provided no row anywhere refers to its own work yet.
- **File matching in V88.** During preparation, one exact digest match in another connection can attach a new, unclaimed copy to the existing work. Multiple possible works, a separate reader history or a prior decision prevent automatic matching. Keep the original ID as an alias so old URLs work after the move. A different file still needs its own verified preparation.

### Merging two works

> The owner's merge is built in #137 as a grouping: the two works answer as one and no rows move, so the merge can be undone. The plan below, which moves rows, is kept for its history.

Confirming that two works are the same book keeps the older work's ID. The newer work's copies, editions and rows move to it in one transaction:

- Editions with different hashes all stay: a work can have several.
- When both works hold an edition with the same hash, the newer edition's checkpoint, notes and confirmed reading move onto the older edition. The later checkpoint wins, and confirmed ranges are joined.
- Marks, ratings and finishes keep the newer of the two for each reader, and the inbox keeps both items.
- The newer work's ID is kept as an alias, so links, offline queues and client caches that hold it still resolve.

## Carrying notes and position between editions

The first time a reader opens an edition that they have no checkpoint on, while they do have one on another edition of the same work (including editions of a book the owner grouped into it):

- **Position.** Core takes the passage at their latest checkpoint (up to 160 characters from the checkpoint's offset) and finds it word for word in the new edition, as the edition map's `locate` does: the same section first, then a single occurrence elsewhere. If it is found, the reader opens there. If it is not, they open at the start of the section whose title matches, else at the start, and are told "Your place was in another edition".
- **Confirmed reading** is the spoiler fence for Ask, X-Ray and study. A confirmed range carries over only when both its ends are found word for word. Anything else stays on its own edition and doesn't widen what the fence lets through in the new one. Core never treats unmapped text as read.
- **Notes** are always kept.
  - A note whose passage is found word for word is shown on the new edition at that place.
  - A note whose passage isn't found keeps its own edition and place and gets the state **anchored to another edition**. Notes lists it with that label, the new edition highlights nothing for it, and the reader can place it on the **Review passages** page or leave it unplaced.
  - Opening the original edition again shows the note in place as before.
- Positions and anchors are computed by core from its own parsed text (`wordperch-content`), never by a provider. Each mapping rule gets an entry in `tests/fixtures/reading.json`, checked by `./tools/verify fixture-parity`, so every client agrees on it.
- **What is built (#188).**
  - The rules live in `wordperch_core::reading::edition_map`: `locate` for a passage, `place` and `place_before` for a point, `range` for a confirmed range, and `section` for a section with the same title (its first line). The `editions` block of `reading.json` has a case for each, including the ones that find nothing.
  - A point at the end of a section, or with fewer than 16 characters after it, is found by the words before it. A file with the same name in another edition can hold another chapter, so its end is never taken for the reader's place.
  - The server applies the rules each time a reader prepares an edition (`wordperch_reading::prepared::carry_over` for notes, `carry_places` for bookmarks, confirmed reading and the checkpoint). Editions are gathered through `work_alias`, so books the owner grouped share them, and **Start over** clears the place in all of them.
  - Confirmed reading is carried each time, not only the first, so reading done in one library's edition also counts in the other. Repeating it adds nothing twice, because ranges merge.
  - The reading copy carries `placeNotice: "another_edition"` until the reader's next saved place, not only on the first open. `reading_checkpoint.section_only` marks a place that is only the matched section. An edition opened at the start has no checkpoint, so the server works it out again each time. A book saved for offline reading keeps the notice in the saved copy until its place changes.
  - With the library down, the copy the server kept (`offline_copy`) follows the same rules and carries the same notice. The app stores the notice with a downloaded book and with the chapters it keeps while reading, so the message also shows with no connection. Saving a place clears it. A copy stored before the notice existed opens without it.
  - The phone reader shows "Your place was in another edition." over Page, Focus and Listen. When the chapter was matched, one tap goes to the beginning and back to the chapter. When it wasn't, one tap opens Contents. The message leaves when it is closed or the reader moves on. Tablets and the desktop web reader show the sentence as a brief notice. The TV's open route doesn't carry the notice yet.
  - **Changing copies (#189).** The newest place always wins, also when the reader goes back to a copy where they have an older place of their own: its passage is looked up in that copy and the place moves there. If it can't be found, nothing moves. The reading copy then carries `placeElsewhere`, and the app asks which of the two places to keep ("Two places in this book"), on the TV too. The question comes back until it is answered or the reader reads on. `placeElsewhere` is the start of the section with the same title. When the older place is in that very section, it is the point as far into the section as the newer place was, and the app says that it is only approximate. Two places within about a page of each other (1,800 characters) aren't worth a question: the older one opens with the notice, as it does when no section matches.
  - `reader_note_place` remembers where a note was in every edition it has been shown in, so opening the original edition again puts it back exactly, even after the reader placed it on a different passage in the new one. A note left unplaced is remembered for that edition only. Changing a note's passage clears what was remembered.
  - Notes labels a note without a place "Anchored to another edition", with **Place it** in place of **Read passage**. The reader highlights only notes placed in the open edition.
  - **Review passages** shows each waiting note with the closest passage, if there is one, and lets the reader use it, choose another paragraph from the book, or leave the note unplaced.
  - `reader_open_edition` records the edition a reader opened last. New notes, Ask and Review passages use it, rather than the newest edition prepared by anyone.

## The migration

`V55__work_copy_identity.sql`, the next unused version. Every applied migration stays as it is.

1. Create `library_copy(id, work_id → library_series(id), connection_id → library_connection(id), upstream_series TEXT, upstream_chapter TEXT, link, linked_at, missing_since)`. It is unique on `(connection_id, upstream_series, upstream_chapter)`.
2. Copy every `library_series` row into it with **the same ID** for the copy and the work, link `origin`. A single-library household then has one copy per book under unchanged IDs.
3. Rebuild `library_series` as the work table: `id` only, with the upstream columns moved to `library_copy`. Rows referencing it (`catalog_book.book_id`, `reading_edition.series_id`) keep their values.
4. Rebuild the mirror tables with provider IDs as `TEXT`: `catalog_series` (`upstream_id`, `library_id`), `catalog_book` (`upstream_series`, `upstream_chapter`, plus a new `copy_id` → `library_copy(id)`), `catalog_writer` (`person_id`), `catalog_progress` and `library_reader.upstream_id`. Integers become their decimal text, so Kavita's IDs read back the same. `catalog_book.book_id` stays the work and is no longer unique.
5. Add `work_link_decision(work_a, work_b, decision, decided_by, decided_at)` for suggestions and splits, and `work_alias(alias, work_id)` for merged IDs.
6. Run the same savepoint and `pragma_foreign_key_check` guard as V8 and V33, so a household database that would break doesn't upgrade halfway.

Code moves from `library_series`'s upstream columns to `library_copy` in the same change. A household that upgrades sees the same books, IDs, notes and places.

## Duplicates in the catalog

- **One card per work.** Library, Search, Series, Authors and Home list works. When copies disagree on metadata, the card uses the copy from the first library in the owner's library order.
- **The book page lists copies** (#189) under **Read from** when the reader can choose between at least two: library name, format, and the file's size once the server has fetched it. **Read** opens the copy the reader last opened or read, else the first one in library order. A tap on another opens that one (`copy` on `prepareBook`), and Read stays on it. A recording isn't a copy to read. The TV has no such list: it opens the copy last read, and another is chosen on the phone or the web.
- **A copy whose library is gone** isn't listed, because nobody can do anything with it. Read opens another copy, and the notes stay on the book.
- **A library that isn't answering** is not gone. For a reader who has read its copy, that copy stays in the list. A reader who last read that copy keeps the file the server has of it, or is told that the library can't be reached. The server never opens another library's copy in its place; the reader can choose one. A reader who hasn't read the book yet gets the first copy that answers.
- **Suggestions** are the owner's alone, in **Tidy up** on the server's Libraries page. The copies WordPerch joined by itself are listed there too, each with **Separate**.
- **A book no library has any more** stays in Notes, in the reader's history on Activity and in Search for whoever read it or wrote a note in it. In place of Read, its page says that no library has it now, and offers **Your Notes** if there are any. The bar at the bottom of the app moves on to the last book that can be opened, or leaves. It appears in no other list. Its title and author come from the library's last listing. When an added book was removed, only its title is left.
- **Who isn't told:** a reader with an age limit, with a restricted list of libraries or on a key limited to some libraries, because nobody can check any more whether they may know of the book. Nor is somebody who only borrowed it, or anyone else once a book was made private.
- A reader sees a copy only if their account on that library can see it, and the owner's per-reader permissions also allow it. A work that is visible through any one of its copies is visible.

## Age limits

A reader with an age limit never sees more in WordPerch than their library service shows them. Two rules apply, and a book must pass both:

- **The library's rule.** Kavita judges a whole series: it hides a series whose rating is above the limit and, when unknown ratings aren't allowed, one without a rating. WordPerch doesn't copy that rule. Each reader's sync lists the series as that reader, and a limited reader sees only books whose series was in their own last listing. The listing keeps the limit it was made under (`catalog_sync.age_rating` and `include_unrated`, V116). When the limit changes, the listing no longer counts: the library is asked directly until the next one is in, and that sync starts at once.
- **The book's own rating.** A book rated above the limit stays hidden in a series the library does show. So does an unrated book when unknown ratings aren't allowed. WordPerch is stricter than Kavita here.

Both rules are applied in one place, `crates/library/src/catalog/query/visible.rs`. The shelf, series, authors, search, Home, Up next, shelves, the inbox, automations, reading apps and AI tools all read through it. Opening a book, its cover, its text, reading aloud and AI answers also ask Kavita about its series each time. A reader without a limit pays nothing for this.

- **Books from folders** have no library account, so only their own rating counts.
- **Loans.** A loan never goes past the borrower's own limit, whatever the lender says yes to. Every copy of the book the lender could open is judged, in whichever library it is, and one copy past the limit is enough to refuse the loan or close it. A copy somebody else added for themselves only doesn't count. The borrower usually has no access to the lender's library, so their own listing can't answer. The highest rating among the series' books stands in for the series' rating, as Kavita works it out. If the borrower can see that library and Kavita left the series out, the book can't be lent to them. The message that a book was lent stays in the borrower's inbox, without a link, if their limit later rules the book out. A rating an owner set by hand on a series, above all its books, isn't known to WordPerch for a library the borrower has no access to.
- **A rating raised in Kavita** reaches titles and covers with the reader's next refresh, at most 15 minutes of use later. Opening the book is refused at once.
- **In the middle of a book.** The words already on screen stay until the app asks for more. The next passage, saved place or answer is refused as `book_not_found`, and the copy kept for when Kavita is away is given up. The book leaves Home with the next refresh, or at once when the reader's own limit changed. Their place, notes and highlights are kept, and the book returns with them if the limit allows it again.
- **Kavita out of reach.** A reader keeps the books they opened in the last 30 days, and a limit changed meanwhile isn't known until Kavita answers.

## What depends on #91

[Independent accounts](independent-accounts.md) keep the existing reader ID stable. A reader can now have no upstream connection. A connected reader may have one primary Kavita link and additional member accounts. Source credentials grant library access separately from personal sign-in. The following first-library design describes the compatibility path for existing installations.

## Deliverables

1. **Schema and migration** (this change's first slice). V55 and the code moved to `library_copy`, with an upgrade test on a synthetic V54 database.
2. **Text identifiers end to end.** Core's types carry provider IDs as strings, and `upstreamId` no longer refuses non-numeric IDs. The library provider checks run with string IDs.
   - On the wire, series, writer, reading-list and section IDs are provider IDs. A server sends an ID that is a plain number as a JSON number and any other ID as a string, and reads either. Apps installed before this change read these IDs as integers, so they keep working with Kavita and need updating only before a library whose IDs aren't numbers is connected.
   - Clients put IDs in paths percent-encoded. Visibility filters quote library IDs as SQL text literals.
3. **Several active connections** ([#186](https://github.com/StevenBuglione/wordperch/issues/186)). A catalog runs per connection, and copies from each are matched as above ([#187](https://github.com/StevenBuglione/wordperch/issues/187)). Decided December 14, 2026:
   - **The first library stays.** `library_active_source` keeps naming the library readers sign in to, with its generations and source replacement as before. `V62__library_members.sql` adds `library_member`: the other libraries, in the owner's order, each with a stable short key, a name, a provider and the owner's link sealed with the installation key. Their connections have no generation, so a replacement of the first library never meets them.
   - **IDs.** The first library's section, series and writer IDs reach clients as they are, so installed apps keep working. Another library's are written `@<key>/<id>`, and a first library's ID that starts with `@` is written `@/<id>`. Per-reader permissions use the same IDs, so section `1` of one library never allows section `1` of another.
   - **Queries span every library.** Browsing, search, series and authors read every catalog at once. The visibility condition matches each library's sections in that library only.
   - **Books go to their copy's library.** Preparing, covers and metadata use the provider and link of the library that holds the copy. Progress is read and written only with the reader's own link, never the owner's.
   - **Local and remote sources.** Built-in folders use WordPerch permissions. A remote account belongs to one reader and one connection. The owner verifies the server installation during setup. That credential is discarded after verification.
   - **Ordering.** The owner can submit all connection IDs to order the complete catalog. Older clients that only send additional connections keep the legacy connection first. The original installation continues to use its replacement workflow.
   - **Removing keeps reader data.** Another library's connection is `member-<key>`. Removing it deletes only its `library_member` row, so its catalog, copies and everything readers made with its books stay. Adding the same place again takes back that connection and key, so readers' permissions and links to its books work again.
   - **Reader accounts.** V79 records the external account on each reader link. V88 includes its creation time so reusing the same upstream ID cannot silently grant access as a different account. Remote connections require individual reader credentials.
     - **Linking.** A reader links their account in **Settings → Library and server → Your libraries** (`/api/v2/me/libraries`). The library checks the key first. The key goes into the reader's vault slot `library/member-<key>` ([credential vault](credential-vault.md#other-libraries-accounts)), never into a route's answer.
     - **What each reader sees.** That library's sections, catalog sync and books go through the reader's own link, so the library enforces its own access, narrowed by the owner's permissions as well. A reader who hasn't linked sees none of its books and can't open one by ID. Lending (#100) follows: a borrower reads through the lender's link, and a loan ends when the lender loses access.
     - **Age limits.** The catalog keeps one age rating per book, so the strictest of a reader's limits applies to everything they browse. An account with an age limit on any library they link narrows the rest. A library may also judge a whole series; see [Age limits](#age-limits). A library that refuses a reader's key marks it **Needs relinking** and shows them nothing until they link again.
     - **Unlinking** deletes the link and the vault slot only. The reader's places and notes are kept on works, and come back if they link again. Turning the switch off, disabling or removing the library keeps every reader's link.
   - **Slices.** The schema, IDs, queries and routing came first, tested with two synthetic libraries, then the owner's list, then readers' own accounts. No kind with accounts is installed yet: the tests use the in-memory library.
4. **Matching and decisions.** Identifier and hash linking, title-and-author suggestions, confirm, split and merge, with the admin list.
5. **Editions.** Position and confirmed-reading carry-over, the "anchored to another edition" state, and fixtures.
6. **Catalog.** One card per work, the copies on the book page, and unavailable books.

## Acceptance criteria for the first deliverable

- `V55__work_copy_identity.sql` upgrades a synthetic V54 database (one Kavita connection, single-book and multi-book series, editions, checkpoints, notes, marks, catalog rows and catalog progress). After the upgrade:
  - every book ID, edition ID and checkpoint reads back unchanged;
  - each book has exactly one copy with the same ID and link `origin`;
  - `PRAGMA foreign_key_check` reports nothing.
- A provider ID that isn't a number, such as `"series-α"`, round-trips through `library_copy` and the catalog tables at the storage level.
- Catalog sync, preparing a book, the library's own position and source replacement read and write copies, and the server's tests pass. Tests insert books straight into the database as a work and its copy.
- `./tools/verify fixture-parity` passes.

```
tools/dev/rust-gate check
./tools/verify fixture-parity
```
