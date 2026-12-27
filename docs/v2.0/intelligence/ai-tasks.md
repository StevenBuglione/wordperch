# AI tasks: one store, one stream, real Stop

[#212](https://github.com/StevenBuglione/wordperch/issues/212) is slices (a) and (b) of [#211](https://github.com/StevenBuglione/wordperch/issues/211). It gives the conversation redesign one place that says which AI work is running. The activity indicator, the Activity view and the chat all read it. The [AI interactions inventory](ai-interactions-inventory.md) lists the processes it covers.

## What counts as a task

A task is one run that sends a reader's text, a book's text or audio to a model. Features that run no model never register one: Debrief, X-Ray lists, note suggestions, quiz grading, dictation, a dictionary hit, and an Ask answered from a built view. So nothing in Activity looks like AI without being AI.

| Task kind | Where it registers | Stop |
|---|---|---|
| `ask`, `explain`, `recap`, `quiz`, `compare`, `word`, `describe`, `study_prompt` | `Library.runLocal`, the one path every reader-facing model call takes. Ask, Word and Describe are titled with the question, the word or the person. | It cancels the model call on the server. Ask, Word and Describe then answer `409 ai_task_stopped` instead of dropping the request. The study stream ends with "Stopped". The receipt is settled `cancelled`. |
| `tidy` | [Tidying notes](notebook.md#tidying) after a reader stops reading, titled "Tidy notes on" and the book. | It cancels the model call. Nothing is saved, and the receipt is settled `cancelled`. A chat or a call that starts does the same, and the task is `refused` with `notebook_notes_waited`. |
| `prepare_books` | One background task per book in a metadata job. Each chapter is a step. | The owner stops it in Admin. The job ends partial or failed with `ai_task_stopped`. |
| `home_edition` | Each Home rows or Home tags call, as a background task. | Stopping it falls back to the rules, as any model failure does. |
| `talk` | One task per live voice session, with a listening or answering step. | It ends the session, as End does. |
| `preview` | Nothing since #260. The connector sample, plan trial, companion practice and paired-runtime Explain that registered here were removed. The kind stays in the contract for existing records. | Not applicable. |

- **Status:**
  - `queued`, while waiting for a model that answers one request at a time; the step says so.
  - `running`.
  - `done`.
  - `stopped`, with `stoppedBy` (`reader` or `owner`).
  - `failed`, with the reason code and `error` {code, message}: why, in plain words.
  - `refused`, when it never ran: a limit, consent, a private book or the provider said no. `refusal` gives `reason` (`book_private`, `quota`, `consent`, `busy` or `other`), the code and plain words that say nothing was sent, and the private book.
- **In Activity:** a refused row says, in one sentence, what to do and where, such as "Accept the free models’ terms in Settings → Intelligence → OpenCode → OpenRouter" or "Approve sending your text with your OpenRouter key". Its Review opens that setting: the free-models terms, the key's approval and limits, the account's page, the book's menu, or Intelligence. A refusal that Settings can't fix, such as a busy model or the owner's choice, has no Review, and the TV offers none. A task the owner stopped reads "Stopped by your server’s owner".
- **Steps:** each step has a present-tense `label` while it runs ("Reading chapter 3") and, once done, a `doneLabel` in the past ("Read chapter 3", "Sent 6 passages to the model"), so the list collapses to what happened. A step cut short by a stop or a failure has none. `count` says how many it handled, such as the passages sent. The server writes both tenses; a client never makes them up.
- **Provider:** the provider's #202 declaration supplies the label, the monogram and `via`.
  - The account line is `your plan`, `your account` or `your key`.
  - A free model (a `:free` id) shows as "Free · OpenRouter", with `free` set. The label comes from the server, so its wording changes in one place.
  - A run on a model this server runs itself names no provider: AI in the apps means the reader's own Claude, ChatGPT or OpenRouter account, so the apps never offer or mention another (#211).
- **What was sent:** every model run records `sent` when its request leaves the server: how many passages and notes, and the destination by name ("Anthropic", "OpenAI", "OpenRouter", "your server"). A SENDING step says "Sent 6 passages to <model>" before "Writing". When the run ends, `summary` gives the collapsed line, such as "Read 6 passages".
- **Queue:** a queued task carries `queue`, its place in line and the reason (`model_busy` or `after_task`).
- **Retry:** `retryable` is set when the failure was the provider's, the network's or a restart's, or when a busy free model refused it. Activity offers **Try again** only for [tidying](notebook.md#when-it-fails), which has no chat to ask in.
- **Mode:** the thread preset the run belongs to: ask, explain, words, xray, recap, study or talk.

## Storage

- **Durable:** `ai_task` (migrations V82 and V84, which adds `stopped_by`) keeps each task for 30 days after it ends. A task still running when the server stopped reads as `failed` with `server_restarted`.
- **Live:** an in-memory registry, `AiTaskStore`. There is one per database, so a library switch keeps it. It holds each running task's job for Stop, and each reader's event flow.
- **The older stores** keep their own jobs: receipts for usage and limits, job tables for scheduling, study tickets for sealing. Nothing reads what is running from them any more.

## API

The paired TV uses the same routes under `/api/v2/display/me/ai/tasks`. The types are in [`wordperch-contract`](../../../crates/contract/src/types/me.rs), and the routes are in the [API contract](../../../contracts/v2/setup.openapi.json).

| Route | Answer |
|---|---|
| `GET /api/v2/me/ai/tasks` | `AiTasks`: `running`, and `recent` (seven days, at most 50, newest first). |
| `GET /api/v2/me/ai/tasks/events` | NDJSON. A `snapshot` of what is running comes first. Then a `task` frame (the whole task) on each start and status change, a `step` per step, `text` deltas while an answer streams, and a `ping` every 25 s. |
| `GET /api/v2/me/ai/tasks/{id}` | One task. Another reader's task is `404`. |
| `POST /api/v2/me/ai/tasks/{id}/cancel` | Stops the task on the server and returns it. A task that already ended comes back unchanged. |
| `POST /api/v2/me/ai/tasks/{id}/retry` | Tries a failed tidying again as a new task and returns that. Asked twice, it returns the same one. Any other task is `409 ai_task_not_retryable`. The TV doesn't have it. |
| `GET /api/v2/admin/ai/tasks` | `AdminAiTasks`: background work in full, plus a count of readers' running tasks. It never includes a reader's question or book. |
| `POST /api/v2/admin/ai/tasks/{id}/cancel` | Stops a background task. |

## Client

[`TaskFeed`](../../../apps/flutter/lib/data/task_feed.dart) follows the stream for the signed-in reader or the paired display:
- It reads the task list first, then applies each frame.
- Its activity list ([`ActivityList`](../../../apps/flutter/lib/domain/activity.dart)) splits running, queued and ended tasks, newest ended first, and counts the running tasks the indicator shows.
- It passes thread and message frames on to the open conversation.
- `cancelTask(id)` stops a task.

It reconnects with backoff and reads the list again after each reconnect. A disconnect retries reads only, never a question or action. When the server answers `401`, `403`, `404` or `405`, it clears the list and stops retrying.

## Conversations

Saved conversations (#211) are threads the reader keeps on their server: `ai_thread` and `ai_message` (migration V83), deleted with the reader, with a book's data when it is forgotten, or when the reader deletes them.

- **Thread:** a title ([how chats get their names](#names-and-last-lines)), a mode (ask, explain, words, xray, recap, study, notes or talk), the book, pinned, archived, and the model picked for it (`AiModelChoice`: an account's choice id and a model). The list's `preview` is the mode and the live state or [the last answer in plain words](#names-and-last-lines), "Ask · writing". `liveTask` names the task writing an answer now.
- **Message:** the reader's (their words, and the context chips they attached: the book up to a chapter, a selection with its quote and locator) or the assistant's, as ordered parts:
  - `text` (a reader's message holds up to 12,000 UTF-16 units; a longer one is refused with `ai_message_too_long`, nothing is sent, and the app keeps it in the box and shows its length from 10,800 on);
  - `openui`, the order of an answer's parts in the words older apps read. The server writes it from a typed `Layout` and never parses it. It stays while an app that reads it is still in use;
  - `citation`, a place in the book, or with `origin: "chat"` a message in [another chat about it](book-space.md). When a chat is read, `chapterTitle` holds the name the book's own contents give that chapter, so older chats have it too. It's left out when the contents name none or say only a number, and a part without a printed number is never given one;
  - `card`, a feature's whole answer as its own screen shows it (`ask` or `word`);
  - `followups`, questions to ask next;
  - `action`, a proposed change the reader confirms (#202 contracts; confirm and undo come next);
  - `problem`, why no answer came, in plain words.

  An answer carries its task, provider, what was sent, how long it took, and how far the reader had read.
- **Answering:** a message is saved at once and answered in the background, so leaving the screen doesn't stop it. Its operation id names the AI task, and the task carries the thread and the message. The answer is saved as the next message when the task ends, written or not, and arrives on the task stream as a `message` event, with a `thread` event for the list. One answer is written at a time in a thread (`ai_thread_busy`, 409). A retry with the same operation id is the same send.
- **What the other chats know:** a chat about a book gets a small block and tools for the reader's other chats about it. See [A book's chats share what they know](book-space.md).
- **What the model did:** an answer can start with the model's own reasoning and the tools it called (#215), in the order they happened: thinking, a step, more thinking, another step. After them come `text`, `citation`s, cards and `problem`. A reopened chat shows them as they streamed. They stay when the answer fails or is stopped. The words of the reasoning are [checked first](#thinking-and-the-readers-place).
  - `reasoning` {text, seconds, state streaming|done, source raw|summary, startedAt (epoch ms)}: one for each stretch of thinking between two steps, only as the provider returned it (OpenRouter's `reasoning` field, whose `reasoning_details` say whether it is a summary, or what [an agent program](../platform/harness-contract.md#showing-what-the-program-is-thinking) declares), never written by WordPerch, and absent when there is none. `seconds` is told once, on the first one, for all of the answer's thinking: from its start until the text begins, steps included. All of them together hold at most 20,000 characters. It streams as `reasoning` events {id, delta, source}; a `tool` event for a new call ends the stretch.
  - `tool_call` {callId, tool, label, input, state running|done|failed|refused, result, count, chars, seconds}: one per call, where the call started, as it last was. `label` is the reader's line ("Read chapter 15"); `input` and `result` are one short line each (at most 160 characters), never raw JSON or book text. `refused` means a rule said no (the spoiler fence, a private book, a used-up budget or something the reader didn't ask for), with the reason in `result`; a call still running when the answer ended is `failed` with "Not finished". An answer keeps its first 48 calls. Each start and end streams as a `tool` event {id, call}.
  - The live `tool` event carries the call as `AiToolCall`: no `type`, and no `state` while the call is still going on. `source` is left out for raw thinking.
  - The app keeps both live per task in `TaskState.thinking(id)`. On a phone the chat shows them as [one line that opens](../../contributing/flutter-client.md).
- **The quote of a reference:** in a prose answer, each reference quotes the sentence of its passage that shares the most telling words with the claim in front of it. Words that few of the passage's sentences use count more. When fewer than two words match, the quote is the sentence about the question's subject. Two claims from one passage get two references when different sentences support them. `before` and `after` hold the sentences beside the quote in the same paragraph, and are left out when there are none. All of it comes from the passage the model was given, so it never goes past the reader's place.
- **In prose:** where the chosen account's provider declares prose on Ask (OpenRouter, directly or through OpenCode), a conversation's answer is plain Markdown in the model's own words, with no JSON schema. A provider that comes as a plugin streams it onto the task as `text` events. OpenRouter through OpenCode shows its thinking and its steps as they happen and hands over the text whole, once OpenRouter's record of the answer was checked. The thread saves the text as a `text` part. The model cites passages as `[1]`, `[2]`; the server drops a marker for a passage it didn't send, renumbers the rest from 1 in order, and adds one `citation` part per marker with its `n`. An answer that is empty, only repeats the question, or cites nothing it was given fails with `ai_answer_empty`. Accounts without prose (Claude, Codex) still answer in the structured form below. The Ask screen keeps its structured card.
- **An answer is the model's words:** a conversation's Ask runs as one task that the model call joins. A reply with nothing the passages back up, or one that doesn't follow the answer's shape, fails the task with `ai_answer_empty` ("The model didn't answer this time. Try again or pick another model."), which can be retried. The Ask screen still shows the book's passages alone in that case. The answer's text never repeats the question as its title. A chat turn that runs for 600 seconds, or spends its lookups and then says nothing, fails with `ai_turn_budget` ("This question took more time or more looking up than one answer may use. Try again, or ask about less at once.") and keeps its steps.
- **Who answers:** always one of the reader's own accounts. A thread with no pick, or whose saved model is no longer one of their accounts (a model this server runs, or an account they removed), shows and answers with their default account for its mode. A reader with no account gets `ai_model_required` (422) and nothing is sent, and a thread can't be given a model this server runs (`invalid_ai_thread`, 422).
- **Modes answered:** Ask; Explain, which asks about the selected passage from its quote (a follow-up leans on that question); and Words, which looks the message up as a word.
- **Stop:** `POST .../threads/{id}/stop`, or Stop on the task in Activity, ends the answer on the server, even before its model has started; the thread saves "Stopped. Nothing more will be sent."
- **Models:** `GET /api/v2/me/ai/models` is the chat's model menu (#241): an `AiModelAccount` for each of the reader's own accounts Settings lists (Claude, ChatGPT, OpenRouter), with what it costs, where text goes and whether it is free; the default per mode; the models they starred; and the models their latest chats used. A model this server runs itself is never listed or made a default. A mode's default is the model last picked in a thread of that mode, else the reader's default in Settings when it is an account, else their first connected account. Discovery sends no book text.
- **OpenRouter's models:** a reader's OpenRouter key through OpenCode lists every model OpenRouter's public list has that writes text, free ones first, each with a one-line description, how much it reads at once, its price, and whether it reasons, calls tools or reads images. The list needs no key and is fetched at most every six hours; a failed fetch keeps the last one. While Free models only is on, the paid models carry the hint that turns them on. The model picked for a thread runs for each answer in place of the reader's own route: a free model on its free endpoint, a paid one only once Free models only is off and then zero-retention only. Claude and ChatGPT run their one model.
- **Claude and ChatGPT models:** a Claude plan lists Haiku, Sonnet and Opus; Claude Code runs the newest model of the picked family the plan offers, and Haiku stays the default. A ChatGPT plan lists "Codex's choice" first, then every model Codex's own picker shows for that plan, read from the `models_cache.json` Codex keeps beside the sign-in after each step; until Codex has run once for the reader, only "Codex's choice" is listed. A model the plan did not list is refused before anything runs.
- **Stars:** `PUT /api/v2/me/ai/models/favorites` keeps up to 24 starred models for every device. A Settings save never changes them.
- **Opening the menu:** the composer's model chip, Ctrl+Shift+M (⌘⇧M on a Mac) anywhere in the chat, or "@" typed into an empty composer. Search filters across accounts and Return picks the first match; Escape closes it. On a TV the remote lands on the model in use.

| Route | Answer |
|---|---|
| `GET /api/v2/me/ai/threads?book=&mode=&q=&archived=` | `AiThreads`, pinned first, then the most recently used. `q` searches titles and what was said, up to the reader's place, and `match` is the line found. |
| `POST /api/v2/me/ai/threads` | `NewAiThread` (mode, book, title, model choice) makes an `AiThread`. |
| `GET`, `PATCH`, `DELETE /api/v2/me/ai/threads/{id}` | `AiThreadPage` (the thread and its messages); a rename, pin, archive or model choice; deletion. |
| `POST /api/v2/me/ai/threads/{id}/messages` | `AiSend` (text, operationId, context chips, model choice) returns `AiSendResult`: the saved message, the thread and the task's id. |
| `POST /api/v2/me/ai/threads/{id}/stop` | Stops the answer being written. |
| `GET /api/v2/me/ai/models` | `AiModels`: the accounts and models the menu offers, the default per mode, starred and recent models. |
| `PUT /api/v2/me/ai/models/favorites` | `AiModelFavorites`: the starred models, at most 24. |

The paired TV has the same routes under `/api/v2/display/me/ai`, and answers Ask and Explain there. In the Flutter client, [`Conversations`](../../../apps/flutter/lib/data/conversations.dart) reads the thread list, the reader's tasks and the model menu, and sends, stops, changes, picks models and deletes. `TaskFeed` keeps open threads current from the task stream, and Activity's Open goes to a task's thread.


### Names and last lines

The server names a chat by rule when the list is read, so nothing is spent on a model and older chats get good names without a migration ([`titles.rs`](../../../crates/intelligence-api/src/rules/titles.rs), [`names.rs`](../../../crates/intelligence/src/threads/names.rs)).

- **From the first question:** the greeting and the filler go, and the first sentence stays, up to 44 characters. A greeting alone waits for the next question. "Explain this passage" takes the first words of the passage instead.
- **Two alike in one book** are numbered in the order they began: "Who's who so far? (2)".
- **A name the reader typed is never replaced.** It's stored with a space at the end, which no answer shows. A chat whose stored title is the book's own, its first question or "New conversation" was named automatically and gets a name by these rules. A chat renamed before this rule to exactly its book's title can't be told apart from those, so it is named again.
- **Spoilers:** a name comes from a message, so it follows that message's place. If the reader goes back to before it, the list shows only a name that was there from the first question. A model is told a name only if it may read the message.

The last line is the first readable sentence of the last answer, without citations or formatting. For an answer that is only data or a card, it's what the card is about, and for one that failed or never came, "No answer yet" ([`preview.rs`](../../../crates/intelligence/src/threads/preview.rs)).

## Thinking and the reader's place

[#218](https://github.com/StevenBuglione/wordperch/issues/218). A model's thinking follows the rules of an answer. It is saved and deleted with the chat, is in backups like the rest of it, and is never read aloud or logged. The reader's [data export](../../../crates/reading/src/export) has no chats yet, so it has no thinking either. It is also harder to check: the program writes it, it quotes no passage, and a model that knows the book may think about its end. So the server checks it on its way to the app, for typed and spoken questions alike, in `rules/ahead.rs`, `rules/unread.rs` and `gate/thinking.rs`.

- **Whole sentences only.** A piece waits until its sentence is complete. What a check refuses never leaves the server, not even for a moment.
- **One rule judges it,** `rules/ahead.rs`, shared with the [live show's pictures and questions](live-show.md#limits). It says why a text may be ahead of the reader, or that it can't tell. Each caller decides what to do with that:

  | What the rule finds, in the order it looks | Thinking | A picture or spoken question |
  |---|---|---|
  | A chapter number past the reader's | ends | refused |
  | Six words in a row that appear only in the unread text, or [a longer run of characters](#scripts-without-spaces) where words have no spaces | ends | refused |
  | A word that looks like a name in the unread text and that the reader hasn't met | ends | refused |
  | Another script than the book's | ends | shown, because the reader may speak another language than the book's, unless a new word has a capital inside a sentence |
  | It can't tell: no text, or a script with spaces but no capital letters, such as Arabic or Hebrew | ends | refused, unless the reader has met every word |
  | It can't tell: a script without spaces, such as Chinese, Japanese or Thai, where nothing above was found | ends | shown |
  | [A known name in a new form](#a-known-name-in-a-new-form), such as "Mrs. Collins" while the reader knows only Mr. Collins, that the unread text uses | ends | refused |
  | The same, but the unread text doesn't use that form either | the sentence is left out, also in a heading | refused |
  | A capital inside a sentence, on a word the reader hasn't met. It may be a name from a sequel. Not judged in a language that capitalises every noun | the sentence is left out, unless it is a heading in title case | refused |

- **Ending is for the whole answer.** What was shown stays, the rest is dropped, and the steps and the answer go on. The sentences after a spoiler usually go on about the same thing. A sentence that is only left out doesn't end it, but the sentences after it that open with a pronoun and name nobody go too: "It sounds like Saruman. He is her father." loses both.
- **What looks like a name:** a word that always has a capital in the unread text, or that has one inside sentences more often than not. Names and words the reader used themself are fine.
- **Words of the conversation itself cost no sentence:** the book's title and writers, the model's and WordPerch's names, weekdays, months and languages. If the unread text has one of them as a name, such as a character called April, it is still refused.
- **Where it can't be checked, no thinking is shown,** only the steps. A chat without a book counts too: it could otherwise think aloud about any book in the library. A finished book has nothing unread, so only names from elsewhere are left out.
- **A book made private** while the answer is written ends its thinking at the next sentence.
- **Later models never get it.** It isn't in the chat so far, in `read_conversation`, in what a book's chats share, or in search.
- **What the rule needs of the unread text is kept for a while,** so that a chat about one book doesn't work it out for every answer: about 0.3 seconds for 3.4 million characters. [`kept.rs`](../../../crates/intelligence/src/gate/kept.rs) holds the last two books and places in memory, about 9 MB for a book that size, and drops each ten minutes after its last use. It holds single words, pairs of name words and hashes, no sentences. The book's text is still read for every answer and is part of the key, so another place or a changed text is worked out anew.

**Limits.** A spoiler in the model's own words, with no unread name, isn't caught. Neither is one in another language with the book's script. A name from another book passes when it opens a sentence, and anywhere in a German book. A name that is also an everyday word, such as Hope, isn't caught once the reader has read the word. In German, a noun that so far appears only in the unread text is refused like a name. An ordinary word with a capital that the reader hasn't met, such as Gothic, costs its sentence. After a sentence is left out, one that opens with a pronoun but has a known name ("He is Mara's father") is still shown. Chapter numbers in words are known in English, Spanish and German. The answer itself has the first limit too.

### A known name in a new form

"Mrs. Collins" gives away a marriage, and every word in it may be known already. So [`forms.rs`](../../../crates/intelligence-api/src/rules/forms.rs) looks at how names stand together, not only at single words:

- **A title and a name** ("Mrs." and "Collins", "Lady" and "Lucas") must stand together somewhere the reader has read, or in their own words. "Miss Jane Bennet" passes when they have met "Miss Bennet" or "Miss Jane".
- **Two names in a row** ("Charlotte Collins") must have stood together too.
- **"Mr. and Mrs. Bennet"** counts as both forms, read or told.
- "Mrs." and the other short titles don't end a sentence. A thought is judged a sentence at a time, so without this "Collins is glad." would be judged alone, and pass.

The titles are a fixed list in English, German and Spanish, with a few French ones. When there is nothing left to read, no form is held back.

What it doesn't catch:

- **A marriage, a death or a parent told without a new name:** "Charlotte is his wife." Every word there may be known.
- **A name that is also an everyday word** the reader has met in small letters, such as Hope or Will, beside another name. With a title before it, it is checked.
- **Two names in a row in a language that capitalises every noun,** such as German. Only a title and a name are checked there.
- **A title that isn't in the list,** and scripts without capital letters.

It can also hold back something harmless: a form the reader could have made themself, such as "Elizabeth Bennet" before the book has said it in full. That costs a sentence or a picture, and the model is told to use the name as the book has it.

### Scripts without spaces

Chinese, Japanese, Thai, Lao, Khmer and Burmese put no spaces between words, so a picture or a question is judged by what can be known. It is refused for a later chapter in the language's own numerals (第十二章, บทที่ ๑๒), for a name found as below, and for a long run of characters that appears only in the unread text. A quote must be in the read text, character for character. Everything else is shown.

**How long a run.** The lengths come from public-domain books, cut at 10%, 30% and 60% (Thai at 10% and 30%). The table shows how many ordinary sentences from other books would be refused, at worst. Chinese: 三國演義, 紅樓夢 and 老殘遊記 against stories by Lu Xun, 儒林外史 and 老殘遊記. Japanese: five novels by Sōseki and Tōson and a translation of Les Misérables, against Dazai, Akutagawa and Miyazawa. Thai: สามก๊ก and ไซอิ๋ว against Aesop's fables. A script with the same rule did the counting, not the server.

| Characters | 5 | 6 | 7 | 8 | 10 | 12 | 14 | 16 | Used |
|---|---|---|---|---|---|---|---|---|---|
| Chinese | 9.1% | 2.2% | 0.3% | 0.0% | 0.0% | | | | 8 |
| Japanese | 65.4% | 40.8% | 20.6% | 9.0% | 1.1% | 0.1% | | | 10 |
| Thai | | | | 32.8% | 8.0% | 2.1% | 0.7% | 0.4% | 16 |

A Thai vowel or tone mark counts with its consonant. Lao, Khmer and Burmese use Thai's length without a measurement of their own.

**Names.** Chinese and Japanese names of two or three characters can often be caught, not always. A piece of two or three Chinese characters counts as a name ahead if the reader hasn't met it and:

- it comes up at least five times in the unread text;
- at that rate it would have come up at least four times in what was read;
- it makes up at least a fifth of the uses of its rarest character.

A katakana word of three characters or more counts if it comes up three times ahead and never before.

| Read so far | Chinese names caught | Ordinary Chinese sentences refused | Ordinary Japanese sentences refused |
|---|---|---|---|
| 10% | 59 of 101 | 0.0% to 9.4% | 0.2% to 2.4% |
| 30% | 59 of 72 | 0.4% to 1.9% | 0.1% to 1.8% |
| 60% | 25 of 31 | 0.1% to 1.8% | 0.1% to 1.2% |

The names are a hand-made list of characters who first appear after the cut and come up at least five times. The highest figures, 9.4% and 6.3%, are both against 儒林外史; the rest at 10% are under 3%. Few late Japanese names were available: 29 of 48 were caught over all three cuts, on a list with a few common words in it and no katakana names. Not caught: a name that comes up rarely, one written partly in hiragana (お秀, よし子), one of a single character, and most names while the reader is in the first pages. Thai, Lao, Khmer and Burmese names aren't looked for. An ordinary word that keeps coming up only ahead is refused like a name.

Nothing in the server logs thinking, in any mode. If [#325](https://github.com/StevenBuglione/wordperch/issues/325) adds development logs, they must be off outside that mode.

## Not yet

- **Streamed text:** only providers that stream can send `text` deltas, and none of the reading providers does yet. Talk shows steps; its spoken answer stays on its own socket.
- **Other thread modes:** X-Ray, Recap, Study, Notes and Talk threads can be kept, and a message in one is refused with `ai_thread_mode_unsupported` (422) until those features answer in a thread. Explain answers through Ask's grounding; Explain's own lenses on a selection come later.
- **Quota numbers:** a quota refusal doesn't carry `used` and `limit` yet.
- **Action cards and more models:** confirm, cancel and undo for proposed actions. Each account offers the one model its route runs; several models per account need #202 discovery to list them.
- **UI:** the indicator, the Activity view and the chat belong to #211 slices (c) to (e); they read the state above.
