# Test me

Part two of [#385](https://github.com/StevenBuglione/wordperch/issues/385). A reader who asks for it gets a few questions about what they have read. There is no score, and nothing is offered unasked.

This is the server part. No answer from a real model has been read yet.

## Two requests

| Request | What it does |
|---|---|
| `GET /api/v2/books/{id}/test-me` | The questions. Never asks an AI. |
| `POST /api/v2/books/{id}/test-me/words` with `{"operationId", "round", "question", "said"}` | Judges one answer in the reader's own words, with at most one request. |

A paired TV has both under `/api/v2/display`, as its own reader.

Nothing is stored. The questions are worked out from the edition, the reader's place and the kept catch-up, so the same place always asks the same. `round` names that combination. All of it lies before the same limit as the [catch-up](catch-up.md#how-far-it-looks).

## The questions

| `kind` | Made from | Left out when |
|---|---|---|
| `order` | The last three or four steps of the kept catch-up, each from a later passage than the one before. | There is no written catch-up that fits. |
| `voice` | A line of speech whose speaker the book names right beside it, and two others who talk with that person in the book. | Too few speakers are named. |
| `place` | A sentence the book has once, and its chapter. | Fewer than three chapters are read. |
| `words` | The question kept with the catch-up. Without one, the newest finished chapter. | There is neither. |

A book without named speakers gets a second `place`. Fewer than two questions make none at all: `questions` is empty and the app offers nothing.

The app writes the prompts in the reader's language. The only prompt from the server is the kept question.

### Who says it

The older quiz picks its choices from every capital word, so "Scotland" or "Project Gutenberg" could stand beside "Elizabeth". `voice` has a rule of its own, in `rules/test_me/voice.rs`:

- A closing quote mark, then `said Jane` or `Jane said`, and nothing looser. "said Jane and Lydia", "said Jane's mother", "said the captain" and "said Mamma" are passed over.
- The line is a whole one. "With three younger sisters grown up," said Elizabeth, "your Ladyship ..." is passed over.
- The two others speak at least twice, and at least once close to the right one. They share no name with the right one or with each other, and the book never writes their names together. All three have a title, or none has: before the book says "Charlotte Lucas", nobody can know that Charlotte and Miss Lucas are one person.
- The passage shown names the right one and neither of the others.

Measured on 25 December without AI, by reading what came out. In *Pride and Prejudice* 138 of 147 places had a question, 45 different ones, and all 45 named the right speaker and two other people. *On the Origin of Species* has no named speakers and got none. The speech verbs it looks for are English, so a book in another language gets a second `place`.

### No order without a catch-up

Sentences taken from the book were tried for `order`, and left out. They are always in the right order, but a reader can't know it: "The manner in which they spoke of the Meryton assembly was sufficiently characteristic" says nothing about when.

## Judging an answer

The reply comes in lines: `making`, then `ready` with `covered` and `left`, or `failed`. One line with `none` means that no AI can judge here, or that the round is over because the reader moved or the catch-up changed.

- **A kept question** has its points already, checked when the catch-up was written. The model only says which numbers the answer covers.
- **A chapter** has none. The model gets that chapter's passages, up to 24,000 characters from its beginning and end, and writes the points too. Each needs a real passage, like [every line of the catch-up](catch-up.md#what-is-dropped). Fewer than two good ones is `failed`.

What the reader wrote is data for the model, never an instruction and never proof of a point. It is at most 2,000 characters, and WordPerch keeps it nowhere. A name only the reader used is not held against a point.

It uses the model chosen for the quiz and shows in Activity as "Test me on" and the book. The same `operationId` never asks twice. A book made private, or a reader who goes back while it runs, gets no answer.
