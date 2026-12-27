# Catching a returning reader up

[#385](https://github.com/StevenBuglione/wordperch/issues/385). Someone who comes back to a book after a while gets one loose page: where they are, who is in the scene, what is still open and how it came to this. The server makes that page. It is the written side of the spoken [Catch me up](live-show.md) (#371).

This is the server part. No answer from a real model has been read yet.

## Two requests

| Request | What it does |
|---|---|
| `GET /api/v2/books/{id}/catch-up` | Never asks an AI. When the reader last read, for how long, where they stopped, the page without AI, and the written page if one that fits is kept. |
| `POST /api/v2/books/{id}/catch-up` with `{"operationId": "<uuid>"}` | May ask one. It answers in lines: the same object at once, and a second one when the page has been written and checked. If there is nothing to write, there is one line. |

`state` says how it stands:

| `state` | Meaning |
|---|---|
| `unasked` | Nothing kept fits. Asking may write it. Whether an account is connected is only looked up when asked. |
| `making` | A second line follows. |
| `ready` | `told` is there. |
| `none` | No AI here: a private book, no account, nothing read yet, pages skipped before the reader's place, or a finished book. |
| `failed` | Nothing usable was written. |

Home's featured book has `returning`: the same facts, the place, and the short sentence if one is kept for that place. Home never asks an AI either.

## Nothing is asked before a tap

The server never asks by itself, on a timer or in a job, and neither does the app, on any display. A page that lies there by itself only reads the first request. The second one follows when the reader taps **Catch me up**, or holds the chapter pill open, which opens the short card.

On phones, tablets and the web the loose page comes by itself after three weeks, at most 560 wide. It is whole without AI: the last lines read, up to four people met so far with a sentence of the book each, the reader's highlights and notes, and the chapters read. The people come from the book too, without asking an AI (`GET /api/v2/books/{id}/chapter-people`). The page waits at most 0.6 seconds for them, so that they don't push in later. A kept page that still fits takes its place at once. A highlight of the last lines is shown on them, and not a second time.

**Catch me up** is there only when the account chosen for Recap can answer. **Talk me back in** is there only when a voice can speak. While it works, the button says so and the page can still be read. The answer then takes the place of the people and chapters. The reader's last lines, highlights and notes stay below it, and neither the page's height nor the buttons under it move. If nothing usable comes back, the page says so and the button can be tapped again.

The TV has no loose page. Its Home says where the reader stopped from the first request alone, and its recap asks after **Catch me up**.

## How far it looks

The limit is the earlier of two places: the saved place, and what the reader is known to have read. Everything on the page stays before it. Someone who jumped ahead gets `none` and the page without AI, which ends where their known reading ends.

`again` is true for a book the reader finished before, or has read whole. Then nothing else is worked out.

`lastReadAt` comes from the reading time the server counts by the hour, so it can be up to an hour late, but never later than now. A book read only in Kavita has no reading time here. Then it is when its place was saved, if that is known.

## Without AI

`plain` is always there, from the book and the reader's own notes: the last whole sentences, the two nearest highlights, the newest note, and the last five numbered chapters that have a name. Chapter numbers are the printed ones, or 0 and left out: see [Which chapter](test-me.md#which-chapter).

## What the model gets

Numbered passages from before the limit, and nothing else:

- the last 4,000 characters or so, in whole paragraphs;
- how each earlier chapter begins and ends, by the book's own chapters and not its files. Together that is at most 24,000 characters. Up to 300 from a beginning and 600 from an ending, and in a book with many chapters less from each: all are shortened alike, and the three nearest the reader's place last. Only beyond about 200 chapters are the oldest left out. Then the instructions say so, so the model doesn't write as if it knew them;
- up to eight of the reader's highlights. Not their notes.

It also gets the names of the chapters read so far, and who is in each. The test `the_ai_gets_nothing_after_the_place_from_anywhere_in_the_book` stops at every place in a small book and looks for anything later.

It uses the model chosen for Recap, so there is no setting of its own, and shows in Activity as "Catch up on" and the book.

## What is dropped

Each line must pass all of this, or it is left out whole. No line is ever cut or repaired.

1. **Its passage is real.** The words the model copied must be in the passage it names. Only spaces and the shape of quote marks may differ. The place and the quote the app gets come from the book, never from the model.
2. **It lies before the limit,** when written and again when shown.
3. **Nothing from further on.** The [check of the live drawings](ai-tasks.md#thinking-and-the-readers-place) runs on every line, with [known names in a new form](ai-tasks.md#a-known-name-in-a-new-form) such as "Mrs. Collins".
4. **No invented details.** A number, or words in quote marks, must be in one of its passages.
5. **It fits:** 75 characters for `short`, 140 for `now`, 95 for `open`, 70 for `present`, 60 for `path`.

## One question, kept beside it

The same request also returns `ask`: one question about something that matters, with the points a good answer has. It is for [Test me](test-me.md). It is kept in the same row, beside the page and not in it, so neither the page nor the voice shows it. Its points pass the checks above. With fewer than two good ones it is dropped, and the page stands. A page kept before there was an `ask` still counts.

Without `now` there is no written page. Without `short` only the sentence is missing. At most two `open`, three `present` and six `path` lines are kept, `path` in the book's order.

**What no check can prove** is that a line is a fair reading of its passage. "Charlotte is his wife" passes if every word in it is known. The passage is one tap away, and that is what the reader has to go by.

## What is kept

`reader_catch_up` holds one answer for each reader and edition. It keeps only where each passage starts and ends. The words are read from the book again each time.

- **It fits** the same place and up to 200 characters further. After that the page is `unasked` again.
- **It is deleted** when the reader goes back to before its place, makes the book private, or has the book's data or their own removed.
- **Reading on while it is written** doesn't throw it away. Going back, a private book or another edition does.
- **Two devices that ask at once** share one request and one answer. The same `operationId` never asks twice.
- **Closing the page** doesn't stop it. It is finished and kept.
- **A failed one** isn't tried again until the reader asks again.

The live voice gets the kept lines too, when they fit the page the reader has open, so that both tell the same story. It never waits for them.

## Where the code is

| Part | Place |
|---|---|
| The limit, the page without AI, the passages, the checks | [`rules/returning.rs`](../../../crates/intelligence-api/src/rules/returning.rs) |
| What is kept and when it fits | [`returning.rs`](../../../crates/intelligence/src/returning.rs) |
| The two requests, one ask at a time | [`catch_up.rs`](../../../crates/http/src/api/catch_up.rs) |
