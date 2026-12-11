# WordPerch TV v3.1 · UX specification

December 8, 2026 · Draft for review (replaces the v3 draft)

This is the source of truth for the TV redesign. Screens are designed in Pencil first (`docs/tv-redesign/pen/Wordperch-TV-v2.pen`, page **Wordperch TV 3.0**), reviewed, and only then built into the v2 web/TV client. Web and phone follow once the TV is approved.

## What changed from v3

v3 dressed a book library up as a streaming app: chapters as episodes, a separate Notebook tab, AI features as empty cards. v3.1 starts from what reading needs:

- **Three modes:** Browse, Read and Think, instead of a list of screens.
- **Navigation:** Home · Series · Authors · Library, with Search as an icon. No Notebook tab.
- **Notes live inside each book**, pinned to a chapter and a spot in the text.
- **Companion mode:** when you read on your phone or G2 glasses, the TV follows along as a second screen.
- **The AI builds screens, not chat bubbles**, using OpenUI rendering our own components.
- **Search** is a rectangular letter grid that's comfortable with a D-pad, with a mic button.
- **No wordmark in the app chrome.** The brand appears at launch and onboarding only, as a small mark.
- **Type does the work art used to:** a serif face for titles and passages, so it looks like a book app rather than a streaming clone.

## Decisions

| Topic | Decision |
| --- | --- |
| Tone | Apple TV restraint: near-black canvas, generous space, white focus, calm motion. Netflix ideas only where they help (the focused tile widening into a card with details). |
| Artwork | Real Kavita covers, blurred and colour-sampled (Kavita stores each series' primary and secondary colour) for backdrops. Typographic heroes (a passage or your highlight in serif) instead of generated key art. AI key art may come later from the server, but nothing depends on it. No art is generated in Pencil. |
| TV's job | Companion plus reading on the TV. |
| Brand | No logo or "WordPerch" wordmark in the navigation. A small mark appears on the launch screen, pairing and settings. The mark is chosen from the exploration board. |
| AI | One live voice agent, reached from a mic icon at the end of the tab bar, a round mic button in heroes (it widens to "Ask about Dune" when focused), or the remote's mic button. No separate Ask pill by the avatar. Answers are generated UI built only from the WordPerch component set (OpenUI). Spoiler-safe: it only sees text before your bookmark. |
| Book preparation | When a book is added, the server reads it once with the AI and builds its X-Ray index (people, places, terms, events) with every fact tagged to the chapter where it is revealed. The player, X-Ray, Companion and Ask all read that index, so nothing is generated while you wait and nothing leaks past your bookmark. |
| Scope | TV first, then web and phone with the same tokens and components. |

## Design language

- **Canvas** 1920×1080, safe area 90 px left/right and 60 px top/bottom.
- **Colour** canvas `#0B0B0C`, raised `#1C1C1E`, high `#2C2C2E`, hairline `#FFFFFF14`. Text `#F5F5F7`, secondary `#A1A1A6`, tertiary `#6E6E73`. One accent, lamp-gold `#F4C26B`: reading progress, the reader's focus letter, the AI's "listening" and "new" markers. Focus is always white, never gold.
- **Type** Inter for interface text. A serif display face (Newsreader) for book titles, passages, quotes and notes. Display 120/88/64, title 34, body 26, caption 22. Nothing on the TV below 22 px.
- **Focus** focused tiles scale 1.06–1.08 with a lift shadow and show their title. Idle buttons are glass; focused ones are solid white with black text. Exactly one element is focused at a time.
- **Motion** 200–300 ms ease-out for focus, 400 ms backdrop crossfades, AI components fade and rise in as they stream. Reduced motion swaps scale for an outline.
- **Glass** only on controls over content: the nav, the reader controls, the Ask bar, toasts and menus.

v3.3 tightens these rules after a design review (see [REVIEW.md](REVIEW.md)):
- No tracked capital labels and no dot-separated metadata.
- Gold marks only the reading position.
- The voice orb takes the current book's cover colours.
- One focus style: text controls turn white, covers scale.
- Text is at least 24 px.
- Lists are rows, not card grids.

## Remote model

| Key | Everywhere | Notes |
| --- | --- | --- |
| D-pad | Moves focus | Rows keep focus pinned at the left after the first tile; vertical moves land on the nearest tile. |
| Select | Activates | Long-press opens the context menu for books, series, authors and notes. |
| Back | One level up, restoring the previous focus | Content to nav, nav to Home, Home does nothing (no accidental exit). In the reader: first press pauses, second press leaves. |
| Play/Pause | Resumes the current book from anywhere; toggles the reader | |
| Mic button | Opens Ask listening; on Search it dictates the query | Falls back to the paired phone's mic when the remote has none. |

The nav shows at the top of Home, Series, Authors and Library and slides away when focus enters content. Up from the first row brings it back.

## Information architecture

```
Launch → Find your library → Pair with phone → Who's reading?
   └→ Browse: Home · Series · Authors · Library · Search
         └→ Book ─┬─ Read on TV (Reader ⇄ Read along)
                  ├─ Chapters
                  ├─ Your notes (inside the book)
                  ├─ People & places (to your bookmark)
                  └─ Ask about this book
   Companion: shown automatically while you read elsewhere
   Ask: from anywhere (mic button or Ask pill)
   Profile → Switch reader · Settings
```

## Screens

1. **Launch, Find your library, Pair, Who's reading?** As in v3, with the new mark on launch and pairing. The cover mosaic stays.
2. **Home.**
   - Hero: the book in progress, with a typographic passage (your last highlight or the line you stopped at) in serif over the blurred cover, plus title, progress and **Continue reading · Catch up · Ask**.
   - Rows: *Continue reading* (all devices), *Since you last read* (recap, cast, your notes; built by the AI), *Your series* with series progress, *Recently added*.
   - The focused tile in a row widens Netflix-style and the hero crossfades to it.
3. **Series.** Shelves of series with "1 of 6" progress, a stack of covers per series and the next unread book. Select opens the series page: books in order, what's next, total time.
4. **Authors.** Portrait-style tiles (initials monogram on the author's colour when there's no photo), book counts. Select opens the author page: books you've read, in progress and unread.
5. **Library.** Cover grid with filters (All, Reading, Not started, Finished) and sort. Series and Authors moved to their own tabs.
6. **Book.** Header as v3 (badges, serif title, byline, synopsis, Resume / Start over / +). Below, a section bar that moves with the D-pad: **Chapters · Notes · People · Ask**.
   - *Chapters*: cards show note and highlight counts; unread ones show only number and length.
   - *Notes*: highlights and thoughts for this book grouped by chapter, each with its passage. Select opens a note; Go to passage opens the reader there.
   - *People*: characters and places to your bookmark.
   - *Ask*: suggested questions for this book.
7. **Reader.** Playing: black stage, one word, gold focus letter. Paused: glass controls (scrubber, Chapters, Speed, Text size, Read along, Hand off) plus a **notes strip** for this chapter and a **Capture** pill that saves the current sentence as a highlight, optionally with a spoken thought.
8. **Read along.** Apple Music Sing style lines over the dimmed cover.
9. **Companion.** While you read on another device, the TV shows "Reading on G2 · Chapter 7" and, updating as you go: who's in the scene, the place, your notes from earlier chapters, and the current sentence in serif. Select on the TV opens Ask about the current moment. Shown automatically while the reader's TV is awake and that profile is active; dismissable.
10. **Ask (the AI canvas).** See *Ask, the conversation* below. In short: Ask listens at the edge of the screen, the answer takes the stage, and short answers stay in a lower third.
    - *Organizing notes:* the agent proposes changes (tags, merges, themes, links across books) as a before-and-after view with **Accept all**, **Review one by one** and **Skip**. Nothing in the notebook changes without Accept.
11. **Search.** Left column: query field with a mic button, then a Space · Delete · Clear row, a 6×5 letter grid (a–z, apostrophe, hyphen, ampersand and a 123 toggle) and up to three suggestions that complete what you've typed. Right: results that update as you type, with scopes (Top, Books, Series, Authors, Notes) and a "more like this" row. Right from the grid's edge enters results; Left from the first result returns to the same grid row. Holding the remote's mic dictates the query; the grid dims while listening.
12. **Profile and settings.** The profile button opens a short menu: Switch reader, Settings, Sign out. Switch reader opens a second step listing the readers, with the current one ticked and Add reader at the end; Back returns to the menu. Settings covers speed and text defaults, Companion on/off, voice input source, server, about (with the mark).
13. **States.** Server unreachable, library offline, empty library, Ask unavailable (local model offline), voice not heard, expired session.

## Notes: what they're for

Notes only earn their place if they help you **remember, understand and come back to** a book. Raw highlights in a list don't do that. The loop:

1. **Capture without leaving the flow.** In the reader, one press of Capture saves the current sentence. Pressing the mic adds a spoken thought. A question ("why does he trust Duncan?") is saved as a *question*, not a note.
2. **Debrief at the end of each chapter.** A 60-second voice conversation, offered, never forced: three moments from the chapter, the notes you took, and one question back to you. What you say becomes a note in your words. Skip with Back.
3. **The notebook writes itself.** Each book's Notes section is organized by the agent into:
   - *Themes:* your notes grouped by idea, each with a two-line synthesis.
   - *Questions:* things you asked. When the answer is revealed in a later chapter, the question is quietly marked "answered in Chapter 9" after you reach it, never before.
   - *Quotes:* highlights in serif, ready to share or export.
   - *People:* your notes attached to X-Ray people.
   - *Words:* words you paused on and looked up.
4. **Ask composes views on demand (OpenUI).** "Everything about Paul's visions", "a study sheet for Chapters 1–7", "compare Jessica and Paul" each become a generated screen made of WordPerch components (timeline, compare, quote wall, study sheet), built from your notes and the X-Ray index. Any view can be pinned to the book's notebook.
5. **Leave with it.** Export a book's notebook as Markdown (Obsidian-friendly) to the paired phone or a server folder.

The agent never edits your words. Organizing changes structure (tags, groups, links, merges), and those changes are shown before they happen.

## X-Ray

Inspired by Prime Video and Kindle X-Ray, built from the preparation index:

- **Pause on any word.** The paused sentence comes up in serif with the paused word highlighted. If the word is a person, place or term, its card opens: who or what it is (as of your bookmark), first mention, a mentions bar across the chapters you've read, and your notes about it.
- **In this passage.** Down from the controls opens the X-Ray strip: people, places and terms in the current scene. Select opens the full card; the agent can take it from there.
- **Spoiler shield.** Every fact shows only once its chapter is behind you. The shield is shown as a small gold badge, and can't be turned off from the TV.
- **Book page** shows a small "X-Ray 62%" chip beside Resume and Start over while the index is being built. Selecting it opens a short card: "You can start reading now", with the percentage and a progress bar. Back closes it. The chip disappears once X-Ray is ready.

## Ask, the conversation

v3.4 replaces the full-screen orb session. Modelled on how voice assistants moved in 2025–26 (ChatGPT voice moving into the chat with live transcripts and inline visuals, Gemini Live shrinking to a pill, Alexa+ answering in a lower third on Fire TV), Ask stays out of the way while you talk and gives the answer the whole stage.

| State | What you see | Board |
|---|---|---|
| Listening | A warm glow along the bottom edge, the orb small at bottom left, "Asking about Dune, up to Chapter 7" and your words appearing live in serif. What you were doing stays visible above. | 1 Listening |
| Thinking | The screen behind recedes (scaled back, blurred, dimmed). Your question moves to the top and the answer's layout appears as empty shapes. One line says what Ask is doing ("Looking through Chapters 1 to 7"). | 2 Thinking |
| Answering | Parts fill in as they stream. The voice says about two sentences, shown as a caption beside the orb; the screen holds the detail. Parts that aren't ready yet keep their place. | 3 Answering |
| Ready | The answer is complete and focusable. Ask is still listening, and offers three follow-ups. Actions are buttons. | 4 Ready |
| Follow-up | Earlier turns fold into one "Earlier: …" chip at the top; the new answer takes the stage. | 5 Follow-up |
| Quick answer | A word, a name or a date stays in the lower third over the book, with Back to reading focused and Tell me more to expand. | Quick answer |

Rules:

- **The answer chooses its size once.** Short answers stay in the lower third; rich ones expand once to the full screen. Nothing jumps after that.
- **The voice summarises; the screen holds the detail.** About two sentences spoken, captioned next to the orb.
- **Interrupting is free.** Talking over Ask stops the voice and it listens; the screen stays. Select stops the voice and keeps the answer. Back ends the conversation and returns you exactly where you were. Up and Down scroll a long answer; focus lands only on finished parts.
- **The mic closes after 8 seconds of silence.** The answer stays.
- **Saving and changes are always buttons**, never voice.
- **One orb, small.** 80 px at bottom left, coloured from the book's cover. It is the only sign Ask is active; there is no separate mute screen. Mute sits at bottom right while Ask is speaking.
- **Spoiler-safe by default.** Every answer is scoped to your bookmark and says so once ("Only people you've met by Chapter 7").

Orb states: idle (slow breathing), listening (level dots react to your voice), thinking (a trail circling), speaking (rings pulse with the voice).

## Generative UI: what Ask can build (OpenUI)

OpenUI lets the model write a short streaming layout that may only use components we register (with typed props), then renders it progressively: the frame first, the details as they arrive. Generated UI can hold buttons, choices and forms; their actions either continue the conversation or call our own tools. There are renderers for React (our TV web client) and Jetpack Compose, so the same component kit can later run natively on Android TV.

**Fixed versus generated.** Navigation, the reader, search, settings and onboarding stay hand-designed. Everything that depends on *your* reading is generated from the kit:

| Surface | What gets built | Interactive parts |
| --- | --- | --- |
| Home, "For tonight" | A row tailored to now: "25 minutes: finish Chapter 8", a recap if it's been a while, a question you can now answer | Start, dismiss |
| Catch up | A recap sequence for the chapters behind you | Play passage, next |
| X-Ray card | Person, place or term as of your bookmark, mentions bar, your notes | Ask, add note, read first mention |
| Debrief | Moments, your notes, one question | Spoken answer saved as a note |
| Quiz and flashcards | Questions from what you've read, D-pad friendly choices | Answer, reveal, retry missed |
| Study sheet | One page for a range of chapters | Pin, export |
| Compare | Two people, places or ideas side by side | Swap, ask why |
| Relationship map and family tree | Who is connected to whom, to your bookmark | Focus a person, open their card |
| Timeline | Moments and your notes across chapters | Jump to passage |
| Explain this passage | The paused passage with terms annotated in place | Open a term, save the explanation |
| Library answers | "Unread science fiction under 10 hours" as a shelf | Open book, add to Up next |
| Reading insights | "How did I read this month?" as a calm chart | Change range |
| Reading plan | "Finish Dune by Sunday" as a day-by-day plan | Set reminders |
| Series and author guides | Reading order, what's next, where you stopped | Start next |
| Settings by voice | "Bigger text and a bit slower" as a confirm card with the new values | Apply, undo |

**Tools the agent may call** (OpenUI `Query` and `Mutation`, all spoiler-gated on the server): read the X-Ray index, your notes and questions, progress and library; save or tag a note, pin a view, set a reminder, change a reading setting, open the reader at a passage. Every change shows a confirm card first.

**Rules for generated screens.** One idea per screen, built on the same grid as the hand-made screens, at most two focusable rows, every component carries its source (chapter, passage, note) so Select can open the text. If the model produces something invalid, the renderer drops that part and the agent is asked to repair it.

### More of what OpenUI can do (v3.6)

Reviewed against OpenUI 1.0–1.3 (Oct–Dec 2026). Each of these has a board.

| Capability | WordPerch screen |
|---|---|
| Reactive `$variables` bound to an input, re-running a `Query` without the model | **Spoiler horizon.** A chapter slider under a character card; Left and Right show what you knew by each chapter, up to your bookmark (gold). Facts beyond the selected chapter dim; facts beyond the bookmark never load. |
| Tabs, with one shared variable | **Everything about X.** Overview, Timeline, Relationships, Quotes, Your notes. Down enters the panel. The tab doesn't follow the stream: focus stays where you put it. |
| Forms: chips, option cards, slider, validation | **Quiz setup**, reading-plan setup. Large single-column controls; no keyboard. Chosen chips show a check; the focused control is white. |
| Edit mode (`mergeStatements`) | **Refine in place.** "Add Thufir too" adds a column with placeholders; nothing else moves and focus stays put. |
| `dataSources()` provenance | **Where this comes from.** Info on any fact opens a side sheet of the passages and notes behind it; Select jumps to the page. |
| `Query(..., refreshSecs)` and defaults while loading | **Live answers.** "Updates as you read": today's bar grows; days ahead are dashed outlines. |
| `onError` codes, repair loop | **A part that didn't draw.** A dashed tile with Try again and Show as a list; the rest of the answer stays usable. One silent repair attempt happens first. |
| Message protocol with form state; live artifacts | **Pinned views** in the notebook. Live pins redraw to your bookmark; saved ones stay as they were. |

Implementation notes from the review:
- OpenUI's Kotlin renderer (1.3, Dec 2026) is Android-only today, with no D-pad focus support. Focus order, restoration and scrolling live in our composables, and the default dimmed loading overlay is replaced by our own.
- OpenUI only reports streaming for the whole message, so we need our own "this part is finished" signal before a part can take focus.
- Spoiler gating and write confirmation are enforced in the tool handlers, not trusted to the model.
- Props are positional: never reorder a component's parameters once answers are saved.

## Profile and settings

- **Profile menu:** Select on the avatar opens a glass panel: you (name, what you're reading, this week's reading time), other readers to switch to, Settings and Sign out.
- **Settings:** tvOS-style, categories on the left and options on the right: Reading, Voice and Ask, Notes and export, X-Ray and spoilers, Companion, Library and server, Account, About.
- **Sign out:** a confirmation sheet that says what happens ("Your notes and progress stay safe on your server"). Options: Sign out, Switch reader instead, Cancel. Signing out returns to Who's reading, or to Pair with phone when no readers remain.

## Interactions to design in Pencil

Each gets an interaction board: numbered frames or annotated focus paths.

- **Focus map** for Home: nav, hero buttons, each row, and where Up/Down/Back land.
- **Row focus**: idle row, focused tile widened with details, hero crossfade.
- **Context menu** (long-press Select on a book): Resume, Go to book, Add to notes, Mark finished, Remove from Continue reading.
- **Back stack**: Book → Home restores the same tile; reader double-Back.
- **Voice search**: mic focused, listening (waveform and live words), results.
- **Ask flow**: mic press → listening → composing → answer with Save → follow-up.
- **Capture in the reader**: pause → Capture → toast "Saved to Chapter 7 notes".
- **Toasts and confirmations**: glass, bottom centre, 3 s, no focus steal.

## Acceptance before implementation

- Every screen and interaction above exists as a 1920×1080 board in Pencil with its focused state and its empty and error states.
- Reviewed by the owner at couch distance (exported frames on the Sony).
- Focus order and Back behaviour are written for each screen.
- A small OpenUI test renders three WordPerch components from the local Ollama model inside the TV client on the Sony before the AI canvas is built.
- Only then is it built into the Astryx theme and the TV client, and verified on the Sony and the emulator.
