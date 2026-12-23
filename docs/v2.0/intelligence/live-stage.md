# The live stage

What a live conversation shows while it talks ([#247](https://github.com/StevenBuglione/wordperch/issues/247)). The screen is a stage and the voice is the narrator. This page is the contract between whatever makes the pictures and the app that draws them. It's a prototype in the chat preview.

## Two layers

| Layer | Who makes the picture | Kinds |
| --- | --- | --- |
| Known | WordPerch, by matching the spoken words with what it knows about the book. Works with every voice, including ChatGPT's. | Page, Pages |
| Drawn | A voice agent that can send pictures while it talks. | Page, Pages, Ties, Place, Count |

A conversation has to work with the known layer alone. Nothing on the stage may look unfinished when only a name, some chapters and one quote are known.

## An event

A picture travels as [A2UI](https://a2ui.org) 1.0 messages inside a cue. The cue says when the picture belongs, and the messages say what it is.

```json
{
  "answer": 3,
  "at": 42,
  "surface": "pages",
  "source": "quoted",
  "plain": "Wren is on the page in chapters 1, 2 and 5.",
  "messages": [{ "version": "1.0", "updateDataModel": { "surfaceId": "pages", "path": "/open", "value": "gate" } }]
}
```

| Field | Meaning |
| --- | --- |
| `answer` | The answer's number in this conversation, from 1. |
| `at` | Position in the answer's text, in UTF-16 units. The event is due when the voice is estimated to have reached it. `0` means with the first word. |
| `surface` | The picture's id. A change keeps the id. A new id is a new idea. |
| `source` | `quoted` (the book's words), `known` (counted by WordPerch), `reading` (the agent's interpretation) or `whatif` (imagined). |
| `plain` | The picture in one or two sentences. VoiceOver reads it, captions and search use it, and it stands in if the picture fails. Required. |
| `chapter` | The chapter the picture comes from, when there is one. The source line opens it. |
| `quote` | The exact passage, when the source is `quoted`. |
| `messages` | A2UI messages for this surface only. |

## What events do

| Event | Messages | On the stage |
| --- | --- | --- |
| Expect | none, `"expect": true` | A picture is on its way. The words stay large. No spinner is drawn. |
| Show | `createSurface` | The picture arrives and the words step down. |
| Change | `updateDataModel` on any path | The same picture transforms. Everything unchanged stays where it is. |
| Point | `updateDataModel` on `/focus`, `/open` or `/lit` | One thing lights and the rest recedes. |
| Ask | `updateDataModel` on `/ask` | The agent holds back. Answers float over the picture to say or tap. `null` ends the question. |
| Fail | none, `"failed": true` | The words come back. `plain` is kept for the record. |
| Leave | `deleteSurface` | The picture becomes a moment and the words return. |

Rules:

1. Events of one answer apply in order of `at`, then in the order they were sent.
2. An interruption drops every event of that answer that hasn't been heard. A surface can be dropped before it was ever shown.
3. An event for an unknown surface is ignored unless it creates one.
4. A late event still applies. An event more than one answer old is ignored.
5. No picture may depend on being exact. Every change takes at least half a second and starts softly, so 500 ms early or late reads as intended.
6. Nothing past the reader's place is ever sent. The app doesn't check for spoilers.

## What the reader does

The app sends one A2UI action, `touch`, with these fields:

| Field | Meaning |
| --- | --- |
| `surface` | The picture touched. |
| `thing` | The id of the person, place, moment or control. |
| `value` | A number for a control, the chosen answer for a question. |
| `words` | What it means as a sentence, such as "Who is Ada?" |

A voice agent that takes quiet context gets the touch as context. For any other voice the app sends `words` as an ordinary turn. If the voice can't be interrupted, the touched thing is marked "Next" and the words wait until it finishes. A control sends once the finger lifts, never while it moves.

## The five kinds

The catalog is `https://wordperch.app/a2ui/stage/1`. Every surface has one component with the id `root`, and every property is bound to the data model at a path of the same name.

### StagePage

The real page. One sentence lights, then lifts out of the page and is set large.

`chapter` (number), `heading`, `text` (paragraphs separated by a blank line), `quote` (exact words in `text`), `lifted` (boolean), `lit` (words inside the quote to dwell on, or empty).

### StagePages

The book seen from its edge. Each line is a slice of the pages read so far. Someone's pages are bright. With two people, the pages they share join into one line.

`people` (one or two of `{id, name, on}`), where `on` lists `{chapter, at, much}`: `at` runs from 0 to 1 within the chapter and may be left out when only the chapter is known, and `much` runs from 0 to 1. `chapters` (`{number, title, size}`, with `title` optional). `moments` (`{id, who, chapter, at, quote}`). `open` (the id of a moment, or empty) parts the pages there.

### StageTies

Names and what joins them. One name is at the center, and a follow-up moves on across the same web.

`nodes` (`{id, name, detail}`), `links` (`{from, to, label, kind, source}`, where `kind` is `tie` or `cause`), `focus`, `shape` (`web` or `ring`, for a cause that comes back round), `blanks` (ids whose names are hidden until the reader says them).

### StagePlace

A chart of a place, in a box 100 wide and 130 high.

`waters` (`{path, width}`), `lands` (`{path}`), `ways` (`{id, path, state}`, where `state` is `there`, `gone` or `imagined`), `places` (`{id, name, x, y}`), `people` (`{id, name, at}`, where `at` is a place's id), `rise` (0 to 1, how far the water has spread), `focus`.

### StageCount

A quantity that grows, as points of light. When there are a thousand, the view pulls back and they become one point.

`one` and `many` (what is counted), `start`, `every` (the time one round takes), `unit` (what time is counted in), `end`, `time` (where the clock is), `control` (`{id, label, value, min, max, step}`), `guess` (the reader's prediction). After `time`, the count is `start × (control ÷ 2) ^ (time ÷ every)`. The app calculates it, so the reader's hand never waits for a model.

### Any kind

`ask`: `{text, choices: [{id, text}]}`, or `null`.
