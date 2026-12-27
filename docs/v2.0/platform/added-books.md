# Books people add themselves

Anyone with the **Upload** switch can add book files from the app. Nobody chooses a library or a folder: WordPerch makes a library of its own for them the first time. This is the server's part of [#374](https://github.com/StevenBuglione/wordperch/issues/374).

## Who sees an added book

- An admin's books start as everyone's. They are in one library named **Added books**, which the owner can restrict like any other.
- A reader's books start as private. Each reader has a library of their own that only they see. It is not listed under Administration, and admins, other readers, televisions and agents don't get its books.
- An admin can share, and so can a reader who has both **Upload** and **Edit book details**, unless their own libraries leave **Added books** out. Sharing and taking back keep the book's id, its progress and its notes.
- A private book never joins another person's book, not even one with the same ISBN. When two people add the same file, neither is told about the other, and the file is kept once.
- Losing **Upload** stops adding. Reading and removing go on.

## Adding a file

1. The app announces a file with a key of its own, its name and its size. The same key always gets the same item, so a lost answer adds nothing twice.
2. It sends the file in parts of up to 8 MiB. Each answer says how much has arrived. After a break the app asks, and goes on from there. A restart changes nothing. An unfinished file is kept for seven days.
3. The server checks the file: its digest, whether this person can already see the same file in any library, and whether the book can be read. Then it is on the shelf. Files are checked one at a time. A file that stops the server three times is given up.

A file can be 512 MiB. WordPerch keeps 1 GiB of the disk free, and counts files that are announced but not there yet, each twice, because the first backup needs a copy.

An item is `uploading`, `checking`, `added`, `already_there` or `failed`. The API describes the reasons and limits in [the contract](../../../contracts/v2/setup.openapi.json) under `/api/v2/me/added-books`.

## Where things are

| What | Where |
|---|---|
| Unfinished files | `adding` in the staging folder, one file for each item |
| Files of added books | `assets/originals`, named by digest, like the ones kept for offline reading |
| The libraries | `added_library`, over ordinary rows in `library_member` and `folder_source` |
| The books | `folder_entry`, like those of a folder library |
| What each source said | `book_record` and `book_identifier` |
| What a person changed | `book_edit` |

Details are worked out from the stored records every time: a person's change first, then the names the library already uses, then the file, then the sources that look books up. Taking a change or a source away brings back the next best value. An identifier is a kind and a value, so a source can bring kinds WordPerch has never heard of.

The offline cache never deletes the file of an added book and doesn't count it. When the last person who has a book removes it, its file goes at once, with the prepared text, pages, converted copy and cover kept from it. If that is interrupted, the hourly tidying finishes it. Progress, notes and changes stay, so the same file added again brings back the same book. A cover of a book that only one person sees is never kept for the sign-in page.

## Looking a book up

When an admin has turned on an [outside source](outside-sources.md) for books, each added book is looked up once. Fixed rules in `crates/sources/src/books/judging.rs` decide which record is the book, and nothing is filled in from a record they don't settle on:

- **Taken without asking.** A record found by the file's ISBN, if neither its title nor its author says otherwise. Or the only record with the same title by the same author, in the same language and with the same number in its series.
- **An ISBN of another book.** If the title or the author of its record is another, the ISBN proves nothing. The book is searched by title and author, and if that settles nothing the reader is asked.
- **Asked about.** The author is missing, two records fit, the subtitle, language or number is another, the title is one many books have, such as "Selected Poems", or one word of the title is misspelt. The question offers at most four records. Until it is answered the book stays as the file says.
- **Nothing found.** No record fits. The file's own details stay, the app says that nothing more was found, and the reader can search by hand.

The same file with the same answers always ends the same, whatever order a source answers in and however often it is asked. A source can bring an identifier or a field that WordPerch doesn't know. Both are kept and shown under the source's name, but a new field can't be edited.

### When the sources don't know the book

If nothing was found, the reader's own AI may help, if they connected one and said yes. Nothing is sent before that:

- The first time a book they added isn't found, or its place is unclear, its card and its details ask "Let AI look for this book?" and say what the AI gets. The answer is `lookForBooks` in their AI settings, with a switch in **Settings > AI & voice**. It has three states: not asked yet, yes and no.
- A yes counts for later books too. A no isn't asked about again. Turning the switch off stops everything that hasn't been sent.
- The server says when to ask, with `offerAi` on the added book. It is there only while the reader hasn't answered, for a book added in the last week that the AI could help with, and only if the reader has an account that can answer.
- A restored backup never brings back a yes that was withdrawn since.

The AI only names a number. It never fills in a detail:

- The AI gets what the file says about the book and the kinds of number the sources read. It answers with one kind and one value, or with nothing. An answer with anything else in it is thrown away.
- WordPerch asks the sources for that number. The record that comes back is held against the file by the same rules as a search. The same title by the same author is taken. A partly different one is asked about. A record by another author is dropped, and so is a number no source knows.
- So every detail comes from a record that was fetched, and the app shows it under the name of the source it came from. The AI searches nothing on the web, on purpose: a source answers with a record that can be checked.

The AI can also answer the one question of [fitting a book in](#fitting-a-book-in):

- It sees the new book and the matches that question offers, never the rest of the library or what anyone read. It answers with the number of a match, or 0 for none.
- WordPerch takes the choice only if a fetched record of the book backs it: the record names that author, or that series or book by the same author. Without such a record the AI isn't asked at all.
- Its choice is placed like the reader's own answer, with undo. Any other answer leaves the question with the reader.

After a yes, this happens in the background with the AI of the person who added the book, for books added in the last week. Each question is sent once, at most 20 a day for each reader, and none while that reader waits for another answer or is near a limit of their account. Nothing is sent for a book that a reader keeps from AI. Each request is in the reader's Activity.

## Author names

A file often names its author twice: the way it is said and the way it is sorted. The one that is said is shown and the other is kept beside it. A file that only has "Linden, Mae" is shown as "Mae Linden". `wordperch_core::names::shown` decides this, and turns a name round only when all of this holds:

- There is one comma, and only Latin, Greek or Cyrillic letters.
- The family name is one word, or it is two or three and only one given name follows, with or without initials, as in "García Márquez, Gabriel". Two full names on both sides, as in "Mae Linden, Tom Reed", are two people.
- No part is an ending such as "Jr.", a word that joins people, or a word for a company or an unknown author.
- The book isn't in a language that puts the family name first, and the family name isn't a common Chinese, Korean or Vietnamese one.

Anything else stays as the file says. A plain name in the place of the sorted one is always used. Books in folder libraries keep their names, because the ids of their authors come from them.

## Fitting a book in

After a book is added, fixed rules compare it with the books its reader may see: first by identifier, then by title, author, series and number, each with a fixed score. `crates/library/src/fitting` holds them as a pure function, so the same shelf gives the same answer.

- A clear match is placed: with the book it is another file of, in a series, or under the author's name as the library writes it. `copy_fit` keeps what was changed, and undo takes back exactly that. An undone placement isn't made again.
- If it isn't clear, the book gets one question with up to four candidates. It never gets a second one, and it can be read meanwhile.
- A series that belongs to a library stays as that library has it. `copy_series` only says that a copy is shown there.
- When a book joins another file of the same book, it takes the id of the one that was there first. Its own id keeps working, and undo gives it back. Changing its title or authors afterwards leaves it joined; only undo or sharing takes it apart.
- Several people's copies can hang on the same book. When one of them leaves, by undo or because it is removed, the others stay where they are, and the ids they were saved under keep working.
- Placing also writes where the book is shown: `copy_series` names the library's series and `copy_writer` the library's author. The lists, the series and author pages, search and Home put both on top of the library's own rows for each reader, and only when that reader sees another book there. The library's rows, and the counts, covers and next book of everyone else, stay as they were. `copy_writer` is filled only when exactly one visible author has the same name.
- A private book is placed for its owner alone. Sharing it takes the placement off and places it again against what everyone may see.
- After a library sync, added books are compared again with what the library now has. Only a clear match changes anything.

An admin can remove a book someone shared with `DELETE /api/v2/admin/shared-books/{id}`. Private books aren't found there. The request needs administration to be open. `GET /api/v2/books/{id}/detail` answers `shared` to an admin when a book can be removed this way, and to nobody else.

## A cover of one's own

`PUT /api/v2/books/{id}/own-cover` takes a picture of at most 10 MB. The helper reads it and draws it again as a JPEG at most 1200 wide, and only that JPEG is kept, in `own_cover`, so every backup holds it. `DELETE` on the same address brings the earlier cover back. The library's own file or server is never changed.

- On a private copy only its owner sees the picture, also when that copy hangs on a book the library has. For any other book everyone does, in every library that has it.
- `PUT /api/v2/books/{id}/drawn-cover` chooses the cover the app draws. A picture chosen before is deleted, lists answer `coverState` `none` and `GET /api/v2/books/{id}/cover` answers 404. `DELETE` on `own-cover` takes this back too. For a book that has no cover beneath, nothing is kept.
- The owner of a private copy may always change its cover. Any other book needs the permission to edit details. A borrowed book can't be changed.
- Sharing a private book shares its cover too.
- The picture goes when its book is removed, or when the owner of a private book erases their records. Adding the same file again doesn't bring it back.
- `ownCover` in `GET /api/v2/books/{id}/detail` says whether this reader may change the cover, whether they chose the picture themselves, and where the cover beneath it comes from. Its `version` changes with the picture. `GET /api/v2/books/{id}/cover?of=found` serves the cover beneath.
- While a book has a private copy, no cover of it is kept for the sign-in page.
- Anyone can open the sign-in page. When the owner turns covers on there, a server with Kavita shows covers its Kavita readers have opened, as before. A server without Kavita shows covers from its shared folders only, checked again each time the page opens. A reader's own library and a linked server never appear there.

## Changing the details of any book

`GET /api/v2/books/{id}/details` says for every field where its value comes from and whether this reader may change it. `PUT` and `DELETE` on `/details/{field}` change a field and take the change back. For an added book they do the same as the addresses under `/me/added-books`. For a book from a connected library the answer also names that `library`, and what the library said has the source `connection`.

- Nothing is written to the connected library. The change is kept in `own_detail`, for one copy of the book, and lies on top of every later sync.
- The title, authors, description, year, language, series and number can be changed.
- For the series, a name is enough. If the library has a series of that name, in the same section first, the book goes there. Otherwise WordPerch makes one, and other changed books with the same name join it. When the library later gets a series of that name, the books move into it. `null` takes the book out of its series. A book that is in no series has no number.
- The chosen series is worked out again after every sync (`own_details/series.rs`), so a renamed series keeps its books and one the library removed doesn't take them along. A book the library lists alone is shown in the series other books were moved to under its name.
- Someone who can't see any other book of that series sees the book without a series.
- Everyone who has the book sees the change, so it needs the permission to edit details. The owner of a private copy may always change that copy, and only they see it. A borrowed book can't be changed.
- If several libraries have the same book, the change is made to every copy of it except other people's private ones.
- `found_detail` holds what the library itself says about a changed copy, and each sync renews it. Taking a change back shows that, not what stood there when the change was made.
- The lists, series and author pages, search and Home read the changed rows of the catalog, which are written with the change itself. An author's name that the library also has keeps the library's author. A book that is alone in its series gives that series its name, too.
- When the person who made a change erases their records, it stays, without their name.

## One author or series that is there twice

`GET /api/v2/admin/tidy` lists authors and series that look like one but are listed as two or more, with the reason for each. Except for the case below, nothing is joined until an admin says so. The request needs administration to be open.

- `POST /api/v2/admin/tidy/join` joins what one or several suggestions name. If the library changed since the list was read, nothing is joined and the answer is `suggestion_changed`.
- `POST /api/v2/admin/tidy/suggestions/{id}/apart` keeps the sides apart, so they are never suggested again.
- `DELETE /api/v2/admin/tidy/steps/{id}` takes either back.
- On a phone, an admin finds this under Your server, Libraries, Tidy up. The row is there while there is something to look at or to undo. Names that differ only in spelling can be joined in one go. For the others the admin picks the name that stays, or keeps them apart.
- A join changes what WordPerch shows, for everyone, and nothing else. The library, its files and `copy_series` and `copy_writer` stay as they are. `tidy_joined` keeps which side is shown under which, and the views `shown_series` and `shown_writer` apply it, also to books that arrive later.
- The page of a name that was joined to another answers 404 until the join is taken back.
- Someone who can't see the library of the name that stays keeps the name they know.
- Private books are never part of a suggestion, but a join also counts for them on their owner's pages.
- Two people a source knows as different are never suggested. A source that knows both as one person is a reason to join them.

### An author a folder library also has

If a [folder library](folder-library.md) names an author who is already there, the two become one by themselves after a scan or a sync. All of this has to be true:

- Exactly two authors have the same letters, whatever their case, spaces, dots and accents. With three or more, the question stays in Tidy up.
- At least one of them is in a folder library.
- Every library in which either has a book is open to the same readers. A library with a reader limit, or one that a member can't see, keeps the two apart.
- Neither is known only from someone's private book.

For a connected library, "open to the same readers" is what it showed each reader at their last sync, kept in `catalog_sync.libraries`. After an upgrade nothing is joined until everyone has synced once.

Such a join is listed in Tidy up like any other (`tidy_step.itself`). Taking it back keeps the two apart for good, also at the next scan.

### A text and a recording of one book

Tidy up also asks "Same book?" about works that look alike, with both covers, from `GET /api/v2/admin/works/matches`. See [audiobooks](audiobooks.md#among-the-books).

## Backups

Backups and copies elsewhere hold the files of all added books, private ones included. Each file is in a backup once. Only `wordperch backup create`, which copies the database alone, leaves them out. Unfinished files are not in it: after a restore the app sends them again from the start.

## When someone erases their records

`DELETE /api/v2/me` also deletes the person's private books, with their files. Books they shared stay for everyone.

## Code and checks

- `wordperch-folders-api::adding` is the contract and `crates/folders/src/adding` the implementation. `crates/http/src/api/adding.rs` serves it.
- The view `private_copy` names the copies only one person sees. Matching, linking and notifications leave them out, and titles come from a copy everyone may see if there is one.
- `crates/http/src/api/adding/tests/looking/classics.rs` looks up fourteen files of public-domain books with good, wrong and missing details. `sample.rs` beside it runs the sample source of the [plugin guide](plugin-kit.md) in a server. `advised.rs` answers with a scripted stand-in for the reader's AI, and invented numbers, authors and series change nothing there.
- Run `tools/dev/cargo nextest run -p wordperch-folders -p wordperch-http adding` and `tools/dev/cargo nextest run -p wordperch-server --test restores added`.
