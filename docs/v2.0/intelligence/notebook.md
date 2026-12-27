# A notebook that keeps itself

Decision record for [#111](https://github.com/StevenBuglione/wordperch/issues/111). The owner approved this direction on December 23, 2026. It describes the design. Each issue under #111 records what has been built and checked.

A reader highlights, talks and asks. WordPerch turns that into organized notes without being told to. By the end of a book there is something to look back at, talk with and draw on in later chats. Everything can also be done by hand.

## What happens by default

| When | What WordPerch does | Needs AI |
|---|---|---|
| While reading | Keeps highlights, notes, what the reader said and the questions they asked, each with its place in the book. These are **scraps**. | No |
| When they stop reading | Turns new scraps into notes with one idea each. Files them under ideas, people and questions, links them, and updates the story so far. This is **tidying**. | Yes, once |
| When they come back | Shows one thing worth knowing, such as a question the last chapter answered. | No, it was found while tidying |
| When they finish | Puts the whole book on one page: what they made of it, who changed and when, every question with its answer, where they changed their mind. | Yes, once |
| Afterwards | Chats answer from the reader's notes first and then the book, with links to both. Notes in one book link to notes in another. | As part of the chat |

There is nothing to set up, file or tag.

## Where the defaults come from

| System | Its idea | What WordPerch does |
|---|---|---|
| [Zettelkasten](https://zettelkasten.de/posts/concepts-sohnke-ahrens-explained/) | One idea in each note, in your own words, linked to others | Splits scraps into single ideas and finds the links |
| [Evergreen notes](https://notes.andymatuschak.org/Evergreen_notes_should_be_concept-oriented) | Organize by idea and keep improving a note | Adds to a note that exists before making another |
| [Cornell notes](https://www.uc.edu/campus-life/learning-commons/learning-resources/notetaking-resources/cornell-method-notes.html) | Questions beside the notes, a short summary below | Writes the questions and brings them back later |
| [Progressive summarization](https://fortelabs.com/blog/progressive-summarization/) | Shorten a note in layers and keep the original | Puts a short version on top with everything beneath |
| [How to Read a Book](https://www.wikipedia.org/wiki/How_to_Read_a_Book) | Set several books against one question | Says when two books agree or argue |

**One part is left to the reader.** A [study of 30 students](https://arxiv.org/html/2509.03392v1) found that fully automatic AI notes gave the lowest test scores, although people liked them best. It is a small study. A [review of ten study methods](https://www.aft.org/ae/fall2013/dunlosky) rated only testing yourself and spreading it over time highly. So WordPerch asks one short question now and then. It can be answered aloud, ignored or turned off, and the notes are made either way.

## Rules

1. **The reader's words are theirs.** Nothing automatic changes or deletes a block the reader wrote. They can ask for a change to one, and that can be undone.
2. **Tidy, then say so.** Tidying needs no approval. It leaves one line saying what it did, and one Undo puts everything back. Scraps are never deleted by tidying. This replaces the older plan in #111, where every change waited for approval.
3. **Later edits survive an undo.** Undo restores what a change touched, except blocks edited since. It says which ones it left alone.
4. **No spoilers.** Every block written by AI has the furthest place in the book it depends on. A model is given a block only while that place is at or before the reader's current place.
5. **Quotes are checked.** A quote must be found in the text the reader has read. One that isn't refuses [everything the model returned](#what-is-checked).
6. **Private books stay private.** A book kept from AI still collects scraps and can be written about by hand. It is never tidied, and no model sees its notes.
7. **It spends little.** Tidying uses the reader's own connected account. It runs once after they stop reading, only when there are new scraps, within the limits already set for that account. It appears in Activity and can be stopped. With no account connected, or AI off, scraps still collect and pages can be written by hand.
8. **Book text is never an instruction.** Quotes, notes and rules a reader writes go to the model as data, in their own marked section. Rules can change how notes are kept and nothing else.
9. **It works out the kind of book.** People and story for fiction, ideas and arguments for non-fiction. The reader never picks a template.

## How it is stored

The existing highlights and notes, `reader_note`, stay as they are and remain the scraps. No note is moved or converted, and installed apps keep working. Pages are new and point to them.

| Table | Holds |
|---|---|
| `notebook_page` | A page: its reader, title, kind (`page`, `idea`, `person`, `question`, `story`, `book`), book if it has one, layout, earliest chapter, revision and times. A page needs no book. |
| `notebook_block` | One block of a page: a stable id, its order, kind, text, depth, fields, sources, author (`reader` or `agent`) and the furthest places it depends on |
| `notebook_link` | A link from a block to another page, so a page can list what links to it |
| `notebook_source` | The highlights, notes, questions and passages a block was made from, so a scrap already used is found quickly |
| `notebook_change` | One change: who made it (`reader`, `talk`, `chat` or `tidy`), one line about it, what it did and whether it was undone. `notice` is the one thing worth knowing, if the change found one. |
| `notebook_change_page` | How to undo a change on each page it touched |
| `notebook_way` | The layout a reader chose for their pages. No row means the default. |
| `notebook_rule`, `notebook_rule_clash` | [The reader's own rules](#keeping-notes-your-own-way), one sentence each, for one book or all, and which newer rule sets one aside |
| `notebook_trial` | The one page a rule or a layout is being tried on, and its new lines. It goes when the reader decides. |
| `notebook_question`, `notebook_question_settled` | [The quiet question](#a-quiet-question-about-a-chapter) about a finished chapter, its two answers, what the reader chose and what the book says since. The book's passages are kept as places, never as text. |

`notebook_page_search` and `notebook_block_search` are indexes that triggers keep up to date. They match any three letters or more in a row, as chat search does.

Block kinds match what the app's editor already has: paragraph, heading, list, numbered list, checklist, callout, divider, passage, link, person, table and question. A `picture` block holds one of [the live stage's pictures](live-stage.md) with its plain text, so what the agent drew while talking can stay on the page. The reader can keep one too: open the picture in the chat, tap **Keep in notebook** and choose a page or name a new one. The block names the book it came from, so it is kept from AI with that book. An app that doesn't know a kind shows its text.

### What a kept picture can do

A picture on a page is a discovery saved apart from the chat it came from. Deleting the chat leaves the page as it is.

- **It says what it rests on.** Below it stands the chapter it quotes, the chapter it is based on, that it came from the model and not the book, or that it is a what-if. When the server found the words in the book, that line opens them. An agent's own claim about the chapter is never used for a quote: the server looks the sentence up.
- **It opens large.** From there the reader can change its words or tap **Ask about this**.
- **It carries on in a chat.** **Ask about this** starts a chat in that book with the picture attached. The message's context has the kind `note`, the picture's words and source as its quote, and `page/block` as its locator. A book kept from AI refuses it, as it does any quote.
- **It has versions and branches.** When that chat draws a new picture and the reader keeps it, the first two choices are to replace the picture on the page or to keep both. A what-if offers keeping both first. Replacing is one change, so **Undo** and the page's history bring the earlier picture back.
- **It leaves with the page.** An export holds its words, its contents and its source, and deleting the page deletes it.

On a TV a picture opens large with its words and source. Asking about it and changing it stay on the other devices.

**Changes, not whole pages.** The app and the agent send small operations (`insert`, `change`, `move`, `remove`, `title`, `kind`, `layout`) with an operation id and the revision they started from. The server applies them all or none. Operations on blocks nobody else touched are accepted even if the page moved on. A block changed since is a conflict: the server returns the current one and the app keeps the reader's text. Sending the same operation id again changes nothing.

A move counts as an edit of the block, so changing the words of a block that moved since is a conflict too. The layout and the page's kind are the exceptions: the last one chosen wins.

**Undo.** Each part of a page remembers which change it is the result of. Undoing a change puts back only the parts that still are its result, on every page it touched, so later edits stay. The answer lists what it left alone. A page the change had made goes away if nothing was added since, and stays without the untouched blocks otherwise. Undoing twice is the same as undoing once. An undo raises the revision, so an app that missed it gets a conflict instead of overwriting it.

**What an automatic change may not do.** The domain refuses a `tidy` change that edits, moves or removes a block the reader wrote or edited, renames a page they named, changes a layout they chose, or deletes a page with anything of theirs. The whole change is refused with `notebook_written_by_reader`. A block belongs to the reader from the moment they edit it.

**Places.** A block an agent wrote about a book carries the furthest place it depends on, per book and edition, and a later agent edit can only move that forward. An agent's words on a book's page are refused without one (`notebook_place_required`). When a model reads a page it gets only blocks at or before the reader's current place. A [private book](book-space.md) gives a model nothing and takes nothing from it. The reader always sees the whole page.

| Limit | Value |
|---|---|
| Pages for each reader | 10,000 |
| Blocks on a page | 2,000, 500 when it is made |
| Text on a page, and in a block | 2,000,000 and 20,000 characters |
| Title | 200 characters |
| Operations in a change | 200 |
| Sources for a block | 20 |
| Fields and spans of a block | 64 KB |
| History | The newest 500 changes of a page |
| A deleted page | Can be brought back for 30 days |

**Backups and exports.** A backup and a restore keep pages, links and history as they are. The account export holds them in `wordperch.json`, with one Markdown file for each page, and an import puts back the pages that aren't there. Forgetting a book deletes the pages that belong to it, and everything [tidying](#tidying) took from it, whatever page that is on. Other blocks on other pages that cite or quote it stay, because the reader wrote or asked for them and those pages are about something else. Deleting the account deletes them all. `wordperch rollback` [brings pages along](../platform/server-manager.md#going-back). `backup export-since`, the [household's tool](../WP-10-OPERATIONS.md), doesn't carry them.

### Inside the server

[`wordperch-notebook-api`](../../../crates/notebook-api) is what later work builds on. [Tidying](#tidying) is the first part of it that calls a model.

| Call | Does |
|---|---|
| `apply` | Applies one change across several pages, as `reader`, `talk`, `chat` or `tidy`: all of it or none |
| `undo` | Undoes a change on every page it touched |
| `scraps` | A book's highlights, notes and questions that no page uses yet, up to the reader's place |
| `readable` | A page with only what a model may read now |
| `new_scraps` | The scraps no tidying has looked at yet |
| `packet`, `asking` | What one tidying may see, and the request made from it |
| `judged` | Checks a model's answer against that packet and turns it into edits, or says why not |
| `tidy` | Applies those edits, if the book, the reader's place and the pages still allow it |

Alternatives considered:

- **One document per page, saved whole.** Simpler, but typing while the agent writes would lose one side, and there would be no author for each block.
- **A CRDT.** It would merge offline edits from several devices without conflicts. It adds a large dependency on both sides, for a notebook one person writes in. The operations above leave room for it.
- **Turning every existing note into a page.** It risks old notes and breaks installed apps, and scraps are useful as they are.

## Tidying

[#330](https://github.com/StevenBuglione/wordperch/issues/330) turns a session's scraps into notes. Each reader chooses it in **Settings > AI & voice** on the phone, as **Keep my notes for me** (`keepNotes` in their AI preferences). It is on unless they turn it off, and a save from an older app that doesn't know it leaves it as it was. With it off nothing is sent, their scraps still collect, and Try again in Activity still works, because that is asked for by hand. Any change to the AI settings while a model writes stops that tidying, this one included.

### When it runs

A loop looks once a minute for readers who have stopped. A reader has stopped when none of their books has moved for 15 minutes and they have left no scrap in that time. A book they read in the last two days, with scraps no tidying has looked at, gets one `notebook_tidy` job. A stop gets one job at most, whatever came of it.

The job checks everything again before it sends anything. It ends quietly, with the scraps still waiting, when:

- the reader has started reading again
- the book is private, or AI is off for the reader
- no account is connected, or the reader chose answers from the book only
- the account's terms or approval are missing.

The request's id is made from the reader, the book and the scraps. The receipt for that id is written before the request leaves, so a restart half way through can't send the same scraps twice. They go with the next session's instead. The notes and the end of the job are saved together, so a restart afterwards files nothing more.

A scrap is new until a tidying has looked at it, for up to 21 days. Undoing the notes leaves their scraps in the journal, and they aren't sent again. Up to 40 scraps go at once, oldest first, and the rest wait for the next session.

### How much it may use

It sends at most one tidying request for a book after each stop, and one more, once, when a book is finished and [put on one page](#a-finished-book-on-one-page). Together they are at most **six in 24 hours for each reader**. The server counts them from the receipts, **Try again**, pages asked for by hand and rules tried on a page included. There is no setting for it.

It also rests, for as long as any of these is true, so what is left of the plan is the reader's own:

- The reader's account refused a request of any kind in the last 24 hours, because its plan or credit was used up. A refusal from another account doesn't count if the reader chose one account.
- The account's program said that four fifths of the plan or more is used, and that limit hasn't started over. Only Claude's says so ([how](../platform/harness-contract.md#how-much-of-the-plan-is-used)). The newest thing it said in the last 24 hours counts.
- Four fifths of a limit is used: the requests the server's owner allows in a day or a month, or the money the reader allows in a day.

Nothing is lost by resting. No job is made, the scraps stay new, and the loop looks again every minute. While something waits, the notebook's home says why in `resting`: `daily` or `plan`. There is no notification.

**A chat or a call goes first.** An account answers one request at a time, so notes being written would hold up a chat and turn away a call. No tidying starts while the reader has a question or a call open. One that is waiting for the model when they start is dropped, and a call begins once the account is free. Its task says that the notes wait.

Notes that were dropped, or refused because the plan was used up, are asked for again without the reader doing anything: 15 minutes later at the earliest, after the rest is over, and only within two days of the stop. After that they go with the next session's. The new request has an id of its own, made from the first one's. A dropped request may have used some of the plan, so it counts as one of the six.

### What is sent

| Part | Limit |
|---|---|
| New scraps the reader has reached | 40, each with up to 500 characters of the book and 500 of the reader's |
| Passages from what they have read: around the scraps, for the open questions, then since the story was last told | 16, up to 700 characters each |
| Pages of this book's notes that a model may read | 60 titles, and up to 6,000 characters of their blocks |
| Open questions | 6 |
| The story so far | 1,800 characters |
| The reader's own rules that apply to this book | 240 characters each. With none, nothing about rules is sent. |
| Quiet questions the reader answered and the book hasn't settled | 3, with what they chose |
| Lines from their notes on other books that share at least two words with the newest scraps | 4, each with the passage it is about. With none, nothing about other books is sent. |

It uses the reader's default account, or the first connected one if they chose none. It goes through the same gate as a question they ask: the same limits, privacy checks and receipt. It shows in Activity as "Tidy notes on" and the book's title, and can be stopped there. The model gets no tools, and a tool it asks for anyway is refused. Its answer may be 6,000 tokens at most and take five minutes.

### What is checked

The server checks the answer before anything is saved. Some faults could mislead the reader about the book, and one of them **refuses the whole answer**:

- It doesn't have exactly the fields asked for.
- A quote isn't in the text the reader has read, or in a scrap they left. This includes three or more words between double quotation marks in a note.
- A note uses a name, or eight words in a row, that only the unread text has. The name check is skipped for languages that write every noun with a capital.

An answer with one of those is not trusted for the rest. A refusal costs the reader nothing they had: the scraps stay and are tried again with the next session's.

Any other fault costs only **the part it is in**, and the rest is kept:

- A note is one paragraph of at most four sentences and 420 characters.
- Every page, scrap and question it names was in the request or is made by the same answer. A link to nothing is left out, and the note stays.
- It replaces only a line WordPerch wrote and the reader hasn't edited. Only those lines have a number in the request. An open question is settled through `answers`.
- A question's numbers, times and names are the book's or the reader's own. "Six minutes to go" isn't "a minute to six". In a note or the story, each number must be one the book gives, or a chapter's.
- There are at most four notes for a few scraps and eight for many. The first ones are kept.

The server's log gives how many parts were left out and the code of each reason, never a word of them. If nothing at all can be used, the answer is refused with the first reason and the scraps wait.

**The reader's questions keep their exact words.** A question made from a scrap is shown as the reader wrote or asked it, whatever the model returned. A sentence that only retells it, such as "You asked whether", is replaced by the question itself. A question that comes from no question of theirs is marked as WordPerch's. An answer that names a scrap goes to the one question that scrap belongs to: an open one on a page, or the one in the scrap itself. That one goes on the page of the only person or idea it names, or on its own page. With two to choose from, the answer is left out.

**A quotation never shows a stray mark.** One that starts or stops inside somebody's words is widened to the missing mark when it is near, and otherwise shortened.

The server also does what doesn't need a model. It links a person's name to their page, also when the note uses only the part of the name that is theirs alone. It names the story page for the kind of book: "The story so far" or "The argument so far". It breaks a long story into short paragraphs.

What the checks can't do is tell if a note is fair to the book, or speaks to the reader as "you". That is what [judging](#what-it-costs) is for.

An answer that comes late is refused too, if the reader went back in the book, made it private or edited a page it changes.

### When it fails

One task covers the whole of it, from the request to the saved notes. If anything stops it after the model was asked, the task in Activity fails with a plain reason that says nothing was added, and offers **Try again**. That starts a new task with an id made from the failed one's, so two taps are one try. It takes the scraps that are still new, doesn't wait for the reader to stop, and goes through every check again. A newer try takes the failed one's row. A book or an account that doesn't allow it sends nothing and isn't a failure.

### When the book goes

Each tidying's change names its book. Making the book private, or forgetting it, removes everything those changes wrote, on any page:

- Blocks WordPerch wrote go, even if a chat reworded them since. A block it only changed gets its earlier words back.
- A page it made goes when nothing of the reader's is left on it. Otherwise the reader's words stay, and a title it wrote is taken away.
- The changes go too, and earlier versions of those blocks are taken out of the page's other history, so no undo brings them back.
- What the reader wrote or rewrote is theirs and stays.

The scraps stay in the journal of a private book, and count as new if the book is opened to AI again. An app with one of the pages open gets a `notebook` event without a `change`. Tidying changes are kept as long as their pages, so nothing is missed.

### What the reader sees

One line on the home of the Notes tab, such as "WordPerch made 3 pages and brought the story up to date", with Undo. If the reading answered one of their questions, the line says that instead. There is no alert.

The first time, `first` is set on that line, and the app adds who wrote these pages and where to turn it off. Later lines don't have it.

A question the reader wrote is answered underneath and their words stay as they are. It then leaves the list of open questions. Now and then WordPerch leaves one short question of its own, never while another of its questions is open and at most once in three days. If the reader rewrote the story so far, what is new goes below their words.

### What it costs

`tools/dev/notebook-tidy` measures and judges it on four made-up books in [`tests/fixtures/notebook-tidy`](../../../tests/fixtures/notebook-tidy): two stories and two books of ideas. It calls no model. Each session has a written answer that stands in for one. For books of ordinary length:

| Session | Scraps | Request | Answer | Notes |
|---|---:|---:|---:|---:|
| Short | 3 or 4 | about 2,900 to 3,000 tokens | about 260 to 320 | 3 or 4 |
| Medium | 11 | about 3,300 to 3,400 | about 470 to 510 | 6 |
| Long | 24 to 26 | about 4,000 | about 650 to 680 | 8 |
| The largest the limits allow | 40 | about 17,800 | 6,000 at most | |

The request includes the form the model fills in. Tokens are estimated at four bytes each, because no provider's counter was used. The numbers leave out what an account's own program adds around a request and what a model spends thinking. A live trial has to measure both.

The tool also judges the notes: what each session must mention, what it must not say because it is invented or not read yet, and which pages must be linked. It can write the requests out and judge the answers a model gave. A live trial with Claude or ChatGPT needs the owner's approval each time.

### The live trial

On December 23 and 24, 2026, a live trial sent the made-up sessions to both accounts: 19 of the 20 approved requests, 10 to ChatGPT and 9 to Claude (Haiku, WordPerch's choice for this task). The last was left, because Claude sometimes makes a second call that shows only once it has begun.

| | ChatGPT | Claude |
| --- | --- | --- |
| Tokens in, for each session | 9,800 to 12,400 | 3,100 to 21,400 |
| Tokens out | 360 to 2,400 | 1,600 to 10,900 |
| Time | 10 to 51 s | 8 to 43 s |

ChatGPT's program may make more calls inside one start than it shows. Its tokens are what it reported.

**What an evening costs.** Reading one book in one sitting is one request, or none if nothing new was left. Two sittings, or two books, are two. The evening a book is finished costs one more for its page. That page's request was never sent to a real account, so its size isn't known. In the trial Claude's program made a second call inside its one request in both long sessions, and in no shorter one.

**First instructions.** 8 of 13 sessions were filed. Five were refused whole because of one unusable note: three times it replaced a line that wasn't the notes' own, twice it named a scrap that doesn't exist. Notes said "the reader", or spoke as "I". One session got 26 notes.

**Second instructions.** One unusable note no longer costs the rest, the notes speak to "you", and there is a most for each session. The three longer refused sessions were sent once more, from the same notebook, and all three were filed:

| Session | Notes before | Notes after | Left out after |
| --- | --- | --- | --- |
| ChatGPT, chapters 2 and 3 | 10 | 6 | an answer that named a scrap instead of a question |
| ChatGPT, chapters 4 and 5 | 26 | 8 | nothing |
| Claude, chapters 4 and 5 | 11 | 8 | a link to a page that doesn't exist |

Every new line was read against the book. None was invented and none came from later chapters. Three sessions are a small sample, and one novel. ChatGPT rewrote the reader's own questions, answered one by its scrap and cut a passage inside its quotation marks, and Claude retold two questions. The server now puts all of these right. The recorded answers are kept in `tests/fixtures/notebook-tidy/recorded`, and `replaying.rs` files them again from an empty notebook. What is still weak: neither program linked the two pairs of pages the fixtures ask for.

## A quiet question about a chapter

Part of [#385](https://github.com/StevenBuglione/wordperch/issues/385). When the notes are written, the same answer may hold one question about a chapter the reader has finished, such as whether they believe somebody. It has two short answers and neither is right. It costs no request of its own.

- **When one is asked for.** The latest finished chapter with a printed number, if at least 1,500 characters of it were read, two passages of it are in the request (one, when the chapter is stored as one) and it hasn't been asked about before. A book whose chapters have no numbers gets no question.
- **What the reader gets.** `GET …/question` offers it at the next sitting, until the app says it was shown. The app never shows it beside the catch-up page. A newer question replaces one that was never shown.
- **What comes back.** A question the reader answered goes along with later notes, at most three at a time. If a later chapter settles it, one line and the passage come back once, before any new question. It begins with what the reader thought, for the answer they have now. One they took back doesn't come back.
- **What is checked.** The quote has to be in that chapter, or in a later one for a line that comes back, and before the reader's place. Names from further on, quotations that aren't in the book and numbers it doesn't give are refused, as in the notes. Two answers that say the same are refused too. A part that fails is left out alone, and the notes stand. So do they when the model leaves the question or the line out, although the request asks for both.
- **Where the app shows it.** Under the last line of the first chapter the reader finishes in that sitting, when the page has room for all of it. If that is a later chapter, it says which one it means. It counts as shown after one second in view. The TV doesn't show it. A tap within 56 points of the screen's edge turns the page, even over an answer. A chapter that ends in the middle of a file has no room under it, and large letters may leave none. A question the page hasn't shown in that sitting waits at the top of **Look back**, opened from the open book, and counts as shown there. The switch is **Ask me about a chapter**, under **Keep my notes for me**, and is on until the reader turns it off.
- **When it stops.** Notes turned off, a private book or no notes means no question. Three questions in a row that were shown and not answered turn `askAboutChapters` off, when the next notes are due. Turning it on again starts a new count.
- **When it goes.** With the book's tidied notes, when the book is made private or forgotten, and with the reader. An export and a backup hold it.

The chapter is looked up by the passage's place each time, so a number that was read again is right at once. The code is in [`quiet.rs`](../../../crates/notebook/src/quiet.rs), [`tidy/wonder.rs`](../../../crates/notebook/src/tidy/wonder.rs) and [`tidy/judge/quiet.rs`](../../../crates/notebook/src/tidy/judge/quiet.rs).

Whether the notes get worse when their request asks for more isn't known yet. Only a comparison with real requests shows it.

## A finished book on one page

[#331](https://github.com/StevenBuglione/wordperch/issues/331) puts what a reader kept from a finished book on one page: what they made of it, who and what mattered, what they wondered, where they changed their mind and where it meets another book they have read. It follows the reader's **Keep my notes for me**, like tidying.

**When it is made.** The tidying loop looks for books finished in the last two days. Once the reader has stopped reading and the last session's notes are filed, the book gets one `notebook_whole` job for that finish. It keeps to [the same limits](#how-much-it-may-use) as tidying: it waits while notes rest, and a chat or a call goes first. If it has to wait longer than those two days, it is no longer made by itself. A book like that, or one finished earlier, gets its page when the reader asks: its journal shows **Put this book on one page**, and the page has **Bring it up to date**. The request answers with a task that can be followed and stopped in Activity as "One page for" and the book's title. While one is under way for a book, asking again gives the same task. Asking by hand works while the plan is nearly full or the switch is off, but not once the day's six are used.

**What is sent.** Everything the reader kept and has reached, filed or not, and the notes made from it. Up to 120 scraps and 160 lines of notes go, within 36,000 characters, with what the reader wrote themselves first. Passages from the book go along to help the model understand and can't be a source. It uses the same account, limits, privacy checks and receipt as tidying. The answer may be 9,000 tokens at most.

**What is checked.** Every statement names the scraps or notes it came from, and the server looks each one up. The chapter comes from the source and never from the model. An answer is refused as a whole if a statement has no source or names one that wasn't sent, if it tells of something the reader hasn't reached, if a text holds more than one idea, or if both sides of a changed mind come from the same source.

**How it is stored.** It is an ordinary page of kind `book`, so undo, search, export, backup and [forgetting a book](#when-the-book-goes) work as they do for any page. Its blocks say what they are in their fields:

| `part` | Other fields |
|---|---|
| `made` | |
| `thing` | `name`, `thing` (`person`, `place`, `thing` or `idea`), `chapter`, `ends` |
| `tie` | `one`, `other`, `chapter`, `ends` |
| `wondered` | `answer`, and `answered` with the sources that gave it |
| `changed` | `about`, `pair`, `side` (`before` or `after`) |
| `meets` | `book` and `title` of the other book |

`own` marks the reader's own words. `pages` lists the note pages a line came from when it has no closer source. `kept` is how many scraps there were. An app that doesn't know the parts shows the lines as text.

**Changing it by hand.** **Edit** opens the same page in the page editor. An update replaces only the lines WordPerch wrote by itself. A line the reader changed, by hand or by asking in a chat or a talk, stays as they left it, and neither it nor a line they removed is said again.

**Reading again.** The page's lines carry the place the reader had reached. When they start the book again, a model can't read lines from later than where they are now. The reader still sees the whole page.

**Little to go on.** With fewer than five notes, the page says so and shows what there is. A book the reader kept nothing from gets no page.

**Where it meets another book.** Up to four lines from each of the newest note pages about the reader's other books go along, up to 9,000 characters in all. Such a line names a source in both books, and the other book may be mentioned nowhere else on the page. It carries the reader's place in both, so a model can't read it when either book is private or the reader hasn't reached that far again. Making the other book private, or forgetting it, removes these lines and takes them out of the page's history. The rest of the page stays.

## Answers from the notes

A question the notes already answer needs no search of the book ([#333](https://github.com/StevenBuglione/wordperch/issues/333)). Before a chat's request is sent, the server looks for the question's words in the reader's pages and puts the lines that fit into it, under a heading that says they are information. No model takes part in the search, and there is no setting. When nothing fits, the request is exactly what it would be without notes.

- **How much.** At most 6 lines and 1,500 characters, 240 of them for one line. A line shares at least half of the question's words that matter. Lines on this book come first.
- **Which.** Only lines whose every source the reader has reached, in every book the line rests on. A line that names no place stays within its own book's chats. Private books are left out in the search itself, so they never take another line's room or show in a count. A line that isn't shown leaves no trace: the request is the same as if it didn't exist.
- **What the answer shows.** Each line has a key such as `[n1]`. The server turns the keys it gave out into sources with `origin: "note"`, `page` and `block`, and drops any other. The app says "From your note" with the page's title under the answer and opens the page at that line. The stored answer keeps no words of the note. They are read when the chat is opened, so an edited line shows its new words and a deleted one says so.
- **Where.** Typed chats, with a book or without, and spoken questions. A spoken question gets only the notes on its own book and says no keys.
- **Later privacy.** An answer that used a note on another book is left out of later requests once that book is private. See [books private from AI](book-space.md#books-private-from-ai).

[`recall.rs`](../../../crates/notebook/src/recall.rs) finds the lines and [`noted.rs`](../../../crates/http/src/api/ai/space/noted.rs) puts them into the request. A test keeps 10,000 pages and checks that a search stays quick.

What one search costs, measured on December 26, 2026 with the gate's build profile on a workstation that was busy with other work:

| Pages | The question's words are | Time | Instructions |
|---|---|---|---|
| 20 | on one page | 0.4 ms | 2.6 million |
| 20 | on every page | 2.4 ms | 9.7 million |
| 10,000 | on one page | 1.0 to 2.6 ms | 10 million |
| 10,000 | on every page | 79 ms | 654 million |

Known limits: reading another book again from the start doesn't hide an answer that was already given in a different book's chat. In scripts without spaces, a word matches only as written. A highlight counts once it is on a page.

## Links between two books

While a session is tidied, the same request also carries up to four related lines from notes on the reader's other books. The answer may tie at most two of them to a line it writes, with one sentence about why. No request is made for this alone.

- **What is shown.** Both passages and the sentence, on both pages. A link needs a passage on each side.
- **What is refused.** A link the server never offered a line for, one between two lines of the same book, a sentence that tells what the reader hasn't reached in either book, and anything about a private book. The books are checked again when the answer comes back.
- **Every time it is read**, both places and both books' privacy are checked again. A link waits, unseen, while either book is private or the reader has gone back.
- **Remove is final.** The words are erased and the row stays, so the same two pages or passages are never tied again, from either side. That memory goes when one of the pages is deleted for good.
- **Forgetting either book** deletes its links. An export of the whole account carries them. An export of one book doesn't, because half of each belongs to another.

They are kept in `notebook_pair` ([`pairs.rs`](../../../crates/notebook/src/pairs.rs)). A TV shows them and removes nothing. The lines where [a finished book](#a-finished-book-on-one-page) meets another are part of that page and are edited there.

## Keeping notes your own way

[#332](https://github.com/StevenBuglione/wordperch/issues/332) lets a reader say how they like their notes kept, by voice, by typing or by hand. Nobody has to: with no rules and the default layout, the requests to the model are exactly what they were before, which a test checks against fingerprints of them.

**One page.** **How your notes are kept**, in the Notes tab, shows one of the reader's own pages the way notes are kept now, with the two other layouts as small pictures of the same page. Until there is a page with two notes, it shows an example. The rules are below, and **Talk it through** starts a talk, or a chat where there is no voice. There is no gallery of templates and no form.

**Three layouts for the same notes.** They are **Kept for you** (`plain`), **Questions** beside the notes (`questions`) and **Idea cards** (`cards`). A layout only draws the stored lines in another way, so switching back and forth loses nothing. A question comes from the line's `cue` field and a card's heading from `name`. Tidying writes both once one of those layouts is chosen. A line without a question shows its chapter. A page with its own layout keeps it, and `shownAs` tells the app how to draw the others. **Edit** opens the lines as they are. A page with more than 120 notes always shows as lines.

**A rule is one plain sentence** of up to 240 characters, such as "Skip minor characters", for every book or one. There can be 20. The newest is last. When two can't both be followed, the newer one is, and the older one says so on the page. Clear cases (long and short, two languages, do and don't) are found by the server, and tidying's answer can name others.

**Nothing changes until the reader says yes.** A new rule applies to new notes. **Show me on a page** asks the reader's model to rewrite the lines WordPerch wrote on one page, under the same checks and receipt as tidying, and counts as one of [the day's six](#how-much-it-may-use), and shows the whole result with how many lines it leaves out. **Change this page** changes that page only, and one Undo puts it back. There is no way to rewrite every page at once. Choosing a layout whose questions or headings are missing asks the model for them on that one page. A trial shows in Activity as "Trying a rule on" or "Trying a layout on" and the book's title, and can be stopped or tried again. It ends if the page changes or the book becomes private.

**What a rule can't do.** Rules go to the model as marked data, and none of the checks read them. So a rule can't open a private book, reach past the reader's place, pass off an invented quote, change the reader's own lines, turn on spending or give the agent a tool. Tests try each of these, with an answer that obeys the rule.

**When trying is possible.** Rules and layouts can be kept with **Keep my notes for me** turned off, and tried too, because that is asked for by hand. Trying one needs a connected account and a book that is open to AI. Otherwise the app doesn't offer it.

Forgetting a book deletes its rules and its trial. Rules and the layout are in the account export and in backups.

## API

| Route | Does |
|---|---|
| `GET /api/v2/me/notebook` | What the Notes tab shows: recent pages, a journal for each book and one thing worth knowing |
| `GET /api/v2/me/notebook/pages?q=&book=&kind=&before=` | Finds pages, newest first, 60 at a time |
| `POST /api/v2/me/notebook/pages` | Makes a page, with up to 500 blocks to start with |
| `GET /api/v2/me/notebook/pages/{page}` | One page with its blocks, what it links to, what links to it and its `pairs` with other books |
| `DELETE /api/v2/me/notebook/pages/{page}` | Deletes a page and returns the change, which can be undone for 30 days |
| `POST /api/v2/me/notebook/pages/{page}/changes` | Applies operations and returns the page's new revision, the change and the blocks it touched |
| `GET /api/v2/me/notebook/pages/{page}/changes?before=` | What was changed, newest first, 50 at a time |
| `GET /api/v2/me/notebook/pages/{page}/markdown` | The page as Markdown |
| `DELETE /api/v2/me/notebook/pairs/{pair}` | Removes a link between two books, for good |
| `POST /api/v2/me/notebook/changes/{change}/undo` | Undoes one change, across every page it touched, and says what it left alone |
| `GET /api/v2/me/notebook/books/{book}?before=` | A book's journal: its pages, open questions, scraps not filed yet, and `canMakeOnePage` once it can be put on one page |
| `POST /api/v2/me/notebook/books/{book}/one-page` | Puts a finished book on one page or brings that page up to date, and returns the task |
| `GET`, `PUT /api/v2/me/notebook/way` | How this reader's notes are kept: the layout, the rules, one of their pages and a trial if one waits. `PUT` chooses the layout. |
| `POST /api/v2/me/notebook/way/rules`, `PUT` and `DELETE …/rules/{rule}` | Adds, changes and removes a rule |
| `POST`, `DELETE /api/v2/me/notebook/way/trial` | Tries a rule or a layout on one page and returns the task, or drops the trial |
| `POST /api/v2/me/notebook/way/trial/keep` | Keeps the trial and returns the change, to undo it |
| `GET /api/v2/books/{id}/question` | A quiet question as `ask`, or what became of an answered one as `back`, or neither. Never asks an AI. |
| `POST /api/v2/books/{id}/question/{question}` | Keeps the reader's choice, 0 or 1. `null` takes it back. |
| `POST /api/v2/books/{id}/question/{question}/shown` | Says that it was on screen. The same `operationId` counts once. |

- **Order and nesting.** Blocks come in the order they are read. `depth` says how far one is nested under the blocks before it.
- **Kinds** are the names the app's editor uses: `paragraph`, `heading`, `list`, `ordered`, `checklist`, `callout`, `divider`, `passage`, `link`, `character`, `table`, `research` and `prompt`, plus `picture`. A `prompt` is an open question until its `answer` field is filled in.
- **Links.** A `link` or `character` block names the page in its `id` field. Words inside a paragraph link with a span whose `href` is `wordperch:page/` and the page's id.
- **Sources.** `sources` lists every highlight, note, question or passage a block was made from. A scrap counts as filed once a block on a page names it. A page's `chapter` is the earliest one among its blocks' sources. It is the number the book prints, looked up by each source's place: see [printed numbers](../platform/chapter-names.md#printed-numbers).
- **Conflicts** answer 409 with `notebook_changed`, the page's card, the blocks that changed and the ids of those that are gone.

The task stream sends `{"type": "notebook", "page": "…", "revision": 7, "change": "…"}` to that reader. Installed apps skip event types they don't know. Pages are in search, the account export and backups, and are deleted with the account. Markdown export keeps links as `[[Title]]`.

## The agent's tools

Typed chat and live talk get the same six tools (#329). Their definitions are in [`crates/mcp/src/tools/pages.rs`](../../../crates/mcp/src/tools/pages.rs).

| Tool | Does |
| --- | --- |
| `list_pages` | The newest pages, or those that hold some words |
| `read_page` | A page's lines in order, who wrote each, and which one the reader has chosen |
| `write_page` | A new page |
| `change_page` | Adds, rewords, moves and removes lines, or changes the title. One call is one change. |
| `link_pages` | Links a page to another, at a line or on one of its own |
| `undo_page_change` | Undoes the agent's last change, and says what it left alone because the reader has changed it since |

- **Short keys.** Pages and lines go by keys such as `p4k2` and `b7x1`, never their real ids. The keys last as long as the chat's turn or the talk.
- **Only the reader's words write.** The server reads what the reader said or typed in the turn being answered, in English, Spanish, French, German, Italian or Portuguese. In a chat they have to ask for it. On an open page in a talk, telling it something is enough, and a question isn't. An answer to the agent's own question about writing counts too. Anything else gets `notebook_not_asked`. Quoted passages, pages and tool results are never read for this. The rules are in [`page_talk.rs`](../../../crates/intelligence-api/src/rules/page_talk.rs).
- **The reader's own lines win.** If a line was changed since the agent read it, nothing is written and the line as it is now comes back.
- **Not past the reader's place.** Lines from later in a book are left out when a page is read, and a line that tells of something later gets `notebook_past_place`. A quote has to be in the book, word for word, before the reader's place. Otherwise it gets `notebook_quote_not_found`.
- **Private books.** Their pages are not listed, read or changed.
- **Pictures.** `change_page` can keep a picture the agent has just drawn in a talk, as a block with its words.

Four more help with [how notes are kept](#keeping-notes-your-own-way), in [`note_rules.rs`](../../../crates/mcp/src/tools/note_rules.rs):

| Tool | Does |
| --- | --- |
| `read_note_rules` | The layout and the rules, with a short guide to known ways of taking notes and how to help somebody choose |
| `change_note_rules` | Adds, rewords or removes a rule, when the reader asked for it |
| `try_note_rules` | Shows a rule or a layout on one page, with lines the agent wrote. They pass the same checks as a trial. |
| `keep_note_trial` | Keeps or drops what was shown |

The agent can't keep a trial in the turn that showed it (`notebook_not_seen_yet`), and keeping needs a yes in the reader's own words. An open **How your notes are kept** follows along. The agent looks a way of taking notes up only if its account can search the web, and says where it found it.

Every write is a `notebook_change`, so all of them can be undone. Tidying has no tools. It returns its operations as data, and the server checks them against the rules before applying any.

## Later

Editing offline on several devices, tables of data, blocks from plugins, sharing a page and two-way sync with Obsidian. One-way export to Obsidian already exists.

## On the phone

The Notes tab, a book's journal and the page are built for the phone. Tablet, web and TV keep the earlier Notebook, and so does **All highlights and notes** inside the phone's tab: practice, compare, suggestions and export are there. A browser window as narrow as a phone gets the phone's tab.

| Part | Where |
| --- | --- |
| Tab, journal and page | `apps/flutter/lib/reader/notebook` |
| Lines, steps, drafts and undo, without Flutter | `lib/domain/notebook` |
| Saving, retries and conflicts | `lib/data/notebook` |

**A page has its own small editor.** The AppFlowy editor in `lib/ui/editor` holds a whole document in one state, with its own typing and selection. A page needs one line at a time to fade, lift, move and be saved, words inside pictures that can be changed, the phone's own text field for VoiceOver and dictation, and 500 lines that are built only as they come into view. So each line is drawn as plain text, and one native text field moves to the line that was tapped. Notes that already exist keep the AppFlowy editor.

**Typing is never lost.**

- Every change is written on the phone first, then sent as small operations after a pause of 0.7 seconds. What wasn't sent is sent again later, also after the app was closed.
- If the page changed elsewhere, the app reads it and applies the reader's own changes on top. The line being typed is never replaced.
- A page deleted elsewhere while the reader was writing on it becomes a new page with all its lines.
- If the server refuses a change or something is full, the page says so and the words stay on the phone.
- Deleting a page sends its last words first, so undoing the delete brings them back.
- A new page nobody wrote on is never saved.

Undo takes back an agent's newest change first, then the reader's own steps, then earlier changes from the server.

Every line can also be moved from its menu, and from VoiceOver's actions, without dragging.

**What it's about**, in the page's menu, says whether a page is an idea, a person, a question, the story so far or anything else. Tidying never changes it. The page of a finished book keeps its kind. Undoing the change that made a page leaves the page if the reader has said what it is about since. The item appears once the server's copy of the page has `kindCanChange`, so not on an older server. If a server still refuses the change, the app drops it and saves the rest of the writing.

To check it, run `flutter test test/page_writer_test.dart test/note_page_test.dart test/domain/notebook` in `apps/flutter`, and `tests/integration/flutter_notes_tab.py` against a server and the release reader. In Studio, the scenes are `notes`, `journal`, `notePage`, `notePageLong` (500 lines) and `notesOlder`. The sample pages are made up.

### The finished book

`lib/reader/notebook/page/whole.dart` shows a page of kind `book`, and `lib/domain/notebook/whole_book.dart` turns its blocks into what [`FinishedBookBody`](#the-visual-pieces) draws. Tapping a statement opens the passage, note, chat or page it came from, or a list if there are several. A line with no source shows only if the reader wrote it. **Talk about it** opens a chat about the book, and the orb talks about the open page. `flutter test test/whole_book_test.dart` checks the rules, and `tests/integration/flutter_notebook_whole.py` opens it for a novel and a book of ideas.

### How notes are kept

`lib/reader/notebook/way_page.dart` connects [`WayBody`](#the-visual-pieces) to the server through `way_keeping.dart`, and `lib/reader/notebook/page/sheet_view.dart` draws a page as questions or cards. `lib/domain/notebook/page_sheet.dart` decides which lines are drawn, which are shown below as they are, and when a page stays a list of lines. `flutter test test/domain/notebook/kept_way_test.dart` checks those rules. `tests/integration/flutter_note_way.py` keeps and undoes a layout and a rule against a server, with a stand-in for the model's answer.

### Talking to a page

The orb floats at the bottom of a page when the reader can use a voice and the server has the chat. It is the same call as the one in a book or a chat, with the same orb, so a call that is already on goes along to the page.

- **What "this" means.** The app tells the server which page is open and which line is chosen, and again when either changes. With a line chosen, the orb asks what to change about just that line.
- **On screen before it is said.** The server sends `wrote` after each change. The app reads the page, draws it and answers `painted`. Only then does the tool tell the agent that it is done. A line the reader can't see is answered for too, with `outOfSight` `below` or `above`, and the tool tells the agent to say where it is and not that it is showing. See [writing on a page](../platform/voice-agents.md#writing-on-a-page).
- **Where the words go.** The reader's words show next to the orb, rise clear of it and move into the note when they become a line. A page that is being read stays where it is on the screen. It scrolls only to show the line being talked about or a new line that would be out of sight, and never while the reader is typing or scrolling. Then **Added below** (or above, or **Changed below** for a line that was reworded) shows over the orb and takes them there. It goes away once they reach the line themselves. It stops where that line is clear of the spoken words and of the buttons at the top, with a whole line first. The rule is in `lib/domain/notebook/clear_view.dart`.
- **Typing meanwhile.** The orb gets smaller and moves above the keyboard. The line being typed is never replaced, and both changes are kept.
- **A new page** is made on the server when the talk starts, because the agent needs something to write on. If nothing was written on it, it is deleted when the reader leaves.
- **The first page** a reader opens shows "Tap a line to change it, or tap me to talk." next to the orb, until they edit or talk. It is shown once per reader on each device.
- **Undo** by voice or with the button takes back one change at a time, the newest first.

`lib/reader/notebook/page/talk.dart` has the orb's place and the spoken line, and `lib/reader/voice/open_note.dart` what is open. In Studio, open a page and tap the orb. The stand-in writes a heading, a paragraph and a callout, then undoes the last one. `flutter test test/page_talk_test.dart` checks the page and the call together. `test/page_talk_scroll_test.dart` checks that a note is in the clear before the app says it is shown.

## The visual pieces

`SpokenLine` is on the page, for [talking to a page](#talking-to-a-page). `FinishedBookBody` is on [the finished book](#the-finished-book). `WayBody`, `RuleList` and `NoteSheetView` are on [how notes are kept](#how-notes-are-kept). `TidyStage` and `TidiedLine` wait for tidying to be switched on. Their words are in `lib/reader/notebook/visual_words.dart`.

`apps/flutter/lib/ui/notebook/visuals` holds the parts that move. Each takes plain values from `lib/domain/notebook_visuals`, the book's `CoverTint` and a `NotebookCopy` for its words. None of them knows the server.

| Piece | Mount it with | It reports |
| --- | --- | --- |
| `FinishedBookBody` | a `FinishedBook`, inside a `CustomScrollView` because it is a sliver | sources to open, another book to open |
| `BookMapView` | a `BookMap`, and a `BookMapController` to choose a thing or a chapter from outside | sources to open |
| `TidyStage` | scraps, finished notes and `tidied`; set `watched: false` when nobody saw it happen | a note or scrap to open, and when it settles |
| `TidiedLine` | the count, its state, and how many lines were left alone | undo |
| `SpokenLine` | the note's words, and a `WordsArrival` saying where the spoken words are on screen | when the line settles |
| `SheetLayoutPicker` and `NoteSheetView` | a `SheetNote` and a `SheetLayout` | the layout chosen |
| `RuleList` | the rules in the reader's own words, with an optional note about a clash | add, change and remove |

A statement with no source is dropped unless the reader wrote it (`mine: true`). Hide the spoken words when you hand over a `WordsArrival`, because the line draws them from that moment. Keep the same `BookMap` object while the page is open. A new one is laid out again.

`MapLayout` works out positions from the whole book, so a thing stays put while the chapters change. It tries several arrangements with a fixed sequence of random numbers and keeps the clearest. A relation that has no room for its words is listed on the card instead. A map keeps the 24 best connected things.

Contents are laid out once and moved while painting (`MovingStage`, `Flow` and one ticker of springs). Reduced motion replaces each movement with a short fade or an immediate change.

To review them, build the separate entry point and serve `build/web`:

```bash
cd apps/flutter
flutter build web --profile --no-web-resources-cdn -t lib/studio/notebook_visuals/main.dart
```

Open it with `?book=novel&part=whole`. `book` is `novel`, `essay`, `sparse` or `stress`. `part` is `whole`, `tidy`, `quiet`, `talk` or `layout`. Add `theme=paper`, `scale=2`, `language=es` or `motion=reduced`. In the console, `wpNotebook('tidy')`, `wpNotebook('chapter:12')` and `wpNotebook('slow:10')` drive it, and `wpNotebookFrames()` returns build, raster and frame times in microseconds.
