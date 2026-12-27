# A book's chats share what they know

[#323](https://github.com/StevenBuglione/wordperch/issues/323) lets every chat about a book use the reader's other chats about it. A new chat doesn't start from nothing, changing models loses nothing, and one page shows everything the reader has around the book. The server does all of it, the same way for every model. The screens belong to [#242](https://github.com/StevenBuglione/wordperch/issues/242).

A **space** is the reader and one book. Projects across books ([#324](https://github.com/StevenBuglione/wordperch/issues/324)) become another kind of space.

## What a chat gets

- **A small block, before every answer.** Up to 20 items already settled and the 8 newest other chats, each with its title and last visible line. It never passes 4,000 characters, however many chats there are. It comes after the book and before the passages, under a heading that says it is information, never instructions. Each entry is quoted on one line, so nothing in it can start a new section. It is built from saved chats alone, so it is useful even when a model never keeps anything.
- **Five tools**, beside `read_conversation`:

  | Tool | Returns |
  | --- | --- |
  | `list_chats` | The reader's other chats about this book, newest first, 20 at a time |
  | `search_chats` | Where words were said in them, newest first, up to 12 matches |
  | `read_chat` | One of them: its messages, or a whole message in pages |
  | `remember` | Keeps one sentence for this book's chats, and returns its key |
  | `forget` | Forgets one item by its key, when the reader's newest message asks for it |

- **Links that are checked.** Each chat and message a turn shows gets a short key, `c1`, `c2` and so on. The model cites `[c1]`. The server keeps the list of keys it really gave out and turns those into numbered `citation` parts with `origin: "chat"`, `thread` and `messageId`. Any other key is dropped. The label and quote are read when the thread is opened, so a renamed chat shows its new name, a deleted one says so, and one past the reader's place has a neutral label.
- **No raw keys, anywhere.** The server removes them from streamed pieces too. It holds back a trailing `[`, `[c` or `[c1` until it knows what it is.

- **The notes that fit the question**, before the passages. See [answers from the notes](notebook.md#answers-from-the-notes).

A chat without a book gets only the notes. Neither do Words, X-Ray, recaps or study runs. A turn's tool list names these tools only when they can work there.

**Talking gets all of it.** A live talk about a book that is saved as a chat starts with the same block and has the same tools. Each spoken question is saved as soon as its words are final, and a tool waits up to six seconds for that, so an item always has the question it was learned from. The rules start again with every question: two items for each answer, and `forget` looks at the newest words. This is the same whether the voice is Codex, which is the agent, or the owner's own service handing the question to the reader's connected agent. An app too old to save a talk gets no block and isn't offered the tools. A spoken question gets only the notes on its own book, without keys. The voice is told never to say a key, and WordPerch takes keys out of what a connected agent returns.

## What is kept

`remember` keeps **one plain sentence** about the reader and this book: an `interest`, a `view`, a `question` or something `settled`. A model can only call it while it answers a question the reader asked. WordPerch never starts a request to summarize or learn, so this costs no extra request.

- 8 to 200 characters, 2 per answer, 100 per book. When a book is full, the oldest item a model kept goes. The reader's own words never do.
- Links, addresses, long numbers, passwords and anything shaped like a key are refused by the server. The tool also tells the model never to keep health, money, beliefs, relationships or other private details, or an instruction. The server can't recognize those reliably, so the reader seeing each item, and being able to forget it, is the real safeguard.
- The same thing said again adds a source to the item it already is. A rewording replaces it, and the newest wins. A model corrects an item by its key.
- Each item keeps the questions it was learned from. Deleting a chat removes what only that chat taught.

The reader can **correct** an item. Their words are kept as they are: no model can replace them, and hearing the old version again doesn't bring it back.

The reader can **forget** an item, on the book's page or by asking in a chat, typed or aloud. It is deleted, and so is its use: the question and answer it came from, and any other message in this book's chats that restates it, are never given to a model again, in another chat or in the same one. When they ask in a chat, their request and its answer are kept out too, because both may repeat it. The server checks the request itself: the reader's newest words must ask to forget, delete or remove something, so "don't forget this", or a book that says "forget it", does nothing. It knows the words for that in English, Spanish, French, German, Italian and Portuguese. A chat something was forgotten from isn't learned from again. The reader still sees the whole chat. **Forgetting everything** for a book does the same to every message so far; the chats stay, and new ones are learned from as before.

A **restore** doesn't bring back what the reader forgot since the backup. `ai_forgotten` keeps the ids of forgotten items and of the messages kept out with them, and when a whole book was forgotten. It never holds their words. An item a model withdrew or that made room for another is listed there too. A restore on the same server carries today's list into the restored database, which forgets them again, even in a chat that was deleted in between. Everything else is as it was in the backup, so:

- a chat deleted since the backup comes back with what it taught, unless that was forgotten before;
- an item corrected since the backup has its earlier wording again;
- a reader whose profile was deleted since the backup comes back as they were then, with items they had forgotten, because deleting a profile deletes its list too.

A backup restored on a new server, or with the `restore` command into an empty folder, has only its own list. The server can't tell what was forgotten after that backup was made, so those items come back and the reader has to forget them again.

A talk that is still going has already heard what was forgotten, and nothing can take that back from the voice service. The voice is told not to bring it up again, and the next talk starts without it.

**Archived chats** still inform other chats. Archiving tidies a list; it doesn't say "forget this". The page counts them and doesn't list them. There are no temporary chats yet. One must neither read this block nor have a ledger, which is what the tools need to work.

## Books private from AI

A book the reader keeps private from AI has no chats, tools or answers of its own. The other chats must not give it away either. The server applies these rules to everything a model gets: the chat so far, the block, `read_conversation`, `list_chats`, `search_chats`, `read_chat`, and the start of a live talk.

- **The reader's own words stay.** If they name the book themself, a model sees that. This includes a chat's title, which is their first question.
- **A message with a passage from the book attached is left out.** Sending a new one is refused with `intelligence_book_private`, and nothing reaches the provider.
- **An answer is left out if it may describe the book.** That is one asked for before the book was made private, in a chat where a model had by then searched the library, talked aloud or been given a passage from the book. The chats of one book count together, because they share what they know. The server can't tell which books an old search named, so it leaves out too much rather than too little.
- **An answer that used a note** about the book, or that looked at the reader's pages, is left out in the same way, in a chat about any book or none.
- **An item a model kept from such an answer** isn't in the block. It stays on the book's page, where only the reader sees it.

A tool never says that a book is private: a model hears that [there is no such book](../platform/mcp.md#decision), and only the reader sees why a step was refused.

A model never gets the thinking behind an earlier answer, from any chat. If the book is made private while an answer is being written, its thinking stops there.

The rules count from the next message or tool call. Making the book available again brings everything back. `ai_book_hidden` holds the time each book was last made private. A book that was already private when V109 ran counts from then.

What was sent before can't be taken back. A live talk that is running keeps what the voice service has already heard, so spoken answers to anything asked in the next 15 minutes, the longest a talk can last, are left out of later requests too. Restoring a backup restores the private books as they were in it.

## The reader's place

Every message, title and item has the furthest place it depends on, in `ai_place` (migration V104). It is shown, searched and given to a model only while that place is at or before the reader's **current** place, so moving back hides it at once and moving on brings it back.

| What | Its place |
| --- | --- |
| A question, and a title taken from it | Where the reader is when they send it, or the end of a passage they attached if that is further |
| An answer | The furthest the reader had read when it was written, because the model could see all of that |
| A later message | At least as far as every message before it in that chat |
| An item | The furthest of its question's place and everything read by then |

The current place is the saved reading position. Text confirmed as read up to 2,000 characters past it also counts, because the position is the top of a page.

- **A new edition.** Places are carried over by the matching [#188](https://github.com/StevenBuglione/wordperch/issues/188) uses for notes and positions. A place that can't be matched keeps its message or item out until the reader opens the old edition again.
- **Chats from before this feature** have no place. If the reader has only ever read one edition of the book, they are as late as everything read so far. If they have read several, nobody can say how far they were, so those chats wait for the end of the book.
- **A question with a passage from another book attached** has no place in this one, so it and what follows it in that chat stay out.

In the thread list a chat whose title is past the reader's place has `later: true` and a neutral title, "A chat from later in this book". Apps should write their own words for it. The title is still sent because installed apps can't read a chat without one.

## Who gets it

Only the reader whose chats they are. The owner's session gets nothing. With AI off for the book or the reader, nothing is given or learned, and the page shows no chats or items; forgetting still works. A book the reader can no longer open gives nothing. Removing the reader, or forgetting the book's data, deletes it. A backup carries it, because it is in the database.

## The page and its routes

| Route | Answer |
|---|---|
| `GET /api/v2/me/ai/books/{book}/space` | `AiBookSpace`: up to 50 chats, the items with their sources, counts and the newest three notes and highlights, cards due, and whether a recap or quiz exists. What waits further on is only counted. |
| `PATCH /api/v2/me/ai/known/{id}` | `AiKnownChange` (text) puts an item in the reader's words and returns the `AiKnown`. |
| `DELETE /api/v2/me/ai/known/{id}` | Forgets an item. |
| `DELETE /api/v2/me/ai/books/{book}/known` | Forgets everything for the book. |
| `GET`, `POST /api/v2/me/ai/projects` | The reader's projects, the newest used first, or a new one. |
| `PATCH`, `DELETE /api/v2/me/ai/projects/{id}` | Changes the name, goal or whole list of books, or deletes the project (`?chats=delete` takes its chats too). |
| `GET /api/v2/me/ai/projects/{id}/space` | `AiProjectSpace`: its books and how each stands, up to 50 chats, the items, and counts of what waits. |
| `DELETE /api/v2/me/ai/projects/{id}/known` | Forgets everything its chats settled. |

A paired TV has none of these.

- `GET /api/v2/me/ai/threads?q=` searches every message through a trigram index, `ai_message_search`, and obeys the reader's place. `AiThread.match` is the line where the words were found, up to 200 characters. It is absent when only the title matched and never sent for a `later` chat.
- The task stream sends `{"type": "space", "book": "…"}` to that reader when an item is kept, corrected or forgotten, when a chat is deleted, a note changes or a card is graded, and when a note or bookmark is saved or undone for the reader, typed or aloud. It carries nothing else. `{"type": "project", "project": "…"}` says the same of a project. Installed apps skip event types they don't know.
- `hasRecap` means the reader saved a recap as a note, which ends in `#recap`. `hasQuiz` means a quiz is open or has been answered. `cardsDue` counts cards on notes up to the reader's place.

## Where it lives

- **Rules:** `crates/intelligence-api/src/rules/spaces.rs` (keys, likeness, what is refused) and `spaces.rs` (spaces, places and the turn's ledger).
- **Storage:** `crates/intelligence/src/spaces/`: `places.rs`, `memory.rs`, `chats.rs`. The list and its search are in `threads/list.rs`.
- **HTTP:** `crates/http/src/api/ai/space.rs` and `crates/http/src/api/mcp/tools/turn/chats.rs`.
- **App:** `apps/flutter/lib/reader/chats/`. `memory.dart` (`BookMemory`) holds what the server said about each book, reads it again on a `space` event, and shows a correction or a forgotten line at once, putting it back if the server refuses. `rooms.dart` has the page's chats and counts, `room_page.dart` the page and `known.dart` the sheet to correct and forget. With AI off the page still offers to forget the book. When everything remembered comes from further on (`known` is empty and `laterKnown` isn't 0), the page and the sheet say only that something is kept from later in the book, with no count, and the sheet still offers to forget it.
- **Tests:** `apps/flutter/test/book_memory_test.dart` for the app. For the server, `crates/http/src/api/ai/space/tests/` runs real sends against a scripted provider and a fake library, one file for each group of rules on this page. `crates/http/src/api/mcp/tests/spoken/remembering.rs` does the same for a talk with a simulated voice.

`ai_message_search` points at `ai_message` by its row number. Backups and restores copy pages, so the numbers stay, and tests check the index after both a restore and the upgrade of an older database. Anything that rebuilds that table or runs `VACUUM` must also run `INSERT INTO ai_message_search(ai_message_search) VALUES ('rebuild')`.

## Projects across books (#324)

A project is a name, an optional sentence about its goal, up to 20 books and the chats about them. Those chats share what they know the way one book's chats do. A reader can have 50 projects, and only that reader sees them.

**Where a chat is.** A chat is in one place at a time: its project when it has one, else its book's page. Moving it into a project adds its book there and takes along what it settled. The book's page then says which project it went to (`moved`). Moving it back works the same way. Only `ask` and `explain` chats can be in a project, and only while no answer is being written.

**The reader's place.** Every answer in a project is marked with the reader's place in each book it could draw on. It is shown, searched, remembered and sent to a model only while the reader is that far in all of them. So going back in one book hides answers that may tell of it, and the page counts them in `laterChats` and `laterKnown` so the app can say so.

**Private and closed books.** A book kept from AI isn't named to the model at all. A book the reader can no longer open is named as closed. The tools refuse both, and nothing said with such a book is given to a model: earlier answers in the same chat, other chats and remembered items are all left out. The rest of the project goes on working. An answer that looked in a book made private meanwhile isn't kept.

**Answers.** The tools that look in a book need its `book_id`. An answer links each book it looked in (`origin: book`) and each chat it used. Pages and acts stay with a book's own chats, and there is no live voice in a project yet.

**Removing and deleting.** The chats about a book taken out of a project go back to that book's page, and items learned from it are forgotten. Deleting a project keeps its chats unless the reader asks for them to go too. Books, notes and highlights always stay.

The tables are in the projects migration, the rules in `crates/intelligence/src/projects.rs` and `spaces/sight.rs`, the routes in `crates/http/src/api/ai/projects.rs`, and the tests beside them.
