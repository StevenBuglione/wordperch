# Reading while the library or the server is away

Decision record for [#93](https://github.com/StevenBuglione/wordperch/issues/93). There are two caches.

- The **server** keeps prepared books, so readers go on reading while Kavita (or a library plugin) is down.
- **Phones, tablets and the browser** keep books, so a reader goes on reading while the server is out of reach.

## Decision

### On the server

- **What it keeps.** It keeps the prepared original of every book a reader opens. When a reader opens a book in a series, the server also prepares the next book in that series in the background, provided the reader may read it. Originals live in `staging/originals/<sha256>.epub` and are shared by every reader who opens the same file. Their text is already in the database (`reading_resource`, `reading_block`), so the original file is what's needed to serve the book again.
- **The cap.** It is 5 GB. No page has a setting for it. `offlineCacheGb` in `/api/v2/admin/settings` changes it to 1, 2, 5, 10, 20, 50 or 100 GB, and `offlineCacheUsed` reports the current total.
  - After each book is prepared, a background pass removes the least recently read originals until the total is within the cap.
  - It never removes the book just prepared, or a book that any active reader has in Continue reading. A book stays in Continue reading while its status is "reading", in WordPerch or in Kavita.
  - A removed book is fetched from Kavita again the next time someone opens it while Kavita is up.
  - A new cap takes effect after the next book is prepared.
- **Who may read offline.** Every time the library confirms that a reader may read a book, WordPerch records that it did (`offline_access`, written at most every ten minutes). While the library is down, the reader may open only books confirmed for them in the last **30 days**.
  - A refusal seen while the library is up ends that reader's offline access to the book straight away. Those refusals are "book not found" (no longer in their libraries or within their age limit) and "download denied".
  - A reader who is signed out, deactivated or removed gets nothing, because the session check runs first, as always.
  - Forgetting a book in Settings removes its access record along with the reader's other data for that book.
- **What "down" means.** Only "upstream unavailable" and DNS errors count as down. Any other answer from the library, a refusal included, is treated as an answer.
- **Home while the library is down.** It lists only the books the reader may still open, with their places, and sets `libraryOffline: true`. Phones, tablets and the web show a quiet notice above the content: "Library offline. Opened books still read." The Library tab, search, shelves and covers need the library and stay unavailable until it returns. Covers show their typeset placeholders.
- **Home when one of several libraries refuses its key.** The other libraries' books stay. `linkAgain` in Home's answer lists the refused libraries by name, only for the reader whose link it is. Phones, tablets and the web show a quiet line above the books, "North is disconnected", with Reconnect beside it. A TV says to reconnect on the phone. The line goes away once the library is linked again, or when its link or the library is removed. A refused only library fails the whole page with `upstream_key_rejected`, and Home asks to reconnect instead.
- **Backups.** Backups copy only the originals still kept. An evicted original is left out of the archive, and the restored server fetches it again when someone next opens the book.

### On devices

- **Keep on this device.** This switch is in a book's **Details**, on phones, tablets and the web. It keeps the whole book: its text, chapter markup, pictures and place. A comic keeps its pages instead, as pictures drawn at the narrowest width that covers the device's window, with its next issue ([comic reading](comic-reading.md)). A scanned PDF can't be kept yet. The book's More menu offers the same action.
  - The server draws each picture at the narrowest page width that covers the device's window (`width` on the image route), and sends the book's own file when that is lighter. Clear parts stay clear.
  - Pictures come after the text. One that fails leaves the book kept without it, and is asked for again the next time the device is on Wi-Fi. A picture the book doesn't hold isn't asked for again.
  - A book kept by a version without pictures gets them the next time the app is open on Wi-Fi, one after another. Its chapter markup is read again, but its text and place stay as they are. If the server has dropped the book's original since, it prepares the book again first. Wi-Fi here means a connection the system doesn't count as metered or limited. A browser that can't tell counts as Wi-Fi only without a touch screen.
  - The size shown for a book counts its pictures, and removing the book removes them.
  - The owner's download permission governs it as before.
  - Turning it off, removing the book in Settings or the More menu, and Remove downloads all leave a book whose place read on the device hasn't reached the server yet. That book goes once the place is sent.
- **Kept automatically.** While reading from the server, the reader keeps the current chapter and the next one as a single automatic entry. Opening another book replaces it.
  - A regular open of a text edition starts the cache in the background even if the reader closes without turning a page. It uses the chapter text and metadata the reader already fetched, publishes the current chapter first and then fills in the next one. The initial local position in a new book makes no progress write to the server.
  - An online open still checks the edition manifest and current position. The reader uses the device copy for matching text blocks, including the next chapter. A missing or damaged block falls back to the server. A newer position, a pending offline save or a manual download takes precedence over a late prefetch.
  - On a phone, Resume and the reading bar can display the cached page or paused word while these checks run. The temporary view is read-only and records no reading time.
  - The automatic copy is enough to carry on if the connection drops mid-chapter. It is not counted as a kept book: it gets no offline mark and doesn't appear in Saved.
  - It is skipped when the owner has turned off downloads for the reader.
  - Its pictures are kept only on Wi-Fi. Those the next chapters still use stay, the others go.
- **Storage.**
  - The web keeps books in IndexedDB (database `wordperch.books`, store `files`). Books kept in local storage by an older version move across the first time they're opened.
  - A browser without IndexedDB, such as some private windows, falls back to local storage.
  - Android and iOS keep books in app files, as before.
- **Places read offline.** A place read without the server is saved with the book and flagged in the device's list of kept books. When the server comes back, the place is sent through the existing progress write. That write is idempotent, with `Idempotency-Key` and `If-Match` revision checks, so a newer place saved on another device is kept rather than overwritten. Remove downloads keeps any book whose place hasn't been sent yet. A book that isn't kept on the device leaves its place in the list of places without a book (`LeftPlaces`), which is sent in the same way, and before the book opens again.
- **TV.** A TV keeps nothing on its own storage. It reads from the server with `TvReader` and holds only the open book in memory, so it has no switch, mark or downloads line. Home on a TV still comes from the server, and the server answers it from its own cache while the library is down.
- **Status.**
  - Covers of books the reader kept carry a small download mark in the corner. Covers too small to hold one (thumbnails under 72 dp) go without.
  - Settings → Library and server → **On this phone / tablet / browser** shows a storage line ("4.7 MB used. 3 books available offline.") with **Remove downloads**, and lists each kept book, the automatic copy and any places waiting to be sent.

### A new reading

**Read Again**, **Listen Again** and **Start over** begin a new reading of a book. A place from the earlier reading must never replace the place in the new one, even if it reaches the server later. The time of a save can't settle this, because a device's clock may be wrong and a place read offline arrives late. So each place belongs to a reading.

- The server keeps the revision each reading began with, per reader, in `reading_start` for a text and `audiobook_start` for a recording. No row means the first reading.
- Every reply with a place carries `WordPerch-Reading-Began`, the revision the current reading began with, or 0. A client sends back the number it knows with each save. If the reading has begun again since, the server refuses the save the way it refuses one with an old revision, and nothing changes.
- A save with `WordPerch-New-Reading: true` begins a new reading. Start over begins one as well, for every copy of the text and for its recordings. The connected library's own position stays as it is.
- The device says that the book was started again and offers the new place. The reader can also take the device's own place into the new reading. Until the reader has chosen, nothing is saved.
- A place read offline in the earlier reading isn't sent and isn't thrown away. It waits on the device, and the book asks the same question the next time it is opened there.
- A save can reach the server while its answer doesn't. A place that waits on the device therefore keeps the key of the last save without an answer, and sends that save again first. The server answers a key it knows from its receipt. So the device learns that a new reading is its own, and doesn't take it for one begun elsewhere. A TV has no such key and compares the place instead.
- An answer that comes late clears only the place it is about. If **Read Again** was tapped in the meantime, the new reading still waits and is sent.
- A book or recording that ended offline keeps the time it ended. The device sends it with `WordPerch-Finished-At` when the server answers again. The day counts once, also if the book was started again in between, and it doesn't mark the new reading as finished. A time in the future counts as now.
- Finish days, highlights, notes and bookmarks belong to the book and not to one reading, so they stay.

**Older versions.** An older server ignores the headers and sends none, and the app then works as it did before. An older app sends no number, and the server then checks only the revision, as before. When an older app goes from the end of a text back to its beginning, the server takes that as a new reading. One case stays open: if an older app first takes over the current revision and then saves its earlier place, the server can't tell that from ordinary reading.

### When something waiting may leave the queue

Notes, finished marks, card reviews and reading places written while the server is away wait on the device. One of them leaves the queue only when the server says it is stored, or that this very item can never be stored: the note no longer exists, or its text isn't valid. Anything about the sign-in, the link to a library, a permission, a limit or the server itself means "later".

- **The app** has a list of the answers that end the wait, `neverStorable` in `lib/domain/waiting_writes.dart`. It keeps the item after any other answer, also one it doesn't know. A note with an unknown answer is set aside for that round, so the notes behind it still go.
- **How often.** When the server refuses, the pause between two tries grows from 2 seconds to 15 minutes, and on a TV from 1 to 15 minutes. When there is no answer at all, a note is tried again after 30 seconds at most. A wait the server asks for (`Retry-After`) is kept. The app also tries everything at each start and after the library is connected again.
- **What the reader sees.** One message in a session says that notes and places stay on the device, and why. A waiting note stays in its book's notes, is counted on the Notes page and can be deleted. A finished mark or a place has no list of its own; a newer place replaces the one that waits.
- **The server** turns every other refusal of such a request into 503 `reader_unavailable`, because app versions already installed keep an item only for that answer. The real code and status travel beside it as `because` and `refused`, so the app still says that the library has to be connected again. `crates/http/src/api/later.rs` names the requests and does this in one place. A request with an API key gets the original answer.
- **Both lists** are compared with `tests/fixtures/waiting-writes.json`, and a test on each side goes through every code the server's sources can answer with.

A book that can't be opened is a case of its own, described next: its notes and places wait for it.

### When a reader may no longer open a book

A reader can lose a book when its library is taken from them, an age limit changes or a loan ends. The book then leaves everything that shows it, and the reader's own work stays.

| | While access is gone | When it comes back |
| --- | --- | --- |
| The book on the server: text, file, cover, contents, X-Ray, search, chat about it | Refused with `book_not_found`, or left out of lists | As before |
| A TV that shows it | The next request is refused | The reader sends it to the TV again |
| A study question that was queued | Its answer is refused, even if it arrives later | It can be read until it expires |
| Notes, highlights with the words they mark, saved study questions, notebook pages and chats | They stay the reader's. They can be read, changed, exported and deleted | As before, on the same passages |
| Places, bookmarks and reading history | They stay on the server, out of sight | As before |
| A book kept on a device | It stays until the device next reaches the server. Then its text and pictures go | The reader keeps it again |
| A place read or listened to offline and not sent yet | The device keeps the place without the book or its sound | It is sent once, unless a newer place was saved elsewhere |
| A note or notebook page written offline and not sent yet | It stays on the device, and nothing else waits for it | It is sent once |

- A library that refuses the reader's key hasn't taken a book from them. Questions about its books get `upstream_key_rejected`, also while another library of theirs still answers, so a kept book stays on the device and opens from there, and notes and places wait until the library is linked again. This is said only about books the refused link had shown the reader before; every other book stays `book_not_found`. Up to build 298 a second working library made the server call the book gone, and the device then removed its kept copy.
- A device that is offline can't know that access ended. Until it reaches the server, a kept book can still be read there.
- Work that waits on a device belongs to the reader who wrote it. It is never sent for another reader who signs in on the same device.
- An audiobook kept on a device goes the same way. Its unsent listening place waits without the sound, the title or the cover.

## Alternatives considered

- **Caching Kavita's responses rather than WordPerch's prepared books.** Rejected. Kavita's answers carry its own sessions and paging. Reading needs only the prepared text and the original, which WordPerch already owns.
- **Evicting by age or by size alone.** Rejected. Readers return to the books they read most recently, and evicting a book someone is in the middle of is exactly the failure this feature exists to prevent.
- **Keeping the whole current book automatically on every device.** Rejected. Large books would fill phone and browser storage without the reader choosing it. The current chapter and the next cover a dropped connection, and Keep on this device is there for anything longer.
- **Keeping books on the TV.** Rejected. A shared TV has no reader of its own to own a download, and it reads from the server on the same network.

## Limits

- Offline access lasts 30 days from the last time the library confirmed it. After that, a reader must reach the library again.
- The automatic copy holds two chapters. Reading past them without the server needs Keep on this device.
- Offline reading covers books from every library the server serves. Preparing the next book in a series does too.
- The server never evicts books in Continue reading, so a household with more of them than the cap can go over the cap. In that case it keeps them all.

## Verification

- The conformance suite runs against a Kavita stand-in that can go down. "a book reads on while its library is down" (`suite/reading.rs`) and "a book opens from the copy kept while its library is down" (`suite/prepare.rs`) check that a book the reader opened still reads while Kavita returns 503, and that other books and other readers are refused.
- `a_book_taken_away_leaves_only_the_readers_own_words_and_comes_back_whole` (`crates/http/src/api/catalog/scheduled/tests/taken.rs`) asks every read operation of the API, on a phone and a paired TV, before a book is taken away, while it is gone and after it is back. A second reader in the same household is asked too.
- On devices, `waiting_writes_test.dart` covers what ends the wait, `kept_books_refused_test.dart` covers a kept book that is refused and its place, `unkept_place_test.dart` the place of a book that isn't kept, `note_queue_test.dart` a note, `page_writer_test.dart` a notebook page, and `kept_books_owner_test.dart` and `kept_books_inherited_place_test.dart` a device that changed readers (all in `apps/flutter/test`).
- `apps/flutter/test/offline_pictures_test.dart` covers a kept book's pictures: size, failures, Wi-Fi, permission, removal, and a book kept before pictures were.
