# Reading apps over OPDS

Decision record for [#129](https://github.com/StevenBuglione/wordperch/issues/129). Other reading apps can browse each reader's library and download books from it over OPDS. Library IDs come from [#90](library-identity.md). Accounts and permissions are WordPerch's own.

## Decision

- **Format.** The catalog is OPDS 1.2: Atom feeds under `/opds/` (below any configured base path). An OPDS 2.0 JSON feed is not part of this slice. The 1.2 feeds come first because e-reader apps support them most widely.
- **What a reader sees.** A reading app sees exactly what that reader sees in WordPerch, and never another reader's books:
  - only their Kavita account's libraries, narrowed by the owner's [permissions](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/auth/ReaderPermissions.kt);
  - only books within their age limit.

  Feeds are built from the library's own views. A reading app gets no second path to a book.
- **Downloads.** A book's acquisition link serves its original EPUB through the same checks as preparing a book in WordPerch: the reader's account must allow downloads, and the owner must not have turned downloads off. Each download is logged against the app password that asked for it. The reader sees the log beside the password.
- **Sign-in.** HTTP Basic, with a username and password WordPerch generates for one reader. The reader makes a password in Settings → Library and server → **Reading apps** and gives it a label. That page shows the catalog address, each password's label, username, last use and downloads, and a Revoke action. It appears on phones, tablets and the web, never on a TV.
  - The password is shown once and stored only as a SHA-256 digest. It is long and random, so a slow hash adds nothing.
  - Revoking it stops the next request. Removing the reader's profile, or deactivating the reader, removes or stops every password.
  - The reader's main sign-in (a WordPerch session, a Kavita key or password, an identity-provider account) is never accepted here, and an app password opens nothing but `/opds/`.
- **Reading position.** Off for this slice. Other apps don't sync your place with WordPerch, and WordPerch doesn't read theirs. Their downloads don't change what WordPerch shows as reading or finished.

## Feeds

| Path | Kind | Contents |
| --- | --- | --- |
| `/opds/` | Navigation | Start: Continue reading, Recently added, Series, Authors, and the search template |
| `/opds/reading` | Acquisition | Books the reader is reading, newest first |
| `/opds/recent` | Acquisition | Books by date added, newest first, paged with `next` links |
| `/opds/series` and `/opds/series/{id}` | Navigation, then acquisition | Every series the reader can see, then one series' books in order |
| `/opds/authors` and `/opds/authors/{id}` | Navigation, then acquisition | Every writer, then one writer's books |
| `/opds/search.xml` and `/opds/search?q=` | OpenSearch description, then acquisition | Search across titles, series and writers, up to 100 characters |
| `/opds/books/{id}/cover` | Image | The book's cover |
| `/opds/books/{id}/file` | EPUB | The original EPUB, as an attachment |

Each book entry carries:

- a stable `urn:wordperch:book:` ID made from the #90 text ID;
- its title, writer, series and number, and year;
- an `http://opds-spec.org/acquisition` link of type `application/epub+zip`;
- `http://opds-spec.org/image` and `.../image/thumbnail` links.

Links are absolute paths below the base path, so they resolve the same way behind a reverse proxy that keeps that path.

## Behind a login proxy

A proxy that asks for its own sign-in (single sign-on in front of the whole server, for example) must let `/opds/` through unchanged, including the `Authorization` header. Most reading apps can answer only one Basic challenge. WordPerch's own Basic check then decides access. The reader web app and the API keep the proxy's sign-in.

## Limits

- Failed sign-ins and catalog requests share a bounded rate limit, like reader sign-in.
- Requests carry `Cache-Control: no-store`, so a shared cache never keeps one reader's feed for another.
- A book that still needs a choice of edition, or whose file fails WordPerch's checks, gets the same refusal as in the reader. It never gets a partial file.

## Verification

[`OpdsTest`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/test/kotlin/wordperch/server/OpdsTest.kt) runs the routes against a stand-in Kavita with synthetic books and two readers. It covers:

- passwords: shown once, stored hashed, revoked, other readers refused, and main sign-ins refused;
- library and age narrowing, and downloads turned off;
- download logging, paging and search.

The Settings page has catalog scenes `reading-apps` and `reading-apps-made` for phone and tablet, against synthetic passwords.

Each feed is parsed and checked for the Atom and OPDS 1.2 rules the clients rely on: namespaces, IDs, titles, `updated`, `start` and `self` links, link relations and types. No OPDS feed validator was available offline, so no external validator was run.

## Later

- OPDS 2.0 JSON feeds alongside 1.2.
- Syncing reading position with apps that support the OPDS Progression draft.
- An OPDS Authentication Document, once a target app needs it.
