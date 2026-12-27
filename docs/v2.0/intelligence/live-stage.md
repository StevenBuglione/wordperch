# The live stage

What a live conversation shows while it talks ([#247](https://github.com/StevenBuglione/wordperch/issues/247)). The screen is a stage and the voice is the narrator. This page is the contract between whatever makes the pictures and the app that draws them. The chat preview plays it with sample conversations. The app shows only what the reader's own book and voice produce.

## Two sources of pictures

| Source | Who makes the picture | When it lands |
| --- | --- | --- |
| Known | WordPerch, by matching the spoken words with what it knows about the book. | Within a beat of the question |
| Drawn | The agent, through WordPerch's drawing tools. ChatGPT's voice hands this to the agent behind it. | 2 to 8 seconds later (a design target, not a measurement) |

Every voice can use all five kinds. What differs is time. So a conversation starts with something true that WordPerch already knows, the voice says it's looking, and the agent's picture grows out of the known one instead of replacing it: see [the hand-over](#the-hand-over).

A known picture never states a role, a relationship, or whether a name is a person or a place. "Appears with" is the most it can say. It must look finished with only a name, some chapters and one quote.

When the reader asks to see something, the picture shows exactly that. Asked for the great houses and how they connect, the agent draws the houses and their ties, after looking up what it hasn't read. The brief it starts with covers only the pages around the reader's place, so it may not draw those pages instead. If the book hasn't told it yet, the voice says so and nothing is drawn. Titles, details and labels are in the language of the answer.

## An event

A picture travels as [A2UI](https://a2ui.org) 1.0 messages inside a cue. The cue says when the picture belongs, and the messages say what it is.

```json
{
  "answer": 3,
  "at": 42,
  "sound": 2600,
  "surface": "edge",
  "source": "quoted",
  "plain": "Wren is named in chapters 1, 2 and 5.",
  "chapter": 5,
  "quote": "She left the gate as she had found it.",
  "place": { "href": "chapter-5.xhtml", "start": 1180, "end": 1218 },
  "messages": [{ "version": "1.0", "createSurface": { "surfaceId": "edge", "catalogId": "https://wordperch.app/a2ui/stage/1", "components": [], "dataModel": {} } }]
}
```

| Field | Meaning |
| --- | --- |
| `answer` | The answer's number in this conversation, from 1. |
| `at` | Position in the answer's text, in UTF-16 units. The event is due when the voice is estimated to have reached it. `0` means with the first word. A position past the end of the text is due when the answer ends. |
| `sound` | Optional. Milliseconds of this answer's audio that had arrived with the word. The event waits for both `at` and `sound`, so an estimate can't fire early. |
| `surface` | The picture's id. A change keeps the id. A new id is a new idea. |
| `source` | `quoted` (the book's words), `known` (counted by WordPerch), `reading` (the agent's interpretation) or `whatif` (imagined). |
| `plain` | The picture in one or two sentences. VoiceOver reads it, captions, search and a copied answer use it, the next model reads it, and it stands in if the picture fails. Required with a picture. |
| `chapter` | The chapter the picture comes from, when there is one. A `reading` picture with a chapter says "Based on chapter 5". Without one it says "From ChatGPT, not the book", with the agent's own name. |
| `quote` | The exact passage, when the source is `quoted`. On a `reading` picture, the sentence it rests on. |
| `place` | `{href, start, end}`: where the source line opens the book, with `quote` marked on the page. Send it whenever `chapter` is set, using the start of the chapter if there is no single sentence. Without it the source line is plain text, not a link. |
| `from` | Optional, on a new surface: the thing it grows out of. A person's id, or `quote`. |
| `looking` | Optional: `{chapter}`, or `null` when done. Real progress of the agent's search through the book. |
| `messages` | A2UI messages for this surface only. |

## What events do

| Event | Carries | On the stage |
| --- | --- | --- |
| Look | `looking` | The status word becomes "Reading chapter 6" while the microphone stays open, and that chapter's lines stir on Edge. No spinner is drawn. |
| Expect | `"expect": true` | A picture is on its way. What's on the stage stays. |
| Show | `createSurface`, new id | The picture arrives. The one before it becomes a moment. |
| Change | `createSurface`, same id | The same picture transforms in place. Everything unchanged stays where it is. |
| Point | `createSurface`, same id, new `focus`, `open` or `lit` | One thing lights and the rest recedes. |
| Ask | `createSurface`, same id, with `ask` | The agent holds back. Answers float over the picture to say or tap. With a voice that takes no typed words they are plain text, to say. |
| Fail | `"failed": true` | The words come back. `plain` is kept for the record. |
| Leave | `deleteSurface` | The picture becomes a moment and the words return. |

Rules:

1. The server always sends the whole picture as `createSurface`, to show and to change alike. For a surface already on the stage, the app compares the two and moves only what differs. An app that missed the first picture ends up looking the same. `updateDataModel` is only for what the app does itself, such as a control under the reader's finger.
2. Because a picture is whole, it carries the control's current value. After a `touch` with a value, the server uses that value in every later picture, or the control would jump back.
3. Events of one answer apply in order of `at`, then in the order they were sent.
4. An interruption drops every event of that answer that hasn't been heard. A surface can be dropped before it was ever shown.
5. A late event applies, unless another surface with a later position in that answer is already up, or a newer answer has begun.
6. No picture may depend on being exact. Every change takes at least half a second and starts softly, so 500 ms early or late reads as intended.
7. Two names spoken close together change the same Edge from one person to two. A set with nobody in common gets a new surface.
8. Nothing past the reader's place is ever sent. The app doesn't check for spoilers.

## The hand-over

The agent's picture grows from the thing named in `from`. That thing keeps its words, travels to its place in the new picture, and never blinks out. The rest of the old picture folds away as the new one is drawn around it.

| From | To | What travels |
| --- | --- | --- |
| Edge | Ties | The person's name becomes the first name in the web. |
| Passage | Place or Count | The quoted sentence settles at the top as the anchor. |

Use the same id on both sides. If the old picture has gone, the new one simply arrives.

## What the reader does

The app sends one A2UI action, `touch`, with these fields:

| Field | Meaning |
| --- | --- |
| `surface` | The picture touched. |
| `thing` | The id of the person, place, moment or control. |
| `value` | A number for a control, the chosen answer for a question. |
| `words` | What it means as a sentence, such as "Who is Ada?" |

A voice agent that takes quiet context gets the touch as context. For any other voice the app sends `words` as an ordinary turn. If the voice can't be interrupted, the touch is marked "Next" and waits until it finishes. A control sends once the finger lifts, never while it moves.

A voice without `typed`, such as Antigravity's, can take no words during a call, because its terminal accepts only the commands that start and stop it. The app doesn't offer it taps: names, words and places aren't buttons, and answers are plain text to say. What the picture does by itself still works, such as opening a line it already holds, turning the book's pages and moving a control. A control changes the picture at once, but the voice only learns its value from the result of its next `change`. Until then it may go on speaking about the old value.

## The five kinds

The catalog is `https://wordperch.app/a2ui/stage/1`. Every surface has one component with the id `root`, and every property is bound to the data model at a path of the same name.

The fields, their limits and who writes each picture's plain text are in one list, `contracts/cards/stage.v1.json`. `tools/dev/cargo xtask cards` writes the server's check (`crates/intelligence/src/voice/stage/cards.rs`) and the app's field names (`apps/flutter/lib/ui/a2ui/stage_cards.g.dart`) from it, and the gate fails when either is out of date. A field is on the list only when the server fills it and the app draws it. A test on each side checks that, with the sample cards in `tests/fixtures/cards/stage.json`. A change that an installed app couldn't draw needs a new number at the end of the catalog's address.

The app reads the messages with `a2ui_core` and `a2ui_flutter`. [The card renderer](card-renderer.md) records what those packages cost and why they stay for now.

In a chat a picture stands in a card. Long names, titles and quotes get smaller there, then end in an ellipsis, so the drawing keeps its room. A picture the app can't draw shows its plain text.

### Passage

The real page. One sentence lights, then lifts out of the page and is set as large as the screen allows. When `lit` changes, the sentence moves so that those words come to the middle. With `lit` empty, the app lights the words itself as the voice reads or repeats them.

`heading`, `text` (paragraphs separated by a blank line), `quote` (exact words in `text`), `lifted` (boolean), `lit` (words inside the quote to dwell on, or empty), `echo` and `echoFrom` (optional: a second quote that answers the first, and where it's from).

### Edge

The reader's own book, standing on its spine with its pages fanned out. The closed cover turns, becomes the spine and opens. Someone's pages glow and stand out from the rest, with chapter numbers only where they appear. With two people, each has a color from the cover, and the pages they share blend the two. A ribbon marks where the reader is. The pages after it are plain.

`people` (none, one or two of `{id, name, on}`), where `on` lists `{chapter, at, much}`. `at` runs from 0 to 1 within the part of the chapter already read, so it never gives away how long the current chapter is. It may be left out when only the chapter is known. `much` runs from 0 to 1. Up to about 160 slices are sent. `on` is empty for a name seen fewer than three times, and the picture then says "Barely named so far". `chapters` (`{number, title, size}`, only chapters already read, with `title` optional). `moments` (`{id, who, chapter, at, quote}`). `open` (the id of a moment, or empty) parts the pages there and shows the quote instead. Touching the pages opens that chapter at once, with its title, and tells the agent. It stays open until the next change. `title` heads the picture when no person is named. `left` (0 to 1) is how much of the book is unread: those pages are plain and equal, and nothing else is said about them.

### Ties

The tie being talked about fills the screen. The person who leads it is large at the top, and a thread of light runs down to each other person, with what they are to each other above their name. Everyone else waits in small type at the bottom. A new `lit` or `focus` moves the same names: one comes up. Ties already talked about stay on the thread, smaller, so the whole set is there by the end. With `lit` empty, the focus leads everyone. At most four people are joined to the leader at once and the rest wait below. Opening a person shows them alone with the book's own words about them. With `shape` set to `ring`, the names run in the order given and a line comes back round to the first.

`nodes` (`{id, name, detail, line}`, where `line` is the book's own words about them, shown at once when the reader taps the name, with any voice. The server takes it from the quotes behind the links: the first one that names them and gives away no hidden name. Otherwise it is empty), `links` (`{from, to, label, kind, source}`, where `kind` is `tie` or `cause`), `focus`, `shape` (`web` or `ring`, for a cause that comes back round), `blanks` (ids whose names are hidden until the reader says them), `lit` (the ids at both ends of the tie being talked about, or empty), `title` (optional).

### Place

A chart of a place, in a box 100 wide and 130 high. It fills the screen, and the view travels to `focus`; with no focus it shows every place. Water carries lines along its banks that drift slowly. Send only what the text supports: which side of the water something is on, what lies between, what has gone. It is always marked as the agent's reading, because the book's words never fix exact distances. A way that has gone isn't drawn. One that is imagined is dashed.

`line` (optional, the quoted sentence it grew from), `waters` (`{path, width}`), `ways` (`{id, path, state}`, where `state` is `there`, `gone` or `imagined`), `places` (`{id, name, x, y}`), `people` (`{id, name, at}`, where `at` is a place's id), `rise` (0 to 1, how far the water has spread), `focus`.

### Count

A quantity that grows, with one point for each thing counted. The crowd spreads from the middle of the screen, the oldest at the center and the newest round of growth at the edge in the cover's second color. Past 3,000 points the view pulls back and each point stands for ten times as many, and the picture always says how many that is. When `kept` falls, the lost ones dim and those left are drawn bright in front of them, with both numbers written out. The control stays out of sight while a question is open, so the reader guesses first.

`line` (optional, the quoted sentence it grew from), `one` and `many` (what is counted), `start`, `every` (the time one round takes), `unit` (what time is counted in), `end`, `time` (where the clock is), `control` (`{id, label, value, min, max, step, per}`, where `per` is how many share the number: 2 for the young of each pair, otherwise 1), `kept` (0 to 1, the share that survives; it may be tiny, such as 2 in 19 million), `hidden` (boolean, holds the count back while the reader predicts). After `time`, the count is `start × (control ÷ per) ^ (time ÷ every)`, and without a control it doubles each round. An agent that gives no time gets the whole run, or the start while a question is open. The app calculates it, so the reader's hand never waits for a model.

### Any kind

`ask`: `{text, choices: [{id, text}]}`, or `null`.

## What the call screen adds

- **An answer without a picture shows its words.** With nothing on the stage they fill the screen. Over an earlier picture they run as a caption under it, whether or not captions are on.
- **What two people share.** Under two names the known book says "Both in 4 chapters". It says "Never in the same chapter so far" only when every chapter either of them is in is known.
- **Spoken actions.** The line at the bottom left, where the source stands, says what was done and offers Undo for eight seconds. A question about an action offers Save and Don't. A call from a chat offers bookmarks, notes and undo. Moving through the book and reading aloud aren't offered there.
- **No AI account needed to talk.** Talk stands beside "Connect an AI account" when a voice is ready.
- **The controls grow out of the orb.** One movement takes the glass from the orb to its place and back. The buttons are fixed in the glass, and both fade together, so no empty glass is left behind the orb (`live/fold.dart`). With Reduce Motion the controls fade in where they stand.
- **The page beneath isn't drawn.** Once the call covers the screen, its overlay entry is opaque and Flutter leaves out the page below, with its blurred glass. It is drawn again as soon as the call is lowered.
- **Typing.** The orb sits at the start of the typed line. The line takes the whole width and grows to five lines, and Return sends.
- **On a sideways phone.** The orb and the question take the left half and the controls the right, clear of the notch (`live/seats.dart`). Text in both grows to 1.3 times at most there, because the screen is only about 400 points tall.
- **Muted.** While the controls are folded, an Unmute button stands by the orb.
- **Back.** While the call fills the screen, Back, the browser's Back and Escape fold it into its orb and leave the page underneath alone (`live/back.dart`). The call takes a place on `ReaderNavigation`, which every way back asks first, and which adds a step to the browser's history. It isn't a route: about forty places ask whether their page is the current route, and a route over them would stop them, the call's own search for its orb's place among them. The app lock still comes first.
- **The edges.** Nothing is painted behind the clock, the orb or its panel. Spoken words run to both edges, and the screen tells the clock how light it is.

## What stays in the chat

The server saves the words as they are heard, and with each answer up to six of the pictures the voice reached, as message parts of type `card` and kind `picture`. The app draws them from the same catalog, still. A picture is kept as that answer left it, without its open question, so a control the reader moved later doesn't change it. A line quoted more than once in an answer is kept once, at its longest. An answer that played to its end is saved whole. One that was cut off ends at the last word heard.

For a voice whose call wasn't saved, the app hands the words and the pictures to `saveTalk` when the call ends.

A picture worth more than its chat is kept on a notebook page. [What a kept picture can do](notebook.md#what-a-kept-picture-can-do) describes that.
