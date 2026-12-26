# The agent behind the voice

In a live conversation the voice is the mouth and ears of the same agent that answers typed messages ([#247](https://github.com/StevenBuglione/wordperch/issues/247)). It has the same chat, model, tools, book and limits. While it talks it can draw on [the live stage](live-stage.md), act in the app and remember. [Voice agents](../platform/voice-agents.md) describes the conversation itself.

## Who does what

| | Codex (ChatGPT) | The owner's own voice service |
| --- | --- | --- |
| Talks | The realtime voice of Codex | The service's model |
| Answers questions about the book | The Codex agent of the same thread. The voice hands over by itself. | The reader's connected agent, through one function, `ask_agent`. Without one, the service's own model. |
| Draws | The Codex agent, with WordPerch's MCP tools | The connected agent, with the same tools. Without one, the service calls them as functions. |
| Acts in the app | The Codex agent, with [WordPerch's tools](../platform/mcp.md#acting-for-the-reader) | The voice proposes one of nine actions, and WordPerch reads the target from the reader's words |
| Remembers and forgets | The Codex agent | The connected agent |

The voice answers small talk itself. Anything about the book, any picture and any action goes to the agent.

**With Codex**, WordPerch starts one thread for the call and gives it the chat's model, WordPerch's tools and the chat so far. It is a new thread each time, because no program resumes a session of its own: the chat belongs to WordPerch. The hand-off options are in the plugin's manifest, tied to the pinned version. WordPerch leaves hand-offs to Codex instead of making them itself. Codex starts the agent's turn before it tells anyone, so a hand-off made by the client would run a second turn for the same question.

**It starts with the book open.** For a call that shows pictures, WordPerch gives the Codex agent a short brief when the call opens: the title, the chapter and its place in the book, up to 6,000 characters of text before the reader's place, the chapters so far, and up to 24 people and places with one line each. The agent answers from it first and searches at most once unless the question needs more. Lookups that don't depend on each other run together. The brief is made from what the reader has read, by the same rule as [the passage](../platform/voice-agents.md#what-wordperch-keeps): a page counts once it is turned, and a private book is refused before anything is made. It is a snapshot, so the agent is told to look up what isn't in it. The code is [`rules/brief.rs`](../../../crates/intelligence-api/src/rules/brief.rs). An agent asked by the owner's service doesn't get it.

**With the owner's service**, WordPerch picks the model the chat last used, then one the reader used recently, then any connected account that can answer in prose. The reader is told which one before the first call and under the voices in Settings: “Questions about your books are answered by your Claude account.” The line shows only for a voice that leaves questions to an account. The question runs as an ordinary chat turn, with the same checks, limits and receipt as typing it. The voice waits for the answer and says it in its own words. If the agent can't answer, the voice is told why in plain words and told not to guess.

## What the reader sees while waiting

1. **At once, without AI.** WordPerch matches names in the spoken words with what the reader has read, and shows a passage or where a name appears. It never says what kind of name it is or how two names are related.
2. **Then the agent's own picture.** `show`, `change`, `point` and `ask` are MCP tools on WordPerch's server, so any agent that speaks MCP can use them. The picture grows out of the first one.

3. **What the agent is doing.** An app that asks for it gets [the agent's thinking and steps](../platform/voice-agents.md#the-work-behind-an-answer) while it works. The live screen shows them until the answer starts.

When a picture shows depends on who made it:

- **The agent's picture shows at once.** A voice often speaks twice around one piece of work: a few words while it looks, then the answer. So a picture isn't tied to the answer it was drawn in. WordPerch sends the newest one again at the start of each following answer, until another replaces it or the reader moves on. One drawn while nobody speaks shows when the next answer starts.
- **A picture for particular words waits for them.** That is what WordPerch finds in the spoken words by itself, and what a voice draws with `words`. If one is still waiting, the agent's picture shows right behind it.

Real words from the reader, Stop and a question they type drop the pictures of the old question. A noise doesn't: when a turn ends without words, the agent goes on, and what it drew shows with the next answer. If an answer starts before the reader's words are written down, WordPerch takes the turn as real.

`change` can give a picture another `kind`, with everything that kind needs. The saved chat keeps each picture that was shown, once, with the answer it appeared in. One that came after its answer was saved goes with the next answer, or stands alone if the reader speaks first. Every update carries the whole picture, so an app that missed the first event ends up with the same stage. A picture is at most 24 KB.

What the reader does goes back as something they said or did, never as an instruction with extra rights. A control they moved is noted silently, and later pictures keep their value. Anything else they tap becomes their next question, at most 200 characters.

## What the server checks

- A picture has one of five kinds, with limits on its size and its words. Quotes are looked up in the book. A quote that isn't there word for word is refused.
- Nothing past the reader's place, in a quote or a name. A capitalised word the reader hasn't met is refused.
- Every picture has a plain sentence for screen readers. One that fails a check is dropped, and the words go on.
- An action needs the reader's own words. See [spoken actions](../platform/voice-agents.md#spoken-actions).
- One agent turn at a time. A call stops at 60 turns (`turn_limit`). `ended` carries the number of turns.
- Talking over an answer, Stop, typing and ending the call all stop the agent's turn. From then on its pictures and actions are refused. An action already done stays done, and the agent is told so.
- The agent runs in its container and reaches only WordPerch's tools, as in a typed chat.

## Where it lives

| What | Where |
| --- | --- |
| The Codex hand-off | [`wordperch-plugins/plugins/wordperch-codex`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-codex): `backing.rs`, and `voice.connections` in `plugin.json` |
| The owner's service | [`voice/session/helper.rs`](../../../crates/intelligence/src/voice/session/helper.rs) and [`api/voice/helper.rs`](../../../crates/http/src/api/voice/helper.rs) |
| The stage and its checks | [`crates/intelligence/src/voice/stage`](../../../crates/intelligence/src/voice/stage) and `board.rs` |
| Saving the words | [`voice/session/saver.rs`](../../../crates/intelligence/src/voice/session/saver.rs) |
| Tests | `crates/server/tests/intelligence_voice/{behind,helped}.rs` with stand-in services, and `crates/http/src/api/mcp/tests/spoken.rs` with the real tools, saving and memory. `spoken/replay.rs` replays a call as the app sees it. |

## The live check

A manual check with the owner's own ChatGPT account, on WordPerch Preview only and with their yes for each run. It takes under ten minutes and uses their plan.

Before it: Preview runs a build with this work, the plan's voice switch is on in Admin › AI and X-Ray, a book is open past its first chapters, and AI isn't blocked for it.

1. Open a chat about the book and type a question. Wait for the answer.
2. Tap Talk, read what is said about saving, and agree. It should name where the voice goes and say that the words are saved.
3. Ask "What did I just ask you?" The voice should know the typed question.
4. Ask something only the book answers. A known picture or passage should appear first, then the answer. Time the first word.
5. Ask "Show me how the two of them are connected." The agent's own picture should replace the first one while the voice is still looking, and stay up through the answer.
6. Ask for something long and talk over it. The voice should stop, and no picture from the old answer should appear.
7. Say "Bookmark this page", then "Undo that". Each is confirmed only after the app did it.
8. Say something worth remembering and "Remember that", then open the book's page. It should be there without reloading. Ask aloud to forget it.
9. End the call. The chat should hold what was said and nothing that wasn't heard. Type a follow-up to it.
10. Look at Activity and the plan's usage for the number of agent turns.

If a step fails, stop and note the step and the time. Never copy the words into an issue.

## Limits

- **Nothing here has run with a real account.** Only a live check can say how the voice words what the agent found, when it says it is looking, whether the tools connect while it talks, and how quickly it stops.
- A voice says no times for single words, so a picture's moment is estimated from the share of the sound that was heard.
- One rule says what may be ahead of the reader, for pictures, spoken questions and a model's [thinking](ai-tasks.md#thinking-and-the-readers-place). Its reasons, and what each caller does with them, are in the table there.
- Names are found by their capital letter. A capitalised word the reader hasn't met is refused in two cases:
  - It looks like a name in the unread part of this book: there it always has a capital, or it has one inside sentences more often than not.
  - It has a capital inside a sentence, and the book isn't in a language that capitalises every noun, such as German. WordPerch takes a book for one of those when at least one word in eight inside its sentences has a capital.
- A name the reader knows is refused in a form they haven't met, such as "Mrs. Collins" while they know only Mr. Collins: [what counts, and what is missed](ai-tasks.md#a-known-name-in-a-new-form).
- A later chapter's number and six words in a row that appear only in the unread part are refused too.
- A capital that only opens a sentence tells nothing by itself, so a question can open with any word in any language. The only list of words is the one of titles, such as Mrs. and Lady. The unread part is only compared with. It is never sent to a voice or an agent.
- In German, a noun that so far appears only in the unread part is refused like a name. A name from outside this book, such as one from its sequel, passes when it opens a text, and anywhere in a German book. A spoiler written in lower case isn't caught, and neither is a name that opens a text in another script than the book's.
- A book in a script with spaces but no capital letters, such as Arabic or Hebrew, shows no names to check. There a text in that script may use only words the reader has met.
- Chinese, Japanese and Thai put no spaces between words. There a text is refused for a later chapter, a long run of unread characters or a name that keeps coming up only ahead, and shown otherwise. Some names are missed: [what is caught, with numbers](ai-tasks.md#scripts-without-spaces). The edge picture still finds people by capital letters, so in these books it can only mark quotes.
- Nothing is refused without a sign. An agent gets the reason as its tool's result. A voice that draws for itself is told in one of two ways:
  - **A harmless reason**, such as too many choices or words that were never said. The voice asks the question aloud instead, at most twice in a row and never over the reader. For a picture it is only told, because it is already answering in words.
  - **Past the reader's place**, or possibly so: a word that may be a name ahead, a quote that isn't in what they've read, or a call WordPerch can't read. The voice is told not to say it or hint at it, and to ask something else or carry on. The note doesn't repeat the word or say whether it is in the book. It never makes the voice speak. Every refused call is checked for this first, whatever else was wrong with it.
- **WordPerch can't take back what a voice says by itself.** It decides what is shown. A voice can still know a famous book and say what is ahead, and WordPerch only learns of it as it is heard. The voice's instructions and these notes ask it not to.
  - **What a voice says aloud passes no check first.** The rule above judges pictures, spoken questions that come with choices, and an agent's thinking. Sound may be playing before its words reach WordPerch as text.
  - **So what a voice is given matters most.** The brief, the page and the book tools end at the reader's place. Tests build the brief from every place in a small sample book and look in it for each later paragraph and for "Mrs. Collins". They ask for the page at, after and past the reader's place ([`brief/tests.rs`](../../../crates/intelligence-api/src/rules/brief/tests.rs), [`opening.rs`](../../../crates/http/src/api/mcp/tests/opening.rs)). What the model already knows about a famous book can't be held back this way.
- Very early in a book most names are still new to WordPerch, so more pictures are refused.
- A control the reader moved keeps their value, even if they later ask aloud for another.
- A conversation about no book has no pictures, no actions and no book tools.
- The chat so far, the tools and what other chats settled add to what a call uses of the reader's plan.
