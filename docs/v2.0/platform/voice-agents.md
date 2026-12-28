# Voice agents

**Decision record for [#311](https://github.com/StevenBuglione/wordperch/issues/311), part of
[#308](https://github.com/StevenBuglione/wordperch/issues/308). December 21, 2026.**

Talk is a live voice conversation about the passage on the reader's screen. A **voice agent** is what the reader talks
with. WordPerch has one contract for all of them, so the screens, consent, limits and receipts don't depend on which one
answers.

## Four ways to add one

| Way | Who supplies it | What it needs |
| --- | --- | --- |
| **A harness with its own voice**, such as Codex | A [harness plugin](harness-contract.md) whose program can hold a conversation | The reader's sign-in to that program |
| **A program that talks only in its own terminal**, such as Antigravity | A harness plugin with a [`terminal`](harness-contract.md#a-program-that-talks-only-in-its-terminal) part. It may be limited to the owner's account. | The reader's sign-in to that program |
| **The owner's voice service** | The owner enters an address, an optional key, a model and voices under Admin › AI and X-Ray › Live voice | A service that speaks the common realtime events over a WebSocket, whether at home or online |
| **A voice agent plugin** | A plugin that translates another format | The owner approves it and enters its service's address |

The common realtime format is itself a plugin, [`wordperch-plugins/plugins/wordperch-realtime`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-realtime),
listed under Plugins as **Your own voice service**. Connecting a service installs it first, in the same flow. While it is
turned off or removed, live voice through that service stops and Live voice says why. The address, key, model and voices
are kept. So the last two ways are the same code path, and another plugin is only needed for another format.

## The contract

- **For the server:** `VoiceAgent` in [`crates/voice-api`](../../../crates/voice-api). An agent says who it is, where
  the audio goes, what it can do and why it can't be used now. It opens one `Talking` for each conversation.
- **For plugins:** the `conversation` operation of [`harness.wit`](../../../plugins/wit/harness.wit). It uses the same
  words as every harness: `audio`, `text`, `interrupt` and `stop` in; `heard`, `answer`, `audio`, `proposed`, `work`, `reasoning` and `ended`
  out.
- **When the reader starts talking,** the agent sends a `heard` piece for a new turn before anything of its next answer.
  If it knows that before it has any words, the piece is empty and isn't the last. That is all a live conversation needs
  to be interrupted, and agents written before live conversations still fit: their first words begin the turn.
- **Shared checks:** `voice_agent_checks!` runs thirteen checks against any agent. A plugin runs them on its translator and
  a pretend service with `voice_agent_contract!`, and `wordperch-plugin test` refuses a voice plugin that doesn't.
  [`crates/server/tests/intelligence_voice`](../../../crates/server/tests/intelligence_voice/agents.rs) runs them for
  Codex Talk, the owner's service and the sample plugin, each with a stand-in.

Audio is 24 kHz, 16-bit, mono, little-endian PCM both ways. An agent that uses another format converts it.

### What a plugin declares

A `voice-agent` plugin's manifest has a `voice` part:

| Field | Meaning |
| --- | --- |
| `path` | The path added to the owner's address, such as `realtime` |
| `provider` | Who provides the voice, such as the company's name. Agents from one provider are listed together. |
| `agents` | The agents the provider offers, when there is more than one. Each has an `id`, sent in `modelQuery`, and a `name`. Each reader picks their own. |
| `modelQuery` | The query field that carries the picked agent's `id`, or the owner's `model` setting when no agents are listed |
| `languages` | Language tags. Leave it out if the agent takes any language. |
| `voices` | Voices the reader can pick, up to 200. Each has an `id`, a `name` and, if known, a `language` and a short `description`. |
| `typed` | Whether it takes typed questions |
| `interrupts` | Whether the reader can talk over an answer: the service listens while it speaks. Without it WordPerch keeps the microphone from the agent until each answer is over. |
| `actions` | Actions it may propose, from the [fixed list](#spoken-actions). In `protocol`, `$action` stands for any of those names. |
| `thinking` | What it shows of the work behind a spoken question: `FULL`, `SUMMARY` or `STEPS`. Without it, `STEPS`. Needs `"apiMinor": 3`. See [the work behind an answer](#the-work-behind-an-answer). |
| `opens` | Whether it can speak first: a typed line sent before the reader has said anything is answered aloud. Needs `typed` and `"apiMinor": 7`. See [a conversation with a purpose](#a-conversation-with-a-purpose). |
| `protocol` | The shape of every message it may write |

The app shows only what the agent declares. Without `typed` there is no text field and pictures
take no taps that would need words. Without voices there is no voice list. Stop is always there, because WordPerch silences an answer itself.

An agent program that also talks, such as Codex, lists its voices in the `voices` field of its `harness` part. The picked
voice's `id` takes the place of `$voice` in the `conversation` arguments. An argument group with `$voice` is left out when
the manifest lists no voices, and a voice the manifest doesn't list never reaches the command line. A program that takes
its voice from a settings file has `$voice` as a whole value in its [`terminal.files`](harness-contract.md) instead,
which needs `"apiMinor": 4`. Without a voice that field is left out.

An agent that lists voices is always opened with one: the reader's pick or, without one, the first in its list. A saved
voice that is no longer listed gives way to that first voice too. Talks, samples and the owner's test all use this rule,
so put the voice you want readers to meet first. `GET /api/v2/me/voice/agents` names it in `voice`. An agent that lists no
voices speaks in its own, and `voice` is then absent.

[`plugins/samples/hello-talk`](../../../plugins/samples/hello-talk) is a complete sample. It uses only the SDK, speaks a
small format of its own and offers two agents.

## What WordPerch keeps

- **The connection and the key.** WordPerch opens the WebSocket. The plugin has no imports, so it can't reach the
  network, and it never sees the key. The key goes only in the handshake's `Authorization` header. It is sealed in the
  database and never logged. If a service repeats the key in a message, that message is never shown.
- **The address rules.** They are the rules for a speech service: `wss://` anywhere, or `ws://` for an address on the
  owner's own network. Redirects aren't followed.
- **What a plugin may send.** WordPerch checks each message against the shapes in the manifest and ends the talk on any
  other.
- **Trust.** Plugins that WordPerch hasn't reviewed need the owner's developer setting, like any other plugin. A voice
  plugin may ask only for `network:service` and `text:read`.
- **The book.** The server takes the passage from its own copy, only as far as the reader has read.
  The page on the screen counts as read once it is turned, so a talk opened there starts with the text just before it.
  In a book nobody has started, it starts without any text. Where the reader is never stops a talk. A book the reader
  keeps private from AI is refused. A talk about another book, or about none, gets
  [nothing about it](../intelligence/book-space.md#books-private-from-ai).
- **Listening.** Audio passes only after the reader chooses Speak. In a [live conversation](#a-live-conversation) it then
  passes until Mute, End, leaving, the background or a lost connection. For an older app, Speak opens one window that
  lasts until the sentence is heard, Stop, or 30 seconds. A talk ends after 3 idle minutes or 15 minutes in all.
- **Records.** The receipt has the agent, the destination and the start and end times. Audio is never stored. The words of
  a live conversation are [saved in the reader's chat](#the-words-are-saved-in-the-chat). A talk through an older app isn't
  saved at all.
- **Actions.** An agent only asks for them. The server decides, and the app or the server does them. See
  [Spoken actions](#spoken-actions).

## The language of a talk

The app sends its own language in `open`. The server names it in what every voice and every agent behind a voice is told
("The reader uses WordPerch in English, so speak English until they use another language"), then asks them to answer in
the language of the reader's latest words, spoken or typed, and to change when the reader does. A language the reader
asks for wins. The book's language, its title, a passage, a tool's result and an earlier answer never decide. Nor do
the server's own notes in a talk, which are always in English: what the reader did on the screen, where they talked over
an answer, a picture that couldn't be shown, or the line that has the voice offer to go on after a silence. The words
are in [`voice/tongue.rs`](../../../crates/intelligence/src/voice/tongue.rs), and the same ones reach a call with
ChatGPT, a plugin's voice, the owner's service and the agent that draws the pictures. A talk opened without a language
starts in English if the voice can't tell.

## Spoken actions

A reader can ask for nine things by voice. The list is fixed in the plugin SDK (`ACTIONS`). An agent can't add to it.

| Name | English | Spanish | What happens |
| --- | --- | --- | --- |
| `pause` | “Pause”, “Stop reading” | “Pausa”, “Deja de leer” | The app stops reading aloud. |
| `continue` | “Continue”, “Keep reading” | “Continúa”, “Sigue leyendo” | The app reads aloud from here. The microphone closes first and the talk ends, so it never hears the book. |
| `back` | “Go back two paragraphs” | “Retrocede dos párrafos” | Back that many passages, across chapters |
| `forward` | “Skip a paragraph” | “Avanza un párrafo” | Forward that many passages |
| `chapter` | “Go to chapter three”, “Next chapter” | “Ve al capítulo tres” | To the chapter the book prints that number for. Where the chapters have only names, nothing moves: `unclear` has the reason `only_named`, the app says so and offers **Contents**. In a book without any contents, the chapter its screens call by that number. |
| `return` | “Back to where I was” | “Vuelve a donde estaba” | To the place before the last move |
| `bookmark` | “Bookmark this” | “Marca esto” | A bookmark at the reader's place |
| `note` | “Note that Mara lied” | “Anota que Mara mintió” | Shows the note and its passage. A yes saves it. |
| `undo` | “Undo that”, “Remove that note” | “Deshaz eso”, “Borra esa nota” | Takes back the last move, bookmark or note of this talk |

All the accepted wordings are in [`phrases.rs`](../../../crates/intelligence/src/voice/commands/phrases.rs).

### One implementation, two ways in

Every action is done by the talk's session, in
[`voice/session/acting.rs`](../../../crates/intelligence/src/voice/session/acting.rs). It is reached in two ways:

- **As a WordPerch tool.** An agent, behind the voice or answering typed messages, calls one of nine
  [MCP tools](mcp.md#acting-for-the-reader) with arguments the server checks. This is the main way. The agent
  understands the request, and WordPerch checks it.
- **The fast path.** A voice with no agent behind it can't call tools. It proposes one of the nine names, and the
  server reads the target from the reader's words. The table above lists the wording it knows.

A voice that hands its work to an agent says so in `Abilities.hands_off`. WordPerch then ignores proposals, so nothing
is asked for twice, and its prompt tells the voice to pass requests on and never to say something is done before the
agent does. The agent's tools are opened with `Turn.spoken`, so the evidence is what the reader just said.

For Codex, the agent's instructions and the brief about the reader's place go once, in `baseInstructions`. Its
`realtimeStartInstructions` holds one short sentence, because Codex refuses a call when that field passes about 32 KB,
which a brief in Cyrillic or Japanese could.

A voice that uses WordPerch's tools itself, such as Antigravity's, says so in `Abilities.tools`. It gets the agent's own
instructions instead, and WordPerch ignores its proposals too. It reports no work of its own, so a question starts when
the reader's words arrive and ends with the answer. Each question gets a fresh tool budget, and lets the voice draw again
after a stop. Only words the reader said count: silence, noise, an unheard turn and the voice's own speech don't, and
neither do more words for the same turn (`Questions` in `harness-api`).
The whole call has limits no question resets: 300 tool calls and 1,200,000 characters.

Both kinds are opened the same way: `VoiceAgent::open` takes a `Behind`, which holds the book, the chat, the talk's id and
the live tools (pictures and questions). A sample or a connection test has no `Behind`.

An agent may act on wording outside the table. If the reader's words match the table, their words decide the target, not
the agent's arguments. If the target isn't in their words, as in “the chapter with the storm”, or they only said
“yes” to something the agent offered, WordPerch asks on the screen first.

**Two keys.** An action happens only when both agree:

1. The agent asks for it, by tool or by name, for the reader's latest finished sentence.
2. The reader's own words, as the server heard them, clearly ask for that same action.

So nothing in a book, a note or an answer can start one. A note holds only words the reader said. A sentence that is
unfinished, negated or out of date does nothing. On the fast path, one that doesn't fit gets `unclear` and the app asks.
An agent is told what is unclear and asks for itself. If it counts through `list_chapters` to a number the reader said, the reader's number decides. Adding “and start reading” to a move is the only way a move starts playback.

**Before anything happens** the server checks that the reader is still signed in, that this is their newest talk, that
the book isn't private and that its edition hasn't changed. A move past what the reader has read asks first, with
`ahead` in the `question`.

**Moves** are done by the app. The server sends `action` with an `id` and a `place`. The app moves and answers
`performed` with where the reader really is. Only then does the server send `outcome`, and the app shows **Back to where
you were**. A request that was interrupted first is reported as not done.

**Notes and bookmarks** are written by the server, with a receipt in the same transaction, and read back before
`outcome` says `saved`. The app never says so earlier. If the connection drops after a yes, the app looks up the receipt
and never sends the note again.

- Undo works by voice during the talk, and by touch for an hour. It removes only that note or bookmark. If the note was
  edited since, on any device, it is kept.
- A bookmark that was already there is reported as `already` and can't be undone.
- Receipts hold ids and times, never words. They are deleted after a day, or with the book.

The talk stays about the passage it opened with, even after a move.

**In a [live conversation](#a-live-conversation)** the same rules hold with the microphone open:

- **Talking over it.** A command that has started happens once, whatever the reader says over it. If the agent proposes it
  only after the reader has said something else, it is out of date and does nothing.
- **False starts.** A noise without words cancels nothing and answers no question. Late words of an older turn start
  nothing.
- **Reading aloud.** Before the app starts to read, it sends `mute` and `cancel`. When the server confirms, the
  conversation ends. If reading doesn't start, the conversation stays open and muted. Choosing Speak or Unmute pauses the
  reading first.
- **Moves** without reading aloud keep the conversation open.
- **Muted** means that no command is heard. A sentence finished before Mute still counts.
- **Ending** a conversation without a command never changes the reading position.

An app must send `tracked: true` in `open` to get all this. Older apps are offered only `bookmark`, which they save
themselves, and tools can't act in them. **Codex Talk proposes nothing.** It acts through
[the agent behind it](../intelligence/live-show.md).

### One request, one turn

Requests are kept in the order the server gets them, never by the clock
([`voice/session/order.rs`](../../../crates/intelligence/src/voice/session/order.rs)):

- **Typed.** The server notes the reader's place as the message arrives, before the agent starts. A note or bookmark goes
  there, even if the reader has moved since. If the talk didn't see the message arrive, or a move was under way, the
  answer is `voice_unclear_passage`.
- **Spoken.** A tool call belongs to the agent's turn it was made in. An agent that reports its work can act only while it
  works, so a call left over from the turn before does nothing. Without such reports, a call counts only if the reader
  has said nothing new since it reached the server.
- **Undo** takes back only what was there when the reader asked, or what the same request did. While a move is under way
  it is `unclear`. While a question is on the screen, it drops that question and nothing else.
- **Moving, pausing and reading on.** Once a newer request has done one of these, an older one can't.
- **A spoken yes** answers only a question that was on the screen when the reader began to speak. An older request never
  replaces the question of a newer one.

## Consent

The reader sees the agent's name and where their voice goes before a talk opens. The owner's service has no name of its
own, so it is called "Home voice". Its address appears only where the screen says where the voice goes. For the owner's
service and for plugins they must agree first. The agreement covers one destination: a new address asks again. They can
take it back under **Voice options**. Codex needs no second question, because the reader signed in to that account
themselves. The screen still names it and says where the audio goes.

Readers set Talk up in **Settings › Voice and chats**, and can change it under **Voice options** during a talk:

- **Talk about your book** turns Talk on or off. When it is off, the server refuses every talk, from any device.
- **Voice agent** lists the agents by provider. An agent that needs an AI account offers to connect it there.

Readers swipe through an agent's voices and can hear each one. The voice they stop on is saved, on the server for each
agent, so it applies on every device. An agent that still needs the reader's agreement saves the voice with that agreement.

`POST /api/v2/me/voice/agents/{agent}/sample` returns a short sentence in the asked voice and language, as 24 kHz PCM. An
agent that takes typed questions offers samples. The server opens a talk with no book, asks for one fixed sentence and
closes it. A sample:

- needs the same agreement as a talk, because the agent is told to speak, and is refused while Talk is off;
- respects the reader's AI limits, and one reader can ask for one new sample at a time;
- is kept in memory only, up to 24 MB in all, so hearing a voice again costs nothing until the server restarts;
- has no receipt. Receipts belong to a book, and a sample sends no book, passage or recording.

Until a reader picks an agent they get the owner's choice, or the first one that is ready.

## A live conversation

**Decision record for [#319](https://github.com/StevenBuglione/wordperch/issues/319). December 22, 2026.**

One press of Speak starts a conversation, not a question. The microphone stays open across turns, and the reader
interrupts by talking.

An app asks for it with `live` in `open`, and the server answers `live` in `connected`. An app or a server without it
keeps the one-question windows above.

| Message | From | Meaning |
| --- | --- | --- |
| `listen` | App | The microphone is open, until `mute` |
| `mute` | App | The microphone is closed. The answer goes on. The server gives the agent a second of silence, so a sentence that was cut off is still answered. `fault` is a short code when the microphone failed instead of being muted. Otherwise `why` says what closed it. The server logs either one. |
| `cancel` | App | Silence this answer. The microphone stays open. |
| `speech` | Server | The reader started turn `turn`. Every answer up to `answer` is over. |
| `missed` | Server | The reader spoke, and for 8 seconds nothing came of it: no turn, answer or tool. The app asks them to say it again. |
| `heard` | Server | Carries its `turn`, because the words of one turn can arrive after the next has started. An empty last one is a false start. `cut` marks a line that may be only the start of the question; see below. |

### A conversation with a purpose

A call can start for a reason ([#371](https://github.com/StevenBuglione/wordperch/issues/371)). The app names it in
`purpose` in `open`, with `href` and `offset` at the reader's saved place:

| `purpose` | What happens |
| --- | --- |
| `catchUp` | A spoken recap of 20 to 30 seconds: where they are, how they got there and what is still unresolved. Then one question, whether to go on reading. |
| `remember` | The voice asks what the reader remembers and listens. It says what they had right and adds at most two things they left out or mixed up. |

**Before the tap.** `GET /api/v2/me/voice?book=ID` lists the `purposes` that can start for that book. There are none when
there is no usable voice, the book is private from AI, its text isn't ready or nothing of it was read. A reader who still
has to agree to the voice gets the list, and the usual `voice_consent_required`. If something changes before the tap, the
call is refused with `denied` before any agent is contacted: `voice_purpose_unknown`, `nothing_read_yet`,
`book_not_prepared`, `book_private` or one of the refusals every call has.

**Who begins.** `speaksFirst` says it, beside `purposes`, for each voice in the list, and always in `connected` when a
purpose was asked for.

- `true`: the voice declares `opens`. WordPerch sends it one typed line of its own, such as “The reader tapped
  ‘Catch me up’”. The answer comes with no `heard` before it. The line is never a caption or a message in the chat, and no
  model that goes on with the chat gets it. When a service writes the line down as the reader's words, the server drops
  it. A test proves each of these (`catching_up.rs`).
- `false`: the call starts the same way, and the reader has the first word. The app shows them what to say, such as
  “Catch me up”. The voice has the recap ready. An installed plugin that knows nothing of `opens` works this way too.

**What the recap is made from.** Only the reader's confirmed reading, up to the saved place: the last words they read, the
start and the end of up to four chapters finished in the last sitting, and the names met so far. Confirmed reading stops
at the first gap, so after a skipped chapter the recap covers only what came before it, and says so. The server writes
this in memory before it opens the voice, and no other model is asked. The agent is told never to hint at anything later.

**Interruptions.** The agent answers, then goes back to the story in a new sentence without starting over. When the app
says with `played` that an answer was cut, the agent gets the last words that were heard, silently. ChatGPT's voice can't
be told anything without answering it aloud, so there only the agent behind the voice gets them.

**How it ends.** The agent has two more tools in such a call: `go_on_reading` and `end_conversation`. The first needs the
reader's own yes, as [every action does](#one-implementation-two-ways-in). A voice that can only propose uses `continue`.
A yes or no to a question on the screen, such as whether to save a note, answers only that question. It never ends the
conversation or starts the reading.

| `ended.reason` | What the app does |
| --- | --- |
| `reading` | Closes the microphone, silences what is left of the voice, and reads aloud from `place` |
| `finished` | Nothing plays, and the book is there |

A call that began on Home opens the book first. It then reads aloud from exactly that place: the usual step back of a few
sentences after a long break is left out, because the reader has just heard the recap. A book with a recording opens the
recording at its own place.

About 10 seconds of silence after the closing question end the call with `finished`. A voice that forgot to ask gets one
line asking it to offer, and only once. With `remember`, the first question gets 20 seconds. A voice that takes no typed
line can't be reminded, so without a closing question it gets 20 seconds too. Silence never starts the book, and nothing
ends this way while the microphone is closed, the agent works or a question is on the screen.

### Ready before the call

ChatGPT's voice runs in a sandbox with a home folder of its own, made fresh for each call. Making it takes close to half of the opening, and it depends on nothing in the call. So the server makes it a little early:

- when Talk comes on screen in a chat, and again when a finger touches it (`POST /api/v2/me/voice/ready`). Asking again while one is ready changes nothing, and
- as soon as a call's connection has been checked, while its place and chat are looked up.

What is made early is the empty home, the network, the proxy and the tools bridge. The program doesn't start. The home holds no sign-in, no tools token is made, nothing is sent to OpenAI, and none of the reader's allowance is used. Those still wait for the call.

Nothing is made for a reader who couldn't call right now: Talk is off, they haven't agreed, the voice is the owner's alone, it is switched off, or they are signed out. There is at most one home per reader, shared with [a chat that opens](../intelligence/providers.md#ready-before-the-first-question). One call or answer uses it, and it goes with that. An unused one goes after two minutes, or at once when the reader signs out or starts another Codex task that takes it. If it can't be filled, the call makes another.

The log has one line for each opening, `a call with ChatGPT opened`, with the time spent on the tools, the container, the program and the sound.

### Talking over an answer

1. The agent reports that the reader started talking.
2. The server drops the rest of that answer and sends `speech`.
3. The app silences the speaker, empties its queue and drops anything with that answer's number or a lower one. A
   `speaking` message with the number comes before an answer's sound, so late sound can be recognized.
4. The app keeps only the words that had been heard, by how much of the sound had played, and marks the line stopped.
5. The agent is told the same, if its format allows. The realtime translator sends `conversation.item.truncate`. It has no
   word from the device about playback, so it uses the microphone's own sound as its clock.

A false start silences the answer and goes back to listening. If the agent goes on talking, that is a new answer with a
new number.

Stop, Mute and typing work at any time. Typing over an answer stops it first. An agent without `interrupts` gets no sound
from the microphone while it answers. Both the server and the app hold it back, so it never hears itself.

### A question that arrives in pieces

Antigravity's program hands a question over as soon as its voice does, so the reader's line may stop after "Who is the".
It writes no fuller line during the call. For a voice that hands its words over like this (`Abilities.speaks_last`), the
server marks a line with `cut` when it has fewer than four words and no closing mark. "Who is the" is marked. "Why?" and
"What happens?" aren't. A longer line can still lack its beginning or end, and nothing shows that, so it is not marked.

The app never shows a marked line. It shows that the voice is looking, and then the answer. The saved chat keeps the words
with "…" after them.

While the agent works, the line that says what it is doing stays until the answer, also over a picture and after the voice
has said that it will look. The new question is written over the picture, which dims.

### The work behind an answer

An app that sends `thinks` in `open`, together with `live`, gets what the agent does while the reader waits for a spoken
answer ([#218](https://github.com/StevenBuglione/wordperch/issues/218)). The server answers `thinks` in `connected`. An app
that doesn't ask gets the same messages as before.

| Message | Meaning |
| --- | --- |
| `thinking` | The next words of the agent's thinking: `text`, and `source`, which is `raw` or `summary` |
| `step` | A tool the agent uses, in `call`, in the same form as a [`tool_call` part](../intelligence/ai-tasks.md). It is sent when the call starts and again when it ends. |

- An agent that shares no words still sends its steps.
- Thinking passes only while the agent works. Talking over it, Stop, typing and the end of the call finish it at once.
- It is never spoken, and never part of `answer`.
- It is checked against [the reader's place](../intelligence/ai-tasks.md#thinking-and-the-readers-place), like a typed answer's.
- It is saved in the chat with the steps, in the order they happened, before the words of the answer they led to. If the reader interrupts, what was shown is kept.

On a phone, the call screen shows this as one line under the question. Opening it moves the orb to its corner and the question to the top, and a picture steps aside. It closes when the answer starts. `Conversation.sharesWork` says whether the server agreed to `thinks`. Without it, the call screen looks as it did before.

### A suggested change on the screen

An app that sends `cards` in `open`, together with `live`, can show
[a suggested change to a helper](creations.md#changing-one-by-talking). The server answers `cards` in `connected` when the reader
has a helper to change. An app that doesn't ask gets the same messages as before, and its agent has no tools for helpers.

| Message | Meaning |
| --- | --- |
| `card` | A card for the reader to answer by hand, in `card`, in the same form as a `card` part of a saved message. A later one takes the place of the one before. |

Nothing the reader says answers a card. The app sends the reader's press to the helper's own address, as from a chat.

### Turn-taking

There is no setting. Each agent decides when a turn is over, with the most natural mode it says it has:

- **The owner's service.** WordPerch reads the service's first message. If it uses `semantic_vad`, WordPerch asks for
  `semantic_vad` with `eagerness` `auto`. Otherwise it asks for `server_vad`. Both have `create_response` and
  `interrupt_response` on. A service with the older session shape gets those two only if it listed them itself.
- **Codex Talk.** The voice model listens while it speaks and decides for itself. Codex 0.177.4 has no setting for turn
  detection, eagerness or interruption, and no event for the start of speech. See
  [the operator's voice](../intelligence/providers.md#the-operators-voice).

### Echo

Each device removes the answer from what the microphone hears, reduces noise and evens out the level:

| Device | How | Where the answer plays |
| --- | --- | --- |
| Browser | `echoCancellation`, `noiseSuppression` and `autoGainControl` | The browser's output |
| iPhone and iPad | One `AVAudioEngine` for both directions, with voice processing and the `voiceChat` mode | Headphones or Bluetooth if connected, otherwise the loudspeaker |
| Android | The voice communication source, mode and output, with the device's echo, noise and gain effects when it has them | Bluetooth, then wired headphones, then the loudspeaker |

The previous audio settings come back when the conversation ends, so reading aloud sounds as it did. A phone call or
another app that takes the microphone mutes the conversation.

On December 27, 2026 an Android 16 emulator showed what Android itself decides, with the app of bf71e094c and a made-up
voice service that answers with silence ([how to run it](../../contributing/flutter-client.md#a-call-in-the-android-app)).
The call opens one microphone, the one Android filters for conversations, and only after Start talking. It stays open
during an answer. Mute closes it, Unmute opens it, and End closes both. The same passed with TalkBack, by swiping and
double-tapping. An answer folds the buttons away for TalkBack too. The orb is then called "Listening. Controls", and a
double tap brings them back. **Not shown:** that an echo is really filtered out. That needs a phone, its loudspeaker
and its microphone in one room (#319).

On an iPhone, `AVAudioEngine` can stop itself when the audio hardware changes, for example just after voice processing
starts. It announces this from a background thread, possibly while the app is letting that engine go. Two rules in
`VoiceBridge` follow from that, because breaking either one crashes the app:

- It never touches the engine the announcement names.
- It keeps an engine for one second after stopping it. Apple's announcement still uses the engine, and an engine let go
  at that moment is released twice ([#339](https://github.com/StevenBuglione/wordperch/issues/339)).

The bridge restarts its current engine once, then builds a new one. After any change to it, run the check on a Mac with a
booted simulator:

```bash
tools/dev/remote run mac --role ios -- tools/dev/verify-ios-voice
```

### Short pieces of speech

An iPhone's microphone tap hands over a tenth of a second at a time, whatever size it is asked for. So `VoiceBridge` listens through an `AVAudioSinkNode`, which gives 20 ms pieces. Its real-time callback only copies samples into a ring, and a queue of its own converts and sends them. If that route doesn't start or stays silent, the bridge goes back to the tap for the rest of the conversation. The player is started before the first answer, so an answer is heard about 20 ms after it arrives.

Android reads 20 ms pieces, and a browser about 43 ms.

### One owner of the sound

[`CallSound`](../../../apps/flutter/lib/reader/voice/call_sound.dart) holds the phone's sound for a whole call. The conversation, voice samples and call sounds all go through it, so hearing a sample or changing the voice never takes the microphone away from the call. A sample never plays over an answer. Samples in Settings are off during a call.

### When the microphone won't open

The app tells three outcomes apart, and Unmute works after each of them:

| Outcome | What the reader sees | What Unmute does |
| --- | --- | --- |
| Open | Listening | |
| Refused: the device doesn't allow WordPerch the microphone | Where to allow it. Typing still works. | Asks the device again |
| Failed: allowed, but it didn't start, or it stopped by itself | That it didn't start, and Try again | Starts it again, without a new call |

An iPhone touches the microphone only after the permission is given. It tries four times, then without voice processing.
Without voice processing the microphone is held back while an answer plays, so the voice doesn't hear itself. Two seconds
without a single buffer count as a failure. Each step has its own code, such as `start:-10875` or `silent`. The code goes
to the server's log with `mute`. It never carries words or sound.

### Keeping up with the reader

This is how ChatGPT's voice, which takes sound over WebRTC, is given the microphone. It gets one packet of 20 ms every 20 ms. The rest waits in `codex/webrtc/microphone.rs`:

- **About 40 to 60 ms waits**, on top of what an app sends at a time. That covers small gaps in the network. An iPhone sends 20 ms at a time, or 100 ms on its older route.
- **After a hiccup it catches up.** When more waits, silence inside it is cut first, leaving 100 ms of each pause. Then speech is said faster, by overlapping one stretch of 10 to 28 ms with the next where they are most alike. The pitch stays and no word is cut.
- **It never sends packets early.** ChatGPT would only keep them waiting on its side.
- **More than ten seconds** is too much to catch up with. Then the oldest sound is dropped.
- If the server itself was held up, up to five packets are sent at once. After a longer stop the packets' clock moves on instead.

A slow app never holds up the microphone: what the voice says waits in a queue of its own.

### Times in the log

Each talk leaves one line when it ends, at info level: `a live talk ended`. It has no words, books or readers.

| Field | Meaning |
| --- | --- |
| `ending`, `seconds` | Why it ended, and how long it was open |
| `ready_ms` | From the request to `connected` |
| `replies`, `reply_median_ms`, `reply_worst_ms` | From the reader's last words, as the service wrote them down, to the first sound of the answer. A service that writes them down late makes this look shorter than it was. |
| `microphone_wait_ms` | The most sound that ever waited to be sent. Only for ChatGPT's voice. |
| `tool_calls`, `tools_ms` | The agent's tool calls and the time in them |

Each time the microphone closes, the log says why:

- At info level, `the microphone was closed during a live talk`, with `why`: `reader` (the reader tapped Mute), `choosing` (a voice), `reading` (reading aloud began), `sound` (another sound began), `away` (the app or page went out of sight), `interrupted` (a phone call or the like), `ended` (the browser's microphone went away) or `refused` (not allowed). An older app says nothing, which is logged as `unsaid`.
- At warning level, `a phone's microphone stopped during a live talk`, with the `fault`.

A page that was out of sight only for a moment also comes back muted. The microphone never opens again by itself. The
controls open, say "Muted while you were away" and stay open until the reader taps Unmute or closes them.

### Call sounds

A rising pair of notes says the voice is ready and the microphone is open. It plays once in a call. What the microphone
hears during it isn't sent. A falling pair says the call is over, after End or a lost connection. Changing the voice
reopens the call without the falling pair. On an iPhone the rising pair waits about 150 ms, until the sound hardware has
settled. The app makes both sounds itself, in
[`tones.dart`](../../../apps/flutter/lib/reader/voice/tones.dart).

### A color for every voice

Each voice has its own pair of colors, in Settings, in a call's voice page and on every orb of a live call.
`lib/reader/voice/voice_colors.dart` is the only place that decides it. A plugin has no field for it, and a reader has no
setting.

- The palette has 28 pairs. A voice's id picks where to start looking, and the first free pair that differs enough from
  the voice before it is taken. No two voices of a service share a pair, and the answer depends only on the service's
  list of voices, so every device agrees.
- A voice added at the end of the list leaves the others as they were. One added in the middle can move some of them, so
  add new ones at the end. The owner approved the pairs and the shipped voices' colors on December 23, 2026, and
  `test/voice_colors_test.dart` pins both.
- A service with more than 28 voices gets new combinations of the same colors.
- `marin`, and a service that names no voice, get teal and gold.

`LiveMotion.wear` changes the color, and `advance` blends to it over 0.7 seconds by turning through the hues. The blend
runs while the call is muted and with reduced motion too, because it moves nothing. The name is always shown and read
aloud beside the color.

The Voice page in Settings draws the call's own `LiveOrb`. Its light follows the loudness of the sample
(`lib/domain/loudness.dart`). Only the voice in the middle moves at rest, and two move during a swipe. All of them stop
when the page is covered or the orbs are scrolled out of sight, and with reduced motion until a sample plays.

The page names a voice's language only when the service's voices speak more than one.

### Changing the voice during a call

**Voice** is one of the call's buttons, next to Mute, also while it is muted or the microphone failed. It shows the
voices of the service in use and every other service the reader can use. Swiping anywhere from the orb to the names
moves between the voices. The pick is saved on leaving the page, ending the call or leaving the app, and the page says
when saving failed. The call goes on with the same conversation, and an unchanged voice doesn't reopen it.

A program that runs one conversation at a time is still closing the old one when the new one starts. The new one waits up
to 12 seconds for that. A conversation that is running somewhere else is still refused after a second.

A voice that [only the owner may use](harness-contract.md) is listed while it's off for an administrator who has connected
its account. Its row says **Turn on**. In a call the points and **I agree** appear on the same page, then its voices. In
`GET /api/v2/me/voice/agents` such an agent has `turnOn`, with the points and their version. `question` is true when the
vendor's own question still waits for an answer, and the row says **Answer**.

### Writing on a page

An app that sends `pages` in `open`, together with `live`, can show what the agent writes in the
[notebook](../intelligence/notebook.md#the-agents-tools) (#329). The server answers `pages` in `connected`. `open` can name
the page and the block the reader has chosen.

| Message | From | Meaning |
| --- | --- | --- |
| `page` | App | The page that is open now, and the chosen block. Without a page, the reader has left it. |
| `wrote` | Server | The agent changed a page or undid a change: its `number`, the `page`, the `change` and the page's `revision` |
| `painted` | App | That `wrote`, and every one before it, is on the page. `outOfSight` is `above` or `below` when the reader can't see this one |

The tool answers the agent after `painted`, so the agent can't say something is written before it is there. If the
page isn't open, or `painted` doesn't come in time, the tool says that the page was changed but isn't on screen. While the
reader types or scrolls, the app leaves the page where it is and sends `outOfSight` for a change they can't see. The tool
then gives the agent `onScreen: false` and `where`, which tells it to say that the change is further down or up. An app that
doesn't send `pages` gets the same messages as before.

### For the screen

[`Conversation.state`](../../../apps/flutter/lib/reader/voice/live.dart) is all a live screen needs to show. It is a
read-only `ValueListenable<LiveVoice>`:

| Field | Meaning |
| --- | --- |
| `phase` | `connecting`, `listening`, `thinking`, `speaking`, `interrupted`, `muted`, `reconnecting` or `ended` |
| `problem` | Why it is `muted` or `ended`, when the reader didn't choose it: `refused`, `microphone` (not allowed), `unopened` (it failed), `dropped`, `away`, `unanswered` or `unheard` |
| `muted` | Whether the microphone is closed. An answer can play while it is. |
| `input`, `output` | How loud each side is, from 0 to 1, 25 times a second. `input` is exactly 0 while the microphone is closed. `output` follows what the reader hears, not what has arrived. |
| `reader`, `answer` | The newest caption of each side, with `finished` and `stopped`. `Conversation.lines` has all of them. |
| `agent`, `voice` | Their names |
| `working`, `chapter` | Whether the agent behind the voice is working, and the chapter it last read |
| `cited` | The newest quoted passage the reader has reached in this answer: `chapter`, `quote` and `place` |
| `saves`, `thread` | Whether the words are being saved, and the chat they are in once there is one |
| `orb` | One state for the whole screen, worked out from the fields above. See the next table. |

`muted` is also the phase before the first Speak. `interrupted` lasts from the moment the reader talks over an answer to
their first word.

| `orb` | When |
| --- | --- |
| `connecting`, `reconnecting` | The first connection, and any after a lost one |
| `listening` | The microphone is open and nobody is answering |
| `thinking` | The reader has asked, or the agent behind the voice is working |
| `reading` | That agent has opened a chapter. `chapter` is its number. |
| `speaking` | An answer is being heard. `muted` can be true at the same time. |
| `muted` | The microphone is closed and nothing else is happening. `problem` says why if the reader didn't choose it. |
| `ended` | The conversation is over, or hasn't begun |
| `failed` | It was lost or refused. `problem` is `dropped` or `refused`, and `Conversation.status` has the words to show. |

`speaking` stays for 0.6 seconds after the sound stops, so a pause between two answers never looks like listening.
`thinking` stays for up to 2 seconds between the agent's work and the voice's first word. What the reader does or says
ends either one at once.

`output` is read behind the sound by `VoiceAudio.delay`, the time from handing sound to the device to hearing it. The
browser gives `outputLatency`, or `baseLatency` where it has no such value. An iPhone gives the audio session's output
latency and buffer length. Android compares the track's timestamp with how much it has taken.

[`Conversation.heard`](../../../apps/flutter/lib/reader/voice/conversation.dart) says how much of the current answer was
heard: its number, the characters, the milliseconds and whether it is finished. The characters are an estimate from the
share of the sound that was heard, because no agent says when each word is spoken. `Conversation` is a
[`StageFeed`](../../../apps/flutter/lib/reader/live/stage/feed.dart), so the stage takes its pictures, and gives back touches,
directly.

`Conversation.start(at, thread: id)` goes on in a chat. `start(null)` starts a conversation about no book: the voice gets no
passage, no book tools, no pictures and no actions. The screen acts through `speak`, `mute`, `interrupt`, `type`, `choose`, `resume` and `end`.

### The words are saved in the chat

A live conversation is a chat that is spoken. What the reader and the voice say is saved as ordinary messages, so it can be
read, searched, continued by typing and deleted like any other chat. The backup and restore rules are the same too. No
chat is in the reader's [data export](../../../crates/reading/src/export) yet.

- **Which chat.** `open` can name one with `thread`. It must be the reader's own and about the same book. Otherwise the
  first saved words start a new one, and `saved` tells the app its id. Each message also arrives on the chat's event stream
  (`GET /api/v2/me/ai/tasks/events`), so an open chat fills in during the conversation.
- **Only what was heard.** The app sends `played` with the length it played when an answer ends, is stopped or is talked
  over. The server cuts the text there, at a whole word, and adds “…”. If no report comes within 3 seconds, or the line is
  lost, it estimates from the time and the sound it sent. An answer nobody heard isn't saved.
- **In order.** The reader's words are saved as soon as they are final, after the answer before them.
- **Pictures.** Up to 6 pictures that were reached are saved with the answer, as `card` parts of kind `picture`. `data` is
  the `show` event, so the [live stage](../intelligence/live-stage.md) can draw it again. A picture with a quote from the
  book also adds a `citation`.
- **What the agent knows.** The voice, or [the agent behind it](../intelligence/live-show.md), gets that chat's messages, at most 16,000 characters, marked as
  the past. Answers from further in the book than the reader is now are left out with their questions. Codex gets them again
  after it shortens its own memory.
- **Consent.** The app says that the words are saved and sends `saves` in `open`. An agreement given before that isn't
  enough (`voice_consent.saves`), so the reader is asked once more. A chat deleted during a conversation stays deleted.

## Stopping an answer

Each answer has a number. When the reader stops one:

1. The app silences the speaker at once and ignores what arrives until the server confirms.
2. The server drops everything that belongs to that answer, tells the agent, and sends `stopped` with the number.
3. Anything with that number or a lower one is never played, even after the next question.

The table shows debug builds with stand-ins on one desktop, over 9 runs. Each answer had 400 pieces of 20 ms. "Delay" is
the time from the server receiving the cancel to the last audio it sent.

| | Delay, median | Delay, longest | Pieces of the stopped answer after the next question |
| --- | --- | --- | --- |
| Codex Talk before, audio with item ids | 0.02 ms | 3.58 ms | 0 to 16 |
| Codex Talk before, audio without item ids | 0.05 ms | 0.28 ms | **164 to 349, about 7 seconds** |
| Codex Talk now, with item ids | 0.02 ms | 0.46 ms | 0 |
| Codex Talk now, without item ids | 0.08 ms | 2.94 ms | 0 |
| The owner's service | 0.02 ms | 1.41 ms | 0 |

Up to 16 pieces were already on their way to the device when it sent the cancel. The app drops those. The numbers leave
out the network, the speaker and a real service. To print them again:

```bash
WORDPERCH_VOICE_RUNS=9 tools/dev/cargo nextest run -p wordperch-server --test intelligence_voice --no-capture delay
```

## API

Changes only add. Apps that don't ask for numbers get the same messages as before.

| Route | For |
| --- | --- |
| `GET /api/v2/me/voice/agents`, `PUT /api/v2/me/voice/agents/{agent}` | The reader's agents, their agreement, choice and voice |
| `POST /api/v2/me/voice/ready` | Says that a talk may start soon, so the server can [get ready](#ready-before-the-call). It always answers 204 and never says whether anything was made. |
| `GET /api/v2/me/voice/live` | The talk itself. `open` may name an `agent`, a `language` and `actions`, ask for `numbered` answers and `tracked` actions, and give the end of a selection in `until`. |
| `GET /api/v2/me/voice/actions/{id}` | Whether a spoken note or bookmark was saved |
| `DELETE /api/v2/me/voice/actions/{id}` | Undoes that one. Repeating it is safe. |
| `GET /api/v2/me/voice` | Kept for older apps. It still uses the published `codex_voice_…` codes. |
| `GET`, `PUT`, `DELETE /api/v2/admin/voice` | The owner's service |
| `PUT /api/v2/admin/voice/first` | The agent for readers who haven't picked one |
| `PUT /api/v2/admin/voice/owner/{agent}` | Turns an [owner-only voice](harness-contract.md#a-program-that-talks-only-in-its-terminal) on for the administrator's own reader account, or off for everyone |
| `POST /api/v2/admin/voice/test` | One typed question about a made-up sentence. It uses no microphone and no book. |

## Devices, payment and recovery

- **Devices.** Talk is in the reader in a browser, on an iPhone or iPad, and on Android. [Echo](#echo) says where the
  answer plays on each. A TV has no Talk. Listening and speaking on real devices is still being checked in
  [#58](https://github.com/StevenBuglione/wordperch/issues/58) and
  [#319](https://github.com/StevenBuglione/wordperch/issues/319).
- **Payment.** Each voice declares who pays for it: the reader, the owner or nobody (`paidBy`). A voice of an AI account
  uses that account's plan. With any other voice, questions about books are answered by the reader's own AI account, and
  the screen before a first call names it. WordPerch adds no charge of its own.
- **Before the first call** the screen names the voice service, the book, the account that answers and how to stop.
  Nothing is sent before **Start talking**.
- **Recovery.** A lost connection closes the microphone. Nothing reconnects until the reader chooses **Try again**. The
  book stays at its word, and a finished bookmark or note stays saved. The words of a live conversation are in its chat.
  A microphone that fails has [its own way back](#when-the-microphone-wont-open).
- **Without voice** everything else works. Reading, questions, notes and bookmarks never need Talk, by touch, keyboard or
  remote.

## Limits

- **Spoken actions are tested with typed-out sentences only.** How well a real service hears them, and whether it
  proposes the right name, needs a live check. They work by voice, not in the text field.
- **Only Antigravity's voice has a real call on record**, from December 24, 2026
  ([what it showed](../intelligence/providers.md#antigravity-in-real-calls)). ChatGPT's voice and an owner's own service
  have none. Every automated test uses stand-ins and synthetic audio. The realtime translator accepts both common
  spellings of the events, but each service needs its own check.
- **No real voice has opened a conversation yet.** Speaking first, picking up the story after a question and ending on a
  yes are tested with scripted voices only.
- **Text messages only.** A service that sends audio as binary WebSocket messages isn't supported.
- **Codex's voice isn't told to stop.** Its protocol has no message for it, so after Stop it goes on generating an answer
  nobody hears. It hears the reader talk over it and stops by itself. The agent behind it is stopped, with
  `turn/interrupt`.
- **Codex says late that the reader is talking.** The first sign is the first words of its transcript, so an answer goes
  on a little longer than with a service that reports the start of speech.
- **OpenAI's Live API isn't supported as a service.** GPT-Live has its own message format, different from the realtime
  events. It needs a translator of its own.
- **A Codex answer that hadn't started** when the reader pressed Stop can't be told from the next one if Codex leaves
  out item ids.
- **TVs have no Talk.**

## A combined mode, for later

Many readers have a text agent but no live voice. A combined mode would join three parts WordPerch has or plans: speech
recognition, any harness, and a reading voice from [#309](https://github.com/StevenBuglione/wordperch/issues/309). It
isn't built. The design:

- It would be one more `VoiceAgent`, so the screens and wire stay the same.
- **Destinations:** it can have three. The reader must see and agree to all of them, and changing one asks again.
  `About` has one destination today, so this needs a list.
- **Turns:** the listening window already marks one question. Recognition runs on it, the final words become a `heard`,
  and the text goes to the harness as an ordinary task with its own checks and receipt.
- **Speaking:** the answer is read sentence by sentence, starting before it is finished. Each sentence carries the
  answer's number, so Stop works as above and also cancels the task and the reading.
- **Quotes:** harness answers are checked against the passage once they are complete. Speaking early means speaking
  words that haven't been checked. The first version should wait for the check.
- **Delay:** the three waits add up. Measure them before promising a conversation.
- **Languages:** offer only those that all three parts support.
