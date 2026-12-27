# Helpers: things people make themselves

**Decision record for [#422](https://github.com/StevenBuglione/wordperch/issues/422), under [#416](https://github.com/StevenBuglione/wordperch/issues/416). December 26, 2026. The first piece of [the building order](#building-order) is built: Sunday pick, A line for the morning and Nearly done, without an AI. [What is built](#what-is-built) says what that covers. The rest is designed, with the format proved by tests.**

A reader says what they want, sees it working with their own books, and keeps it. Nobody writes code. This record covers how
that works. [What plugins and helpers can do](plugin-next.md) covers the functions and permissions both share, and
[ten examples](creations-examples.md) writes ten of them out in full.

![Say it, see it, change a word](../../images/creations/making.jpg)

## Decision

| Question | Answer |
|---|---|
| What is one called? | A **helper**. The code says `creation`. |
| What is it? | Data in a closed format: when it runs, what it looks at, what it works out, and what it shows or does. Never code. |
| Who decides what it may do? | The server works it out from the parts. The AI that wrote it, and the file it came in, have no say. |
| How does a reader check it? | One sentence written by the server from the parts, never by the AI. |
| How is it changed? | Tap a word in that sentence, or say what should be different. |
| Does it need an AI? | No. The examples work without one. An AI is only needed to turn a reader's own words into a helper, or when the helper itself asks one. |
| What does it run on? | The automations' events and outbox, the plugins' pages and permissions, the chat's tools. No second one of anything. |

**The word.** *Helper* is short, warm, and says who works for whom. *Recipe* sounds like something to follow, and *ritual* fits
only the ones that run on time. In Spanish it is *ayudante*.

## The sentence

> Every **Sunday** at **4 pm** it picks **one** of **your books** you haven’t started, at most **3 hours** long, never the same
> one twice, and sends you a message.

This is the summary, the consent and the editor in one. Each bold word leads to the part it came from. Tapping it shows the
choices that part allows.

- **It comes from the parts.** An AI can't describe a helper as something it isn't, because it never writes the description.
- **It would pass for something a friend said.** The sentences of all fourteen starting examples are kept in
  [`said.en.txt`](../../../crates/creations/tests/made/said.en.txt) and
  [`said.es.txt`](../../../crates/creations/tests/made/said.es.txt). A change to any of them fails a test, so somebody reads it
  aloud again.
- **Each language has its own phrases.** The server first works out what there is to say, then a phrasebook for the language
  says it. Phrases are whole pieces with places for the words that change, and a language can put those in its own order.
  English says "at most 3 hours long", and Spanish says "de 3 horas como mucho". A phrase missing from a language doesn't
  compile. The Spanish still needs a native speaker's eye, like the rest of [the translation](../../contributing/translations.md).
- **A kept helper changes language with its reader.** When the app reports another language, the words that still match the
  shipped example become that language's, in the helper and in its older versions. What the reader changed stays.
- **Everything it does to anything is said.** Bookkeeping isn't: "never the same one twice" stands for the list behind it. The order
  things come in isn't said either, because the preview shows it. Nor is a button that does the same again: it's there to see.
- **What a person typed stays as typed**: names, labels and the question for an AI. The examples that come with WordPerch have
  translated names.

## The format

A helper is one JSON file of at most 32 KiB. [`crates/creations-api`](../../../crates/creations-api/src/format.rs) holds the
types and [`crates/creations`](../../../crates/creations/src) reads, checks, describes and runs them.

| Part | What it holds |
|---|---|
| `format`, `name`, `icon` | Version 1, a name of at most 40 letters, one of WordPerch's own icons. |
| `choices` | What a reader can turn: a book, shelf, collection, a collection of their own, weekday, number, length of time or connection. |
| `lists` | What it remembers, with typed fields. `once` names the fields that make a row the same row. |
| `rules` | **When** something happens, **look** at things, **work** something out, **then** do something. |
| `shows` | Where it appears, what it looks at there, and the parts to draw. |

The building blocks. Those marked † are designed and not in the proof.

| | Blocks |
|---|---|
| **When** | A time (every day or week). An event: a finished book, a completed chapter, a highlight, a note, a finished quiz, an added book, a looked-up word. A button, with or without something to type. † An action in a menu. |
| **Look at** | Books, highlights, notes, looked-up words, chapters, people, places, the words of a chapter, its own lists. † Series, authors, reading sessions, facts a plugin found, a plugin's own block. |
| **Work out** | Keep, keep those with or without a match elsewhere, first, pick by chance, group, count, compare, step along a row of numbers, ask an AI for rows. † Sort, add up, average, sort into piles or write a line with an AI. |
| **Do** | Put in a list, change a row, send a message, join copies of a book, put a book in a collection of the reader's own, send to a place the reader chose. † Take out of a list, add a note, change a book's details, an "otherwise". |
| **Show at** | Home, its own page, a book's page, a chapter's end, the TV's pause view. |
| **Draw** | Book, person, quote, row, card, covers, path, section, button, form. † The other new parts in [the pages section](plugin-next.md#pages). |

**What makes it safe is what it can't say.**

- A step uses only what came before it. There are no loops and no steps that start others.
- An unknown key, value or field is refused with its place, so nothing is quietly ignored.
- What it shows can't change anything or ask an AI. Looking at a page costs nothing.
- Text from a book, a note, a web page or an AI is only ever a **value**. A template such as `"Today: {row.title}"` is split when
  the file is read and never again, so a book called `{choice.shelf}` is just an odd title.
- A shelf, collection or place to send to comes only from a choice the reader made. Text can never name one.

Those rules are why words in a book, a note or a page can't widen what a helper does. They can still make it wrong: a passage
that says "the butler did it" can put the butler on the list. What it touches stays the same.

## From a sentence to a helper

1. **Say it.** By voice or typing, from the examples page, or from the plus menu in a chat.
2. **It's drafted** by the reader's own AI account through the chat it already has, with these tools:

   | Tool | What it does |
   |---|---|
   | `helper_blocks` | The blocks, fields and limits, with two examples. |
   | `try_helper` | Takes a draft. Answers with every problem and its place, or with the sentence and a trial's result. Saves nothing. |
   | `list_helpers`, `describe_helper` | The reader's own helpers, their sentences and last runs. |
   | `change_helper` | A changed draft of one of them. Saves nothing. |

   There is no tool that keeps, runs, pauses or removes one. Only a person's tap does, on a card in the chat or on the page.
   `try_helper` counts as something the reader asked for, by the rule in [the MCP record](mcp.md).
3. **It's checked** by the same strict reader as every other file. The AI gets the list of problems and may mend its draft three times.
   After that it says what it couldn't do and offers the nearest example.
4. **It asks at most one question**, and only for something without a sensible start, such as which book.
5. **It's shown working** with the reader's own books, under the sentence.
6. **Keep.** Exactly the version on screen is kept. The app sends the version's fingerprint, and the server refuses if anything
   differs.

**The preview is a real run with the last step held back.** The steps run on the reader's library, and what it would do is
collected and shown instead of done. A timed rule runs as if it were time now. An event rule uses the last one that really happened, and says
so. A preview never asks an AI by itself: it stops there, says how much it would read, and offers **Try it once**.

**Without an AI** the examples page is the way in. Twelve helpers are ready, each with working choices, and tapping words in the
sentence is all the editing most people need.

## Changing one by talking

Changing a helper needs three tools and no others. `helper_blocks` and `try_helper` are only for making a new one.

| Tool | Takes | Answers with |
|---|---|---|
| `list_helpers` | Nothing. | The reader's helpers: name, sentence, state and when it's next due. |
| `describe_helper` | One helper from that list. | Its sentences, every word that can change with the values it can have, and its last five runs. |
| `change_helper` | One helper and one to six words with their new values. | What it would say. **Saves nothing.** The reader gets a card. |

**When they're there.** In a typed chat and in a live conversation, for a reader who has a helper, while helpers are on. An app
that can't draw the card in a live conversation doesn't get them, and an answer that is only read aloud doesn't have them.

**What `change_helper` refuses**

| | |
|---|---|
| **Nobody asked** | The reader's own newest message has to ask for a change, or answer the question the AI just asked about one. Words from a book, a note or a web page never count, because they aren't in that message. |
| **Not looked at first** | The AI has to list or describe the helper in the same answer. |
| **More than a tap could do** | It can only turn words the sentence already lets a reader turn, to values it already allows. It can't rename a helper, write its messages, add a rule, or pause, run or remove it. |
| **The same thing again** | A change that leaves the helper as it was makes no card. |
| **Too many** | Three helpers in one answer. A second suggestion for the same helper replaces the first. |
| **A book kept private from AI** | A helper that uses one is only named. The AI doesn't hear what it does and can't suggest a change. A private book is left out of the last runs too. |

**The card** is drawn from what the server worked out, never from the AI's words. It holds the sentence now, the sentence with the
change, and the fingerprints of both. **Keep this change** sends the change with both fingerprints:

- When the helper isn't what it was on the card, nothing changes and the card says so.
- When the result wouldn't be exactly what the card showed, nothing changes.
- Sending it twice changes it once, and the version before stays under Changes.

An old chat shows what became of it: kept, changed since, or gone. A later answer hears only that a change was suggested and
its two sentences. The TV shows the card, and keeping it is done on the phone.

**In a live conversation** the card stands under the answer. It stays while the reader talks on, until they keep it, press
**Not now**, or a picture for a later question takes its place. A spoken yes changes nothing, because a yes can be misheard: the
AI is told so, and only a press on **Keep this change** sends the change. The card is then in the saved chat, at the end of that
answer, and can still be kept there. The voice itself has none of the tools. It hands the request to the agent, and what counts
as asking is what the reader said aloud, not the words the voice passed on. The messages are in
[Voice agents](voice-agents.md#a-suggested-change-on-the-screen).

**Next:** a look at how often a real AI gets it right, which needs the owner's yes.

## Keeping it

![Its page, changing it, a missing choice, removing it](../../images/creations/keeping.jpg)

| | |
|---|---|
| **Its page** | The newest result first, then the sentence, what came before, and three rows: on or off, show it on the TV, changes. |
| **Changing** | Tap a word, or talk. The changed words are marked, and the new result is shown before anything is kept. A change that needs a permission it didn't have says so and asks again. |
| **Changes** | Every run with the time, why it ran, what it did, and what it asked an AI. Every version of the helper too. |
| **Undo** | One run at a time. What a person changed since stays theirs. A message or something sent can't be called back, and the page says so. |
| **Something is missing** | When a collection is deleted or a plugin is turned off, the helper pauses and asks for that one word: "Which collection now?" It's shown there and in the list, and nothing runs until it's answered. |
| **Stops by itself** | After three failed runs in a row, with the reason in plain words. One that can’t be finished is tried again later and holds up nobody else’s. |
| **Removing** | Says what it forgets and that the books stay. **Pause it instead** is the main button. |

## Finding them

![Your helpers and the three ways there](../../images/creations/finding.jpg)

Nobody looks for a word they don't know, so there are three doors, each naming what a reader gets:

- **Home, once.** After the third finished book, a quiet card: "A short book every Sunday?" Closing it closes it for good.
- **A chat's plus menu**: "Helpers", next to "Talk about a book".
- **Settings**: "Helpers", next to Inbox.

The Helpers page starts with the reader's own, each with its newest result or the question it's waiting on. More to try follow.

## Asking an AI

A rule can ask once. The question goes through the gate every other request uses: the reader's own account and choice of model, their limits, a
receipt, and one queue in which chats and calls go first. The reader sets a limit for all their helpers together. It starts at 30
requests a month, and a helper that reaches it waits for the next month and says so.

**How an answer is checked.** Suspects is the hardest example, so its rules are the rules for all.

| Check | Who does it | What it catches |
|---|---|---|
| The answer has exactly the fields asked for, each short and plain. | The server | Extra text, instructions, missing parts. |
| The quote is in the text it was given, letter for letter. | The server | Invented quotes. |
| The quote carries the claim: "Do these words alone say this?" | The reader's AI, in a second, separate question with only the claim and the quote | Claims that go further than the words. |
| Every place that shows it shows its words beside it. | The server, before a helper is kept: one that leaves them out is refused | Whatever got through: the reader can see for themselves. |

A row that fails is dropped, and the run's history says how many were.

**How far this goes.** The first two checks are certain. The third isn't: one model judges another's reading, and it will
sometimes pass a claim that leans too far or drop a good one. No check knows whether a claim is *true* in the story, whether the
narrator lies, or whether someone important was left out. So a helper never states a claim without its words, never says a list is
complete, and says "asks your AI twice each time: once to find them, once to check" in its summary. A picture in an earlier draft of
this design had such a mistake: it said the pilot had left a sheet unsigned, while the words only said nobody had signed it.

**So the question costs two requests**, and both count against the limit. In a message or something sent, a claim has to bring its words
too. The proof checks that for pages only, so the first helper that needs it in a message brings the check.

## The reader's place

**One rule for every list: a row carries the furthest place, in each book, of everything it was made from. It's shown only to a reader
who has been that far.**

- It holds for counts and comparisons too. "4 suspects" would give away a fifth.
- What an AI made from a chapter carries that chapter's end, whatever the words say.
- Going back or starting over hides what comes later. It returns as they read on. When a row was changed later, they
  see the version from before.
- Helpers never see book text beyond [the confirmed reach](mcp.md), so there is nothing to hide that wasn't read once.

## Whose it is

- A helper belongs to one reader. Nobody else sees it, its lists or its history, and that includes the admin.
- **A shared TV** shows one only after its reader said yes to the TV for that helper. It starts off.
- **When someone else takes over the TV**, the rows of the one before leave with them, and what was still on its way is
  thrown away. A helper goes on working for its reader while the TV shows someone else's things.
- In the TV's pause view, a reader's helpers add **one** pill beside the ones that are there and never replace any. With two or
  more, the pill is called "Helpers".
- On the TV's Home a helper is a row like the others: the newest first, then its button, then the ones before.
- **An admin** can turn helpers off for everybody, and off for one person. They see how many there are, how often they run and
  what they cost the server. They don't see names, words or results.
- A reader's helpers are in their export, and go when the account goes.

![Suspects in the TV's pause view](../../images/creations/tv-pause.jpg)

![Sunday pick on the TV's Home](../../images/creations/tv-home.jpg)

## Limits

| Limit | Value | In the proof |
|---|---|---|
| File; name; a text; a template | 32 KiB; 40; 300; 2,000 letters | Yes |
| Choices, lists, fields in a list, rules, places it shows | 8, 5, 20, 8, 5 | Yes |
| Looks, works, deeds in a rule; parts in a place | 8, 16, 8; 40 | Yes |
| Rows kept in a list | 1,000 | Yes |
| Books or other things looked at; shown | 20,000; 200 | Yes |
| Questions in a rule; rows in an answer | 1 and its check; 20 | Yes |
| Helpers for a reader | 50 | No |
| Time for a run; for drawing a place | 5 seconds; 200 milliseconds | No |
| Runs of one helper | 100 a day, one at a time | No |
| Messages | One a day for each helper, three if the reader allows, none in quiet hours. Each has a switch to pause the helper. | No |
| Requests to an AI for all of a reader's helpers | 30 a month at first | No |

The last column is about the proof in `crates/creations`. The server now holds the limits marked No too, except the one for
an AI, which nothing asks yet.

A run is late when the server was off or the reader's library couldn't be reached. It still runs on the same day, and for an
hour after its time when that hour crosses midnight. After that it's written down as missed and the next time comes as usual. A week
away gives one missed run, never a pile. Times are in the reader's own time zone.

## What is stored

This is the design. `V150` and `V153` have the tables as built.

| Table | Holds | Kept |
|---|---|---|
| `helper` | Reader, name, on, paused or waiting and why, on the TV or not, current version. | Until removed. |
| `helper_version` | The file, its choices, its fingerprint, and whether talking, tapping or an example made it. | The last 20. |
| `helper_row` | A list's row, its places in books, and the run that wrote it. | At most 1,000 a list. |
| `helper_run` | When, why, what changed before and after, requests to an AI, rows dropped, and how it ended. | The last 100, or 90 days. |

Names are for the design; the migration picks the final ones. Lists can hold quotes, so they are treated like notes: in backups,
in exports, never in logs, and never in what an admin sees.

**Looked-up words** are a new record of what someone reads. Nothing is kept until the reader or a helper asks for it. It's
theirs alone, with its own switch and **Delete all**. Turning on Word cards says "From now on, the words you look up are kept."

## What becomes of automations

[Automations](automations.md) stay as they are, and helpers stand on them.

- **One event, two queues.** The same call that tells automations also tells helpers. `automation_delivery` can't hold a helper's
  events, because each of its rows belongs to an automation. So helpers have `helper_event`, with ids only and "only when someone
  listens" as there. `helper_waits` says who listens.
- **Two new kinds**: `word.looked-up`, and `schedule.fired`, which a timer writes once for each time that comes due.
- **Addresses become connections.** An automation's webhook or Readwise account is what a helper's `connection` choice offers.
  Nothing has to be entered twice.
- **One page.** Existing automations appear among the reader's helpers with a sentence of their own, such as "When you highlight
  something, it goes to Readwise". The old API stays.

## Sharing

[#423](https://github.com/StevenBuglione/wordperch/issues/423). A helper is saved as a file ending in `.helper`
(`application/vnd.wordperch.creation.v1+json`) or shown as a code to scan. The code carries the whole helper, compressed, when it fits in
about 2 KB. Otherwise only the file is offered, because nothing goes through a service of ours.

- **What goes along**: the format and nothing else. Choices go back to their start. Books, shelves, connections, lists and history
  stay behind. A name or a question for an AI can hold something personal, so the sharer sees every word that will be in it before
  it's saved.
- **Opening one** shows the sentence, a trial with their own books, and what it may do. Then it's the same **Keep**.
- **An admin** chooses whether readers may open shared ones, and can turn one off for everybody by its fingerprint.
- **Catalogs** are the [signed plugin catalogs](plugin-registry.md) with one more kind of entry. The store builds show no catalog, by
  [the store rules](store-compliance.md).
- `wordperch-plugin new --from my.helper` makes a plugin project that does the same, for someone who wants to go on in code.

## What is built

| | |
|---|---|
| **The seven helpers** | Sunday pick, A line for the morning, Nearly done, Read in order, More by writers I like, Keep what I finish and Reading diary, from the server's own files. A request names an example and the words chosen. It can't send a helper of its own yet. |
| **Where** | A phone, the iPad and the web, and rows on the TV's Home. On a wide window the pages open beside the list in Settings. |
| **The name** | Until the reader gives it one, it follows the words: "Saturday pick" after Sunday became Saturday, and "A line for the evening" after the hour moved to six. A name of the reader's own never changes. |
| **How long a book is** | A new book says how long it takes. A book being read says what is left, the same number as everywhere else on Home. |
| **The doors** | Settings, the plus menu in a chat, and the card on Home after the third finished book. All three go when an admin turns helpers off. Restoring a backup never turns them on again. |
| **The timer** | One look every 30 seconds, with one question to the database for every reader's helpers together. Each due day has a name of its own in the history, so a restart in the middle can't do it twice. |
| **Noticing** | A finished book and a new book reach the helpers that wait for one, at the timer's next look. The same thing is told once. When nothing comes of it, nothing is written in the history. A paused helper hears nothing, and nothing piles up for it. A hundred times a day is the most, so a big import can't flood anybody. |
| **What it would have found** | The preview of such a helper goes through the last twelve finished or new books and shows the first that would have led to something. |
| **A collection to choose** | Read in order needs one. The preview lists the reader's own collections under the sentence, and **Keep** comes once one is chosen. A smart shelf has no order of its own, so it isn't offered. |
| **A book put in a collection** | Keep what I finish puts each finished book in a collection. Only the reader's own are offered: one that somebody shares can be read from, never written to. The book goes in with the same write that records the run, and `helper_run_shelf` names only books that weren't there before. **Take it back** takes out those and nothing else. A collection that already holds 5,000 books stays as it is. It sends no message, so the run stands under Changes. |
| **A diary that writes itself** | Reading diary adds each finished book to one page in the reader's notes: the title, the day, and none, one or three of the lines they highlighted last. A book without a highlight gets its title and day. The newest is on top, below anything the reader wrote first, and a line opens its place in the book. |
| **One page, its own** | The server makes the page with the first entry and remembers it with the helper, so no request and no helper file can name another page. If the reader deletes it, or it's full, the helper pauses, says why, and starts a new page only when it's turned on again. |
| **Taking an entry back** | Removes that entry and nothing else. An entry the reader changed, or wrote under, stays, and they're told so. Forgetting a book takes its entry out too. |
| **A book finished twice** | Gets a second entry only when at least half of it was read since the last one, going by the places saved while turning pages and the words read in Focus. Marking it again adds nothing. Listening to an audiobook, reading pages on the TV and reading outside WordPerch leave no such trace, so a second time that way isn't noticed. |
| **The diary on a TV** | Is a page in the notes like any other, with no rule of its own: a TV paired with the reader shows it wherever it shows their other notes. The helper has nothing for the TV's Home, so its page has no switch for the TV. |
| **Changing one by talking** | In a chat or a live conversation, "Can my Sunday book come on Saturday?" gets a card with the helper's sentence now and with the change, and **Keep this change**. See [Changing one by talking](#changing-one-by-talking). No live AI has been asked yet: the tests use a stand-in. |
| **Books kept from AI** | May be in the diary, because nothing leaves the server. An AI that reads the page doesn't get their titles or lines. |
| **Sent elsewhere** | The reader's automations stand below their helpers, each as one sentence, with a word when it's paused or the last one didn't arrive. A tap opens the page under Settings that was there before. How they send hasn't changed. |
| **A helper that would ask an AI** | Can't yet: the server has no way for one to ask. A stored helper with such a question asks nothing, changes nothing and tells nobody. Its page and the list still open, it can be removed, and after three tries it stops and says why. |
| **Enough for today** | After a hundred runs a press is refused, and the reader is told it can be pressed again tomorrow. |
| **The clock** | The phone tells the server its time zone when helpers are opened or shown on Home. When clocks go forward over a helper's time it runs at the first minute that exists. When they go back it runs once. |
| **Messages** | Through the inbox and the push that is there, as the kind `helper`, with its own row under Notifications. The message can pause its helper, and then says so. An app from before helpers gets the same message as the kind it already knows. |
| **Books** | Title, writer, series, language, pages, words, minutes, state and progress. Highlights with their book. Everything else a helper could look at has no answer yet, so no example that needs it is offered. |

`crates/helpers-api` and `crates/helpers` keep them, and [`crates/http/src/api/helpers`](../../../crates/http/src/api/helpers)
brings the reader's library to them. `crates/creations` still knows neither a database nor a clock.

**Not yet:** making one by talking, a helper that asks an AI, other events, a book's page, a chapter's end, the TV's pause view, and sharing.

## What the proof shows

`crates/creations-api` and `crates/creations` are pure functions: no database, no routes, no migration.

- All fourteen examples are read, checked and described in both languages, and so are sentences after a word was changed.
- Seven of them run against made-up books: Sunday pick, Suspects, Word cards, Book club page, Books I have twice, Read in order, and More by
  writers I like. A year of books and The journey only show something, and that is drawn. A line for the
  morning, Nearly done and Waiting the longest are only read, checked and described.
- Every example runs twice, once with ordinary titles, writers, highlights, notes, passages, looked-up words and typed text, and once
  with orders written into all of them. It does exactly the same both times. On the server, a highlight written as an order comes back
  in A line for the morning and stands in the diary as the words it is. This has to be shown again when an AI writes drafts.
- Tests cover a title that looks like an instruction, a destination made of text, made-up fields and events, an AI's answer with extra
  fields or an invented quote, a claim its words don't carry, a page that would show a claim without its words, a chapter past the
  reader's place, going back and starting over, a missing choice, a shared TV without a yes, and undo after a person's own change.

It doesn't show how often an AI writes a valid draft, or how good the second check is. No live
AI was asked.

**Gaps the examples found:**

| Gap | What happens to it |
|---|---|
| `without` had no opposite, so "by the same author as one you've finished" couldn't be said. | Closed: `with`. |
| Looked-up words aren't kept anywhere. | A small record of their own, off until asked for. |
| There was no timer for a reader, only for a plugin. | Closed: helpers have one of their own, `helper_due`. `schedule.fired` can come from it when automations join. |
| The length of some books isn't known until the server has read them. | They're left out and counted: "12 books have no known length yet." A plugin can fill it in. |
| A date or a length in a message comes out bare: "about 120 minutes". | The value keeps its kind, and the app or the message writer says it in the reader's language. Before the first piece ships. |
| A helper can't add a note. | Closed for finished books: `write` adds an entry to the helper's own page. Any other note waits for a helper that needs one. |
| Nothing finds the places in a book today. People are found without an AI, places aren't. | Built with piece 4, and tried on real books before The journey is offered. |
| Places have an order in the story and no position on a map. | The journey is drawn as a path. A real map would need outside facts, and a plugin can offer that. |

## Building order

Each piece is something a reader can use by itself.

| # | What a reader gets | What it takes | Size |
|---|---|---|---|
| 1 | **Helpers without an AI**: Sunday pick, A line for the morning, Nearly done, and with them A year of books and Waiting the longest. The sentence with tappable words, preview, changes, undo, pause, remove. The page, the door on Home and in Settings, rows on Home for phone, web and TV. | Tables and one migration, the library behind the proof's `Library` trait, the timer, messages, the API, five screens. | Large |
| 2 | **Helpers that notice**: Read in order, More by writers I like. A helper can add a note, or a book to a collection. Automations join the page. | The outbox target, the collection choice, notes and collections with undo, a waiting helper's question. | Small |
| 3 | **Make your own by talking**, and change one by talking. | The five tools, the card in a chat, the plus menu. Needs a look at how often drafts are right, with the owner's yes for live requests. | Medium |
| 4 | **Suspects and The journey**: a book's page, a chapter's end, the TV's pause view. | Asking through the gate, the second check, the place rule in SQL, the one pill. A finder of place names for The journey, which can come later than Suspects. | Large |
| 5 | **Word cards and Book club page.** | The record of looked-up words, forms, connections. | Medium |
| 6 | **Books I have twice, and tidying with undo.** The first plugins that work with the whole library. | `books`, `reading`, `own-fields`, `changing`, `book-changes`. | Large |
| 7 | **Sharing** by file and code. | Files, codes, the admin's switches. Catalogs after that. | Medium |
| 8 | **Actions in the menus**, with long jobs: counting pages and words. | `actions`, `jobs`. | Large |
| 9 | **Richer pages for plugins.** | The new parts on every screen, `pages`, `page-news`. | Large |
| 10 | **Checking, splitting and joining books, and new formats.** | `book-files`, `book-making`, `file-reading`. | Large |
| 11 | **Sending** to a folder and a printable list. | `sending`, `destinations`, `folder-writing`. | Medium |

Sizes compare the pieces with each other. They aren't dates. 1 comes before all the others. 2, 3 and 7 need only 1. 4 and 5 need 2. 8 needs 6, and 10 and 11 need 8. 9 can come any time after 1.

## Alternatives considered

- **Let the AI write code** in a sandbox: rejected. A reader can't check it, the stores don't allow it, and what it may do
  can't be read from it.
- **Let the draft declare its permissions**: rejected. The one thing an AI could get wrong unnoticed is the thing consent
  rests on.
- **Let the AI write the summary**: rejected, for the same reason.
- **A page with boxes and arrows**: rejected. It's programming with a mouse, and hopeless on a phone or a TV.
- **A form for each kind of helper**: rejected as the main way. It's what tapping a word already gives, without the empty fields.
- **Glue English words together and translate them one by one**: tried first and rejected. The sentences were stiff in English
  and couldn't be said in Spanish at all.
- **A second event system for helpers**: rejected. The outbox already has order, retries and privacy right.
- **Trust the quote check alone**: rejected. A real quote can sit under a claim it doesn't support.
