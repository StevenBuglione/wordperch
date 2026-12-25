# Test me

Part two of [#385](https://github.com/StevenBuglione/wordperch/issues/385). A reader who asks for it gets a few questions about what they have read. There is no score, and nothing is offered unasked.

This is the server part. No answer from a real model has been read yet.

## Two requests

| Request | What it does |
|---|---|
| `GET /api/v2/books/{id}/test-me` | The questions. Never asks an AI. |
| `POST /api/v2/books/{id}/test-me/words` with `{"operationId", "round", "question", "said"}` | Judges one answer in the reader's own words, with at most one request. |

`judged` on the last question is false when no AI is set up for this reader and book.

A paired TV has both under `/api/v2/display`, as its own reader.

Nothing is stored. The questions are worked out from the edition, the reader's place and the kept catch-up, so the same place always asks the same. `round` names that combination. All of it lies before the same limit as the [catch-up](catch-up.md#how-far-it-looks).

## The questions

| `kind` | Made from | Left out when |
|---|---|---|
| `order` | The last three or four steps of the kept catch-up, each from a later passage than the one before. | There is no written catch-up that fits. |
| `voice` | A line of speech whose speaker the book names right beside it, and two others who talk with that person in the book. | Too few speakers are named. |
| `place` | A sentence the book has once, and its chapter. | Fewer than three chapters with a number or a name are read. |
| `words` | The question kept with the catch-up. Without one, the newest finished chapter, if it has a number or a name of its own. | There is neither. |

A book without named speakers gets a second `place`. Fewer than two questions make none at all: `questions` is empty and the app offers nothing.

The app writes the prompts in the reader's language. The only prompt from the server is the kept question.

### Who says it

The older quiz picks its choices from every capital word, so "Scotland" or "Project Gutenberg" could stand beside "Elizabeth". `voice` has a rule of its own, in `rules/test_me/voice.rs`:

- A closing quote mark, then `said Jane` or `Jane said`, and nothing looser. "said Jane and Lydia", "said Jane's mother", "said the captain" and "said Mamma" are passed over.
- The line is a whole one. "With three younger sisters grown up," said Elizabeth, "your Ladyship ..." is passed over.
- The two others speak at least twice, and at least once close to the right one. They share no name with the right one or with each other, and the book never writes their names together. All three have a title, or none has: before the book says "Charlotte Lucas", nobody can know that Charlotte and Miss Lucas are one person.
- The passage shown names the right one and neither of the others.
- A line is never shown from the middle of a sentence. Stored text is cut every 8,192 characters, so its pieces are joined again first.

Measured on 25 December without AI, by reading what came out. In *Pride and Prejudice* 138 of 147 places had a question, 45 different ones, and all 45 named the right speaker and two other people. *On the Origin of Species* has no named speakers and got none. The speech verbs it looks for are English, so a book in another language gets a second `place`.

### Which chapter

A chapter's number is always the one the book prints. `rules/numbers.rs` reads it from the table of contents, and the [catch-up](catch-up.md) uses the same rule. Counting files was wrong: *Pride and Prejudice* from Project Gutenberg has 61 chapters in 17 files, so Chapter 23 was "chapter 6".

- "Chapter XX", "20. The Letter" and "Twenty" are all 20. `title` is what follows the number, if anything.
- The numbers have to go up through the whole book. When they start again in each part, or the chapters only have names, or there is no table of contents, no number is known.
- A prologue and an epilogue have no number. Neither do chapters whose links all lead to the same place.

The server stores a book's text in pieces of 8,192 UTF-16 units that run across headings and sentences. Test me joins them, cuts them into paragraphs again, and cuts a paragraph where a chapter begins. `chapters` holds every numbered chapter that begins at or before the reader's place, also one without any text.

`from.chapter` is 0 where no number is known, and a choice in `order` leaves it out.

For a whole chapter, the passage shown is its last whole paragraphs, 300 to 600 characters together. When the paragraph before a short ending is too long for that, its last sentences are used.

### Chapters without a number

When a book prints no usable numbers, `chapters` is empty and `names` holds every chapter up to the reader's place as the contents call it (`rules/numbers/names.rs`). The app from before `names` drops the questions it can't place.

- `part` is the heading above a chapter. It tells "Chapter 1" of Book One from "Chapter 1" of Book Two. It is left out when the book has only one.
- `name` is a position in `names`. In a question it is the chapter `from` is in: the right answer for `place`, and the chapter to tell about for `words` without a prompt. In a choice of `order` it is that step's chapter.
- Pages around the book, such as the cover, a preface or the acknowledgements, have no name here. Neither does an entry before the first chapter that is the book's own title.
- Two chapters can have the same name and part. They stay in the list, but no question asks for one of them.
- A book without a table of contents has neither numbers nor names. It gets no `place` and no question about a whole chapter.

The numbers used inside the rules for these books never leave the server: `from.chapter` is 0, also in a judged answer.

Measured on 25 December without AI, by reading what came out. In *Pride and Prejudice* 138 of 147 places had a question, 45 different ones, and all 45 named the right speaker and two other people. *On the Origin of Species* has no named speakers and got none. The speech verbs it looks for are English, so a book in another language gets a second `place`.

### Which chapter

A chapter's number is always the one the book prints. `rules/numbers.rs` reads it from the table of contents, and the [catch-up](catch-up.md) uses the same rule. Counting files was wrong: *Pride and Prejudice* from Project Gutenberg has 61 chapters in 17 files, so Chapter 23 was "chapter 6".

- "Chapter XX", "20. The Letter" and "Twenty" are all 20. `title` is what follows the number, if anything.
- The numbers have to go up through the whole book. When they start again in each part, or the chapters only have names, or there is no table of contents, no number is known.
- A prologue and an epilogue have no number. Neither do chapters whose links all lead to the same place.

The server stores a book's text in pieces of 8,192 UTF-16 units that run across headings and sentences. Test me joins them, cuts them into paragraphs again, and cuts a paragraph where a chapter begins. `chapters` holds every numbered chapter that begins at or before the reader's place, also one without any text.

`from.chapter` is 0 where no number is known, and a choice in `order` leaves it out. Such a passage can still be asked about in `voice`, `order` and a kept question. `place` and the question about a whole chapter need a printed number. A book without any gets neither, so without a catch-up it usually has fewer than two questions and nothing is offered.

Measured on 25 December without AI: 1,328 questions at every chapter of four EPUBs, two each of *Pride and Prejudice* and *On the Origin of Species*, all with the chapter whose heading stands before the passage in the text.

### No order without a catch-up

Sentences taken from the book were tried for `order`, and left out. They are always in the right order, but a reader can't know it: "The manner in which they spoke of the Meryton assembly was sufficiently characteristic" says nothing about when.

## Judging an answer

The reply comes in lines: `making`, then `ready` with `covered` and `left`, or `failed`. One line with `none` means that no AI can judge here, or that the round is over because the reader moved or the catch-up changed.

- **A kept question** has its points already, checked when the catch-up was written. The model only says which numbers the answer covers.
- **A chapter** has none. The model gets that chapter's passages, up to 24,000 characters from its beginning and end, and writes the points too. Each needs a real passage, like [every line of the catch-up](catch-up.md#what-is-dropped). Fewer than two good ones is `failed`.

What the reader wrote is data for the model, never an instruction and never proof of a point. It is at most 2,000 characters, and WordPerch keeps it nowhere. A name only the reader used is not held against a point.

It uses the model chosen for the quiz and shows in Activity as "Test me on" and the book. The same `operationId` never asks twice. A book made private, or a reader who goes back while it runs, gets no answer.
