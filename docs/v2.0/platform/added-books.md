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

Details are worked out from the stored records every time: a person's change first, then the file, then the sources that look books up. Taking a change or a source away brings back the next best value. An identifier is a kind and a value, so a source can bring kinds WordPerch has never heard of.

The offline cache never deletes the file of an added book and doesn't count it. When the last person who has a book removes it, its file goes at once, with the prepared text, pages, converted copy and cover kept from it. If that is interrupted, the hourly tidying finishes it. Progress, notes and changes stay, so the same file added again brings back the same book. A cover of a book that only one person sees is never kept for the sign-in page.

## Backups

Backups and copies elsewhere hold the files of all added books, private ones included. Each file is in a backup once. Only `wordperch backup create`, which copies the database alone, leaves them out. Unfinished files are not in it: after a restore the app sends them again from the start.

## When someone erases their records

`DELETE /api/v2/me` also deletes the person's private books, with their files. Books they shared stay for everyone.

## Code and checks

- `wordperch-folders-api::adding` is the contract and `crates/folders/src/adding` the implementation. `crates/http/src/api/adding.rs` serves it.
- The view `private_copy` names the copies only one person sees. Matching, linking and notifications in `crates/library` leave them out.
- Run `tools/dev/cargo nextest run -p wordperch-folders -p wordperch-http adding` and `tools/dev/cargo nextest run -p wordperch-server --test restores added`.
