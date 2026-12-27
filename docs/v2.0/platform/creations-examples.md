# Ten examples, written out

**Part of the record for [#416](https://github.com/StevenBuglione/wordperch/issues/416), for [#425](https://github.com/StevenBuglione/wordperch/issues/425). December 26, 2026. Written against the design. Sunday pick is in the server. The others aren't yet.**

Seven of the ten are [helpers](creations.md), made without code. Three are plugins, written against
[the next plugin contract](plugin-next.md). Each ends with what it needed that WordPerch doesn't have.

| | What people use with calibre | What calibre's plugins don't offer |
|---|---|---|
| **Helper** | [Books I have twice](#books-i-have-twice), [Read in order](#read-in-order) | [Suspects](#suspects), [Sunday pick](#sunday-pick), [Word cards](#word-cards), [Book club page](#book-club-page), [The journey](#the-journey) |
| **Plugin** | [Counting pages and words](#counting-pages-and-words), [Checking a book](#checking-a-book), [Splitting and joining](#splitting-and-joining) | |

*Closed* means the format or the contract now has an answer. For the plugins, and wherever it says so, that answer is on paper only.

The files are the tests' own, from [`tests/fixtures/creations`](../../../tests/fixtures/creations). Under each name is the
sentence a reader sees, with the words they can tap in bold.

# Helpers

## Suspects

Who could be guilty, what they claim, and the words it comes from. On the TV when you pause.

> When you finish a chapter of **Which book?**, it asks your AI about it, “**Who could be guilty, and what do they say they were doing?**”, and adds the answers to “Suspects”.
>
> On the TV when you pause and on its page, you see “Suspects”.

**Needs:** what you read, the parts of a book you have read, your AI account.

```json
{
  "format": 1,
  "name": "Suspects",
  "icon": "people",
  "choices": {"book": {"label": "Which book", "kind": "book"}},
  "lists": {
    "suspects": {
      "label": "Suspects",
      "fields": {"name": "text", "claim": "text", "quote": "quote", "chapter": "chapter"},
      "once": ["name"],
      "most": 60
    }
  },
  "rules": [
    {
      "id": "listen",
      "when": [{"event": "chapter.completed", "book": {"choice": "book"}}],
      "look": [{"as": "chapter", "from": "passages", "book": {"event": "book"}, "chapter": {"event": "chapter"}}],
      "work": [
        {
          "as": "heard",
          "ask": {
            "for": "rows",
            "about": "chapter",
            "want": "Who could be guilty, and what do they say they were doing?",
            "fields": {"name": "text", "claim": "text", "quote": "quote"},
            "most": 8
          }
        }
      ],
      "then": [
        {
          "for": "heard",
          "put": {
            "list": "suspects",
            "row": {
              "name": {"row": "name"},
              "claim": {"row": "claim"},
              "quote": {"row": "quote"},
              "chapter": {"event": "chapter"}
            }
          }
        }
      ]
    }
  ],
  "shows": [
    {
      "at": "tv-pause",
      "book": {"choice": "book"},
      "look": [{"as": "all", "from": {"list": "suspects"}, "sort": {"by": "chapter", "down": true}}],
      "parts": [
        {
          "each": "all",
          "person": {
            "name": {"row": "name"},
            "line": {"row": "claim"},
            "aside": "Chapter {row.chapter}",
            "words": {"row": "quote"}
          }
        }
      ],
      "empty": "Nobody yet. Suspects appear as you finish chapters."
    },
    {
      "at": "page",
      "book": {"choice": "book"},
      "look": [{"as": "all", "from": {"list": "suspects"}, "sort": {"by": "chapter", "down": true}}],
      "parts": [
        {
          "each": "all",
          "person": {
            "name": {"row": "name"},
            "line": {"row": "claim"},
            "aside": "Chapter {row.chapter}",
            "words": {"row": "quote"}
          }
        }
      ],
      "empty": "Nobody yet. Suspects appear as you finish chapters."
    }
  ]
}
```

**Gaps**

- **An AI's claim can go further than its words.** Closed as far as it can be: the quote must be in the chapter, a second question asks whether it carries the claim, and the words are always shown. [How far that goes](creations.md#asking-an-ai).
- **The card for a person had no place for their words.** The pictures showed them and the format couldn't. Closed: `words`, and the checker refuses a card without it when an AI found what's on it.
- **Going back would give things away.** Closed: every row carries the end of the chapter it came from.
- **One person under two names.** Open. "The house-steward" and "Mr. Betteredge" are two rows until the reader joins them by hand.

## Sunday pick

A book for this evening, never the same one twice.

> Every **Sunday** at **4 pm** it picks **one** of **your books** you haven’t started, at most **3 hours** long, never the same one twice, and sends you a message.
>
> On Home, you see the last **six**.

**Needs:** the books you can open, what you read, a message.

```json
{
  "format": 1,
  "name": "Sunday pick",
  "icon": "moon",
  "choices": {
    "evening": {"label": "How long an evening is", "kind": "minutes", "start": 180, "least": 30, "most": 600},
    "shelf": {"label": "Which shelf", "kind": "shelf", "optional": true}
  },
  "lists": {"picks": {"label": "Picks so far", "fields": {"book": "book", "day": "date"}, "once": ["book"], "most": 60}},
  "rules": [
    {
      "id": "pick",
      "when": [{"time": {"every": "week", "day": "sunday", "at": "16:00"}}, {"press": "Pick another"}],
      "look": [
        {
          "as": "unread",
          "from": "books",
          "shelf": {"choice": "shelf"},
          "where": [{"field": "state", "is": "not-started"}, {"field": "minutes", "at-most": {"choice": "evening"}}]
        },
        {"as": "before", "from": {"list": "picks"}}
      ],
      "work": [
        {"as": "fresh", "without": {"of": "unread", "field": "book", "in": "before", "match": "book"}},
        {"as": "tonight", "pick": {"of": "fresh", "count": 1}}
      ],
      "then": [
        {"for": "tonight", "put": {"list": "picks", "row": {"book": {"row": "book"}, "day": {"now": "today"}}}},
        {"for": "tonight", "message": {"text": "Tonight: {row.title}, about {row.minutes} minutes."}}
      ]
    }
  ],
  "shows": [
    {
      "at": "home",
      "look": [{"as": "latest", "from": {"list": "picks"}, "sort": {"by": "day", "down": true}, "most": 6}],
      "parts": [
        {"each": "latest", "book": {"book": {"row": "book"}, "note": "{row.day}"}},
        {"button": {"press": "pick"}}
      ],
      "empty": "Your next book will be here."
    }
  ]
}
```

**Gaps**

- **No timer runs for a reader.** Closed in the design: `schedule.fired`.
- **Some books have no known length.** They're left out and counted, and the preview says so. The word counter below fills them in.

## Word cards

The words you looked up come back on Fridays, later each time you know them.

> When you look up a word, it goes into “Cards”.
>
> Every **Friday** at **6 pm** it picks up to **three** that are due from “Cards” and sends you a message.
>
> When you tap “I knew it”, it waits longer before it comes back.
>
> When you tap “Not yet”, it comes back in **a week**.
>
> On Home, you see the ones it picked.

**Needs:** what you read, a message. Keeping looked-up words is asked separately.

```json
{
  "format": 1,
  "name": "Word cards",
  "icon": "cards",
  "choices": {
    "day": {"label": "Which day", "kind": "weekday", "start": "friday"},
    "many": {"label": "How many cards", "kind": "number", "start": 3, "least": 1, "most": 20}
  },
  "lists": {
    "cards": {
      "label": "Cards",
      "fields": {
        "word": "text",
        "meaning": "text",
        "sentence": "quote",
        "gap": "number",
        "due": "date",
        "asked": "yes-no"
      },
      "once": ["word"],
      "most": 1000
    }
  },
  "rules": [
    {
      "id": "keep",
      "when": [{"event": "word.looked-up"}],
      "then": [
        {
          "put": {
            "list": "cards",
            "row": {
              "word": {"event": "word"},
              "meaning": {"event": "meaning"},
              "sentence": {"event": "sentence"},
              "gap": 1,
              "due": {"now": "today"},
              "asked": false
            }
          }
        }
      ]
    },
    {
      "id": "ask",
      "when": [{"time": {"every": "week", "day": {"choice": "day"}, "at": "18:00"}}],
      "look": [
        {
          "as": "due",
          "from": {"list": "cards"},
          "where": [{"field": "due", "at-most": {"now": "today"}}],
          "sort": {"by": "due"},
          "most": {"choice": "many"}
        }
      ],
      "work": [{"as": "count", "count": "due"}, {"as": "some", "compare": {"left": {"value": "count"}, "at-least": 1}}],
      "then": [
        {"for": "due", "set": {"list": "cards", "row": {"asked": true}}},
        {"if": "some", "message": {"text": "Words to try again: {count}."}}
      ]
    },
    {
      "id": "knew",
      "when": [{"press": "I knew it", "on": "cards"}],
      "work": [{"as": "gap", "step": {"from": {"row": "gap"}, "along": [1, 7, 21, 60, 180]}}],
      "then": [
        {
          "set": {
            "list": "cards",
            "row": {"asked": false, "gap": {"value": "gap"}, "due": {"days-from-today": {"value": "gap"}}}
          }
        }
      ]
    },
    {
      "id": "again",
      "when": [{"press": "Not yet", "on": "cards"}],
      "then": [{"set": {"list": "cards", "row": {"asked": false, "gap": 1, "due": {"days-from-today": 7}}}}]
    }
  ],
  "shows": [
    {
      "at": "home",
      "look": [{"as": "asked", "from": {"list": "cards"}, "where": [{"field": "asked", "is": true}]}],
      "parts": [
        {
          "each": "asked",
          "card": {
            "front": {"row": "word"},
            "back": {"row": "meaning"},
            "quote": {"row": "sentence"},
            "buttons": [{"press": "knew"}, {"press": "again"}]
          }
        }
      ]
    }
  ]
}
```

**Gaps**

- **Looked-up words aren't kept today.** Closed in the design: a record of their own, off until asked for.
- **Waiting longer each time** needed a step along a row of numbers. Closed: `step`.

## Book club page

One line after each chapter, sent where the club reads it.

> When you finish a chapter of **Which book?**, it asks you for “One line about this chapter”.
>
> When you tap “Send to the club”, it sends what you wrote to **Where the club reads it?**.
>
> At the end of a chapter, you can tap “Send to the club”.
>
> On its page, you see “What you sent”.

**Needs:** what you read, sending to a place you choose.

```json
{
  "format": 1,
  "name": "Book club page",
  "icon": "people",
  "choices": {
    "book": {"label": "Which book", "kind": "book"},
    "club": {"label": "Where the club reads it", "kind": "connection"}
  },
  "lists": {
    "lines": {
      "label": "What you sent",
      "fields": {"line": "text", "chapter": "chapter", "sent": "yes-no"},
      "once": ["chapter"],
      "most": 200
    }
  },
  "rules": [
    {
      "id": "ask",
      "when": [{"event": "chapter.completed", "book": {"choice": "book"}}],
      "then": [{"put": {"list": "lines", "row": {"line": "", "chapter": {"event": "chapter"}, "sent": false}}}]
    },
    {
      "id": "send",
      "when": [{"press": "Send to the club", "on": "lines", "typed": {"line": "One line about this chapter"}}],
      "then": [
        {"send": {"to": {"choice": "club"}, "text": "Chapter {row.chapter}: {typed.line}"}},
        {"set": {"list": "lines", "row": {"line": {"typed": "line"}, "sent": true}}}
      ]
    }
  ],
  "shows": [
    {
      "at": "chapter-end",
      "book": {"choice": "book"},
      "look": [
        {
          "as": "waiting",
          "from": {"list": "lines"},
          "where": [{"field": "sent", "is": false}],
          "sort": {"by": "chapter", "down": true},
          "most": 1
        }
      ],
      "parts": [{"each": "waiting", "form": {"press": "send"}}]
    },
    {
      "at": "page",
      "book": {"choice": "book"},
      "look": [
        {
          "as": "sent",
          "from": {"list": "lines"},
          "where": [{"field": "sent", "is": true}],
          "sort": {"by": "chapter"}
        }
      ],
      "parts": [{"each": "sent", "row": {"label": "Chapter {row.chapter}", "value": {"row": "line"}}}],
      "empty": "Your lines appear here once you send one."
    }
  ]
}
```

**Gaps**

- **Where the club's page is** can't be in the file, or a shared file could send notes to a stranger. Closed: only a connection the reader made can be chosen.
- **A page inside WordPerch that several readers share** isn't part of this. Open: it needs its own answer to who sees what.

## The journey

The places in a book, in the order you came to them.

> On a book’s page and on the TV when you pause, you see the places in it, as far as you’ve read.

**Needs:** the parts of a book you have read.

```json
{
  "format": 1,
  "name": "The journey",
  "icon": "path",
  "shows": [
    {
      "at": "book-page",
      "look": [{"as": "stops", "from": "places", "book": {"place": "book"}, "sort": {"by": "first-seen"}, "most": 40}],
      "parts": [{"path": {"stops": "stops", "name": "name", "line": "chapter"}}],
      "empty": "The first stop appears once you've read about it."
    },
    {
      "at": "tv-pause",
      "look": [{"as": "stops", "from": "places", "book": {"place": "book"}, "sort": {"by": "first-seen"}, "most": 40}],
      "parts": [{"path": {"stops": "stops", "name": "name", "line": "chapter"}}],
      "empty": "The first stop appears once you've read about it."
    }
  ]
}
```

**Gaps**

- **It's a path, not a map.** Places have an order in the story and no position. Open: a plugin can offer positions as a block. Invented places stay on the path.
- **Nothing finds the places in a book today.** The server's [list of people](../intelligence/implementation.md) is made without an AI, and there is none for
  places. Open: the same kind of reading has to be built and tried on real books. As with people, a wrong place is worse than a
  missing one. The proof used made-up places.

## Books I have twice

Copies side by side. You choose which to keep.

> When you tap “Keep this one”, it joins the books with the same title and author into that one.
>
> On its page, you see your books with the same title and author, side by side.

**Needs:** the books you can open, changing how books are listed.

```json
{
  "format": 1,
  "name": "Books I have twice",
  "icon": "books",
  "rules": [
    {
      "id": "join",
      "when": [{"press": "Keep this one", "on": "books"}],
      "look": [
        {
          "as": "same",
          "from": "books",
          "where": [
            {"field": "title-key", "is": {"row": "title-key"}},
            {"field": "author-key", "is": {"row": "author-key"}}
          ]
        }
      ],
      "then": [{"join": {"books": "same", "keep": {"row": "book"}}}]
    }
  ],
  "shows": [
    {
      "at": "page",
      "look": [{"as": "all", "from": "books"}],
      "work": [{"as": "twice", "group": {"of": "all", "by": ["title-key", "author-key"], "least": 2}}],
      "parts": [
        {
          "each": "twice",
          "section": {
            "title": "{row.first.title}",
            "parts": [
              {
                "each": "row.rows",
                "book": {
                  "book": {"row": "book"},
                  "note": "{row.format}, {row.pages} pages",
                  "buttons": [{"press": "join"}]
                }
              }
            ]
          }
        }
      ],
      "empty": "Nothing here twice."
    }
  ]
}
```

**Gaps**

- **Same title and author isn't always the same book.** So nothing joins by itself: a person taps, and can undo it.
- **Deleting files** isn't possible, on purpose. Joined copies are one book in the lists and all files stay.

## Read in order

When you finish one, the next in your list is ready.

> When you finish a book from **Which collection?**, it picks **the next one** you haven’t started and sends you a message.
>
> On Home, you see up to **twelve** books from **Which collection?** you haven’t finished.

**Needs:** the books you can open, what you read, a message.

```json
{
  "format": 1,
  "name": "Read in order",
  "icon": "list",
  "choices": {"shelf": {"label": "Which collection", "kind": "collection"}},
  "rules": [
    {
      "id": "next",
      "when": [{"event": "book.finished"}],
      "look": [{"as": "order", "from": "books", "shelf": {"choice": "shelf"}, "sort": {"by": "shelf-place"}}],
      "work": [
        {"as": "here", "keep": {"of": "order", "where": [{"field": "book", "is": {"event": "book"}}]}},
        {"as": "hits", "count": "here"},
        {"as": "ours", "compare": {"left": {"value": "hits"}, "at-least": 1}},
        {"as": "left", "keep": {"of": "order", "where": [{"field": "state", "is": "not-started"}]}},
        {"as": "next", "first": {"of": "left", "count": 1}}
      ],
      "then": [{"if": "ours", "for": "next", "message": {"text": "Next in your collection: {row.title}."}}]
    }
  ],
  "shows": [
    {
      "at": "home",
      "look": [
        {
          "as": "left",
          "from": "books",
          "shelf": {"choice": "shelf"},
          "where": [{"field": "state", "is-not": "finished"}],
          "sort": {"by": "shelf-place"},
          "most": 12
        }
      ],
      "parts": [{"covers": {"books": "left", "numbered": true}}],
      "empty": "You’ve read the whole collection."
    }
  ]
}
```

**Gaps**

- **The list can be deleted.** Closed: the helper waits and asks "Which collection now?"
- **Order in a collection** has to exist. Smart shelves have a rule instead of an order, so only collections can be chosen here.

## Keep what I finish

Finished books gather in one place by themselves.

> When you finish a book, it goes into **Which collection?**.
>
> On Home, you see up to **twelve** books from **Which collection?**.

**Needs:** the books you can open, what you read, putting books in a collection you choose.

```json
{
  "format": 1,
  "name": "Keep what I finish",
  "icon": "bookmark",
  "choices": {"shelf": {"label": "Which collection", "kind": "own-collection"}},
  "rules": [
    {
      "id": "keep",
      "when": [{"event": "book.finished"}],
      "then": [{"shelve": {"in": {"choice": "shelf"}, "book": {"event": "book"}}}]
    }
  ],
  "shows": [
    {
      "at": "home",
      "look": [
        {
          "as": "kept",
          "from": "books",
          "shelf": {"choice": "shelf"},
          "sort": {"by": "shelf-place", "down": true},
          "most": 12
        }
      ],
      "parts": [{"covers": {"books": "kept"}}],
      "empty": "The next book you finish goes in here."
    }
  ]
}
```

**Gaps**

- **A shared collection belongs to someone else.** So only the reader's own can be chosen.
- **Books finished earlier** aren't added. It starts with the next one.

## Reading diary

A page in the reader's notes that grows by itself.

> When you finish a book, it goes into your reading diary with **the last line you highlighted**.

**Needs:** the books you can open, what you read, your highlights, adding to one page in your notes.

```json
{
  "format": 1,
  "name": "Reading diary",
  "icon": "leaf",
  "choices": {"lines": {"label": "What goes with each book", "kind": "lines", "start": 1}},
  "rules": [
    {
      "id": "write",
      "when": [{"event": "book.finished"}],
      "then": [{"write": {"about": {"event": "book"}, "lines": {"choice": "lines"}}}]
    }
  ]
}
```

**Gaps**

- **It can't name a page.** The server makes one for it, and that's the only page it adds to.
- **It has no place on Home.** The page in Notes is where it's read.
- **A second time through** counts only when the server saw at least half of the book being read again.

# Plugins

Shown as the part of the manifest that is new, and what the plugin calls. The interfaces are in
[`plugin-next.wit`](drafts/plugin-next.wit).

## Counting pages and words

Fills in the length of every book, also those nobody has opened. People can then sort by it, and Sunday pick can use it.

```json
{
  "permissions": ["books:read", "files:read", "fields"],
  "fields": [
    { "id": "words", "kind": "number", "for": "everyone", "name": { "en": "Words", "es": "Palabras" } },
    { "id": "pages", "kind": "number", "for": "everyone", "name": { "en": "Pages", "es": "Páginas" } }
  ],
  "actions": [
    { "id": "count", "at": ["book", "books"], "icon": "ruler", "who": "admin",
      "name": { "en": "Count pages and words", "es": "Contar páginas y palabras" } }
  ],
  "changes": { "added": true, "file": true }
}
```

1. `actions.run("count", books(…))` answers `job`. The note is the list of books and how far it is.
2. Each `jobs.go-on` opens one book with `book-files.open`, reads its text parts with `read-part`, and counts. After five seconds it
   returns `more` with the count so far, so a very long book takes several steps.
3. `own-fields.put("words", …)` after every 50 books. Progress says "340 of 1,200 books".
4. Later, `book-changes.since(cursor)` gives only new books and new files.

**Gaps**

- **Books read whole, past anyone's place.** Closed: `files:read` is the admin's to give, and what comes back is a number.
- **A page isn't the same everywhere.** Closed by saying so: the plugin's settings name how many words make a page.
- **A helper couldn't see a plugin's field.** Closed: `own.<id>` works as a field in both.

## Checking a book

Finds missing pictures, broken links and chapters that can't be opened, shows where, and offers a corrected copy.

```json
{
  "permissions": ["books:read", "files:read", "files:make"],
  "actions": [
    { "id": "check", "at": ["book"], "icon": "check", "name": { "en": "Check this book", "es": "Revisar este libro" } },
    { "id": "mend", "at": ["book"], "icon": "wrench", "menu": false,
      "name": { "en": "Make a corrected copy", "es": "Hacer una copia corregida" } }
  ]
}
```

1. `run("check", …)` answers `job`. Steps read `parts`, then each page's links and pictures.
2. The last step answers `found` with rows such as "Chapter 4 points to a picture that isn't there" and its `href`. The app
   lists them, and tapping one opens the book there.
3. Under the list is the second action. Its job makes `maker("epub", corrected(book))`, calls `keep` for every part that is fine,
   `write` for the mended ones, and `finish`.
4. `finish` answers how many notes found no place. The reader sees "2 notes stay with the old copy" before choosing the new one.

**Gaps**

- **Copying a 300 MB book through a plugin** would be slow and hit its memory limit. Closed: `keep` lets the host copy a part.
- **A row that opens the book past the reader's place** would give things away. Closed: the host asks first, as with any link ahead.
- **Whether notes find their place again.** Closed: [the rule for another edition](library-identity.md) holds. A note whose words are found
  exactly moves, and any other stays with the old copy.

## Splitting and joining

Makes three books of a trilogy in one file, or one of three.

```json
{
  "permissions": ["books:read", "files:read", "files:make", "books:change"],
  "actions": [
    { "id": "split", "at": ["book"], "icon": "scissors", "name": { "en": "Split into books", "es": "Dividir en libros" },
      "form": [{ "id": "at", "kind": "chapters", "many": true, "label": { "en": "Each book starts at", "es": "Cada libro empieza en" } }] },
    { "id": "join", "at": ["books", "series"], "icon": "books", "name": { "en": "Join into one", "es": "Unir en uno" },
      "form": [{ "id": "order", "kind": "order", "label": { "en": "In this order", "es": "En este orden" } }] }
  ]
}
```

1. The app draws the form: the chapters with a mark beside each start, or the covers to put in order.
2. **Split:** for each piece, `maker("epub", piece-of(book))`, `keep` for its chapters and the pictures they use, a new table of
   contents with `write`, `detail` for the title and author, `finish`.
3. **Join:** `maker("epub", joined(books))`, `keep` with a new name for each part so they can't clash, `finish`.
4. The old books stay as they were. A `change-set` gives the new ones their series, and undoing it takes that back.

**Gaps**

- **Choosing chapters** needed a field kind of its own. Closed: `chapters`, and `order` for a list to arrange.
- **Undoing a new book.** A change set can't unmake a file. Closed: a made book has its own **Remove**, and says which plugin made it.
- **Where a reader is in the joined book.** It starts unread. Carrying the place over from three books has no right answer, so none
  is guessed.

# What the examples say about the design

- **Seven of ten need no code**, two more than #425 asks for.
- **One helper can't run yet even once helpers exist:** The journey, until something finds places.
- **All three plugins need the book's own file.** Everything that needs only what the library knows could be a helper.
- **Nothing here needs a bigger record or enum** of today's contract, so plugins built for 2.0 keep loading.
- **Not tried yet:** an outsider making one within an hour, and installing, updating and removing each on a test server. Both
  need the thing built first. They are the last step of #425.
