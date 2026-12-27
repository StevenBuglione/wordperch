# AI agents over MCP

Decision record for [#109](https://github.com/StevenBuglione/wordperch/issues/109). A reader's own AI agent can reach their library through a Model Context Protocol (MCP) server inside WordPerch. Examples are Claude Desktop, an editor's assistant, or a script. The agent acts as that one reader, with their permissions and age limit, and quotes only what they've read. [Connecting an AI app](mcp-clients.md) shows readers how to add it.

## Decision

- **Transport.** MCP over Streamable HTTP at `/mcp`, below any configured base path. The server is stateless:
  - each `POST` carries one JSON-RPC message and gets a JSON answer;
  - notifications get `202 Accepted`;
  - `GET` and `DELETE` get `405` because there's no event stream or session to resume or end.

  WordPerch accepts protocol versions `2025-11-25`, `2025-06-18` and `2025-03-26`. A batch (a JSON array) is refused. An unknown `MCP-Protocol-Version` header gets `400`. The server offers tools only: no resources, prompts or sampling.
- **Sign-in.** Each agent gets its own token, made in Settings → Library and server → **AI agents**. This follows the pattern of [reading-app passwords](opds.md) from #129. Since migration 78, tokens are the `agent` kind of [API key](api-keys.md) (#149), with the same rules.
  - A token belongs to one reader and carries a label. It is shown once and stored only as a SHA-256 digest.
  - It is sent as `Authorization: Bearer wpa_…`. It opens `/mcp` and nothing else. The reader's own sign-in, a reading-app password and a TV's pairing never open `/mcp`.
  - A reader may have 10 active tokens. Revoking one stops its next call. Removing the reader's profile removes their tokens and the tokens' logs. Deactivating the reader stops every token, and so does having no library left. A server without Kavita works the same.
  - The page appears on phones, tablets and the web, never on a TV. It shows the MCP address, each token's label, its last four characters, its last use, its recent activity and its change count. Each token has an **Allow changes** switch and a Revoke action.
- **The reader's permissions.** Every tool uses the reader's own grants: every library they see in the app (the server's Kavita, shared folders, their own library and any linked server), narrowed by the owner's [permissions](../../../crates/accounts/src/permissions.rs), and their age limit. A book the reader can't see is "not found" to their agent. When the owner turns AI off for a reader (the `intelligence` permission), that reader's agents get `403` and the reader can't make a token or turn on changes. Revoking a token is always allowed.
- **Tools.** Read-only by default:

  | Tool | Returns |
  | --- | --- |
  | `search_library` | Books by title, series or writer, or the shelf by date added; optionally by reading state. At most 30. |
  | `get_book` | Details, the reader's progress, and each section's length and how much of it they've read |
  | `get_reading_position` | Status, percent, chapter, and how far confirmed reading reaches |
  | `list_notes`, `get_note` | The reader's notes, in one book or across books |
  | `list_highlights` | Highlights, with the reader's words where they wrote any |
  | `get_study_cards` | Study cards from the reader's notes, soonest due first |
  | `get_passage` | A short quote, from read text only (see below) |
  | `recap` | Material for a recap of a chapter range up to the reader's place: only how each chapter opens and leaves off, and who is in it. What happens in between is missing, and the tool says so: the agent reads it with `get_passage` and writes the recap with its own model. |
  | `list_shelves` | The reader's own collections and smart shelves, by name and kind |
  | `get_shelf` | The books on one of them, 30 at a time |

  With **Allow changes** on, the token also lists these. With it off, they aren't listed, and a call to one is a JSON-RPC `-32602` error, not a write.

  | Tool | Does |
  | --- | --- |
  | `create_note`, `add_bookmark` | Adds a note or bookmark on a read passage |
  | `create_collection` | Makes a collection only the reader sees. A collection of theirs with the same name is returned instead of a second one. |
  | `add_to_collection`, `remove_from_collection` | Puts one book in a collection or takes it out. Each undoes the other, and a repeated call changes nothing. |
  | `start_study_session` | Starts a quiz for the reader to answer in WordPerch, or keeps the one they have open |

  No tool deletes or overwrites what the reader wrote, so no tool needs a confirmation step. Every tool declares `readOnlyHint`, `destructiveHint` and `openWorldHint: false`. Only `remove_from_collection` declares `destructiveHint: true`, so a careful client asks first.
- **Shelves.** An agent reaches the reader's own shelves only, never one another reader shares with them. It can't delete, rename or share a shelf, and can't change a smart shelf (`shelf_fills_itself`). No answer counts the books on a shelf. A book the reader joined from two copies is one book on a shelf, whichever id is used.
- **The owner's AI accounts.** No tool an outside agent has can use one. `start_study_session` always asks for the questions WordPerch makes from the book itself, and fails rather than fall back to an account. It returns how many questions there are and how many are answered, not the questions. `recap` returns book text for the agent's own model to work from. So there is no daily or monthly AI limit to spend, and nothing is recorded against one.
- **A note's author.** A note made with `create_note` keeps the token's label as its `author`, in `reader_note.author` since migration 115. The agent can't send a name: `author` is an unknown argument, and the reader's own API refuses the field too.
  - The name is a copy, so it stays when the token is revoked, when the reader edits the note, and through a restore. When two notes are merged, the kept note keeps its author.
  - Notes, the notebook, exports and the archive carry it. It goes with the note when the account is deleted. A note without one is the reader's own.
  - Notes agents made before migration 115 have no author: the log doesn't say which note a line is about.
- **The spoiler fence.** Book text reaches an agent only from the reader's confirmed reading: the same [`confirmed_reach`](../../../crates/reading/src/evidence.rs) prefix that limits Ask and study.
  - `get_passage` refuses an offset past that prefix and cuts at the reader's place.
  - A note's quote and a bookmark's quote must be found in read text. A bookmark without a quote goes at the reader's saved place.
- **Books private from AI.** For an agent, a book the reader keeps private from AI doesn't exist.
  - `search_library`, `list_notes`, `list_highlights` and `get_study_cards` leave it out, and no answer says that something was left out. The tools' own descriptions say that private books are never listed.
  - Any tool given its id answers exactly as it does for an id that never existed: `book_not_found`, in the same words. `get_note` answers `note_not_found` for a note in it. Nothing is written to it.
  - The server swaps a private book's id for a new random one before the tool runs, so the tool does the same checks and lookups as for an unknown id. An argument that is wrong for an unknown id is wrong in the same way for a private one.
  - `get_shelf` leaves it out before it counts a page, so its pages and `more` are the same as if the book weren't on the shelf.
  - The check covers every id the book goes by when the reader has joined two copies. It counts from the next call after the reader changes the switch, and tools that write or quote check again as they do so.
  - The token's log lists what an agent read or changed. Refused calls aren't in it, so a request for a private book isn't either.
  - A chat whose own book turns private while an answer is being written gets `book_not_found` from every tool that works on the book, its passage or the chat. `search_library` goes on without the book. The reader still sees the plain reason on the step in their chat: "You keep this book private from AI".
  - Chats follow the same rule: see [what a chat leaves out](../intelligence/book-space.md#books-private-from-ai).
- **No full-book export.** `get_passage` returns at most 2,000 characters a call. Each token may quote at most 12,000 characters of one book in 24 hours. After that it gets `passage_allowance_used`. `recap` counts against the same allowance and returns at most 6,000 characters a call. A range that needs more gets `recap_too_wide`. Each quote is logged against the token with its length, so the reader sees what was quoted. Notes, highlights and metadata are the reader's own data and have no allowance.
- **Writes.** `create_note` adds a note on a read passage. The reader sees it with their own notes, and study can use it. `add_bookmark` bookmarks a read quote or the reader's place. Each change is recorded under the token that made it: tool, book, a one-line summary and the time.
- **Limits.** All agent calls, including refused ones, share one server-wide limit of 300 a minute. Request bodies are capped at 64 KB. Answers carry `Cache-Control: no-store`. A browser page from another site is refused: its `Origin` must match the server's own host.

## Chat turns (#215)

[#215](https://github.com/StevenBuglione/wordperch/issues/215) answers each chat question as an agent with WordPerch's book tools. The server gives that agent a token of its own for each turn. The agent never sees the reader's `wpa_` tokens or sign-in.

- **Turn tokens.** `mint` in [`wordperch_mcp::turn`](../../../crates/mcp/src/turn.rs) makes a `wpt_` token for one reader, one book and one turn.
  - It is kept in memory only, as a SHA-256 digest, so a restart ends every turn.
  - It opens `/mcp` with the turn's tools and nothing else.
  - Revoking the turn ends it at once. It also stops on its own 30 seconds after the turn's time is up.
- **Tools.** A turn token lists only these. Each tool works on the turn's book, and a `book_id` for any other book gets `book_not_in_turn`.

  | Tool | Returns |
  | --- | --- |
  | `list_chapters` | The chapters reached, with names where the book has them, words read in each, and the book's chapter count |
  | `get_chapter` | A chapter's read text, up to 12,000 characters a call, or less for a program that [cuts long results](harness-contract.md#keeping-tool-results-whole). `rest` lists the offsets of the other pieces, to ask for together. When the turn can't hold the page, the chapter's outline instead. |
  | `search_book` | Where words appear in read text, whole words only: as a phrase, or else passages holding all of them. Each match has its chapter, offset and a snippet. |
  | `xray` | A person or place as of the reader's place: mentions per chapter, who they appear with, and moments |
  | `recap` | Material for a recap of a chapter range: only how each chapter opens and leaves off, at most 360 characters each, and who is in it. What happens in between is missing, and the tool says so: the agent reads it with `get_chapter`. |
  | `search_library` | Books in the reader's library, by title, author or series, without those private from AI |
  | `read_conversation` | Earlier messages of this chat, listed or whole |
  | `list_notes` | The reader's notes in the book |
  | `list_chats`, `search_chats`, `read_chat` | The reader's other chats about the book, up to their place |
  | `remember` | Keeps one sentence for this book's chats |
  | `forget` | Forgets one of those sentences when the reader asks |

  The last five are listed only while a saved question of the reader's is being answered, typed or aloud. [A book's chats share what they know](../intelligence/book-space.md) has their rules.

  A chat without a book gets `search_library` and `read_conversation` only. No tool makes a card. A model writes one in its answer, where the server checks it.

  Of these, only `remember` and `forget` write. `remember` keeps its one sentence, which the reader sees and can correct or forget. `forget` works only when the reader's newest words ask for it. Every
  other change stays behind the reader's **Allow changes** and their own tokens, or
  [acts for the reader](#acting-for-the-reader).
- **The fence, in the tools.** Every call rebuilds the reader's Ask scope (`crates/http/src/api/mcp/tools.rs`). That is the same `ask_scope` and `confirmed_reach` place that Ask, X-Ray and recaps use. So a call:
  - never returns text past the reader's place;
  - refuses a chapter past it with `passage_not_read`;
  - finds no such book as soon as it is made private from AI, and stops when the reader loses the library, or the owner turns AI off.

  Results that carry book text are marked as untrusted.
- **Budget.** A turn has 40 calls, 400,000 characters and 600 seconds.
  - Each call counts before anything is read.
  - What a call sends counts against the characters.
  - A call past either limit gets `turn_budget_used`. The model can still answer from what it has.
  - At 600 seconds the server ends the turn and revokes the token.
  - Stop revokes the token too, so a call that was running tells nobody anything and a later call is refused. The steps so far stay, and one that was running says "Not finished".
  - A turn that ran out of time, or used its lookups and then answered nothing, ends with `ai_turn_budget`. One that answered nothing for another reason ends with `ai_answer_empty`. Neither repeats the question.
- **Every agent gets them.** Claude, Codex, OpenCode and any other [agent harness](harness-contract.md#wordperchs-tools-and-the-conversation) must connect these tools on every task.

  | Program | How its plugin connects the tools | Live result |
  | --- | --- | --- |
  | Claude Code | `--strict-mcp-config` with one server, `wordperch`, and only `mcp__wordperch` allowed | December 26, 2026: two questions answered with passages, through `recap` and `list_chapters`. An earlier chat on December 23 had been ended too early by WordPerch. |
  | Codex | One required server, `mcp_servers.wordperch`, in its arguments | December 26, 2026: two questions answered, through `search_book`, `recap` and `list_chapters`. A chapter past the reader's place was refused. On December 23 all five calls had failed, because WordPerch had already ended the answer. |
  | OpenCode | The only server in the Agent Client Protocol's `session/new` | December 14, 2026, with a free key and synthetic text: `list_chapters` answered through the bridge. Asked to read a file, run a command and open a page, it called no tool. That was OpenCode 2.5.1 with the earlier Kotlin server. |
  | Antigravity | The only server in `session/new`, and in its settings for a voice call | December 23, 2026: a typed chat failed with plugin 1.1.1. The later plugins have no typed chat on record. |

  The chats with Claude and Codex are recorded in [#227](https://github.com/StevenBuglione/wordperch/issues/227), OpenCode's in [#233](https://github.com/StevenBuglione/wordperch/issues/233) and Antigravity's in [its qualification](../intelligence/qualification.md).
- **Steps.** Each call reports an `AgentToolEvent` to the turn: once as it starts (`running`), and once as it ends (`done`, `failed` or `refused`). `refused` means that a rule said no: text past the reader's place, a private book, another book, a used-up budget or something the reader didn't ask for. `failed` means that it went wrong. The event carries:
  - the call id, the tool and its arguments;
  - a summary with no book text ("3 matches", "4,210 words", or the reason it failed);
  - how many chapters or matches were sent, and how many characters.

  The thread turns these into steps. Turn tokens write nothing to the `agent_activity` log, which belongs to the reader's own tokens.
- **Failures.** A turn tool's failure codes answer with deliberate HTTP statuses, never 401, so a client never takes them for an expired sign-in:
  - `invalid_query` answers 422;
  - `book_not_in_turn` and `permission_denied` answer 403;
  - `turn_budget_used` answers 429.
- **Not yet.** `search_book` is whole-word only: the server has no embedding index for semantic search. The tools don't download a book: one that has no text on the server yet gets `passage_not_read`.

The conformance suite (`crates/conformance/src/suite/mcp.rs`) and `crates/mcp/tests/vectors.rs` cover each turn tool with synthetic books:
- what a turn token lists, and the reader's tools it can't call;
- refusals before the reader opens the book and past their place;
- whole-word and all-words search;
- X-Ray and recaps that stop at the place;
- another book, and the steps reported with no book text;
- revocation;
- the call budget, and the outline when the characters left are too few;
- another reader's turn on a book they can't see;
- a book made private while a turn runs.

### Acting for the reader

While the reader has a talk open on the turn's book, the turn also lists nine tools that act in their app (#56, #57).
Typed and spoken requests use the same ones. Definitions: [`tools/acts.rs`](../../../crates/mcp/src/tools/acts.rs).

| Tool | Arguments | What it does |
| --- | --- | --- |
| `pause_reading` | | Stops reading aloud |
| `continue_reading` | | Reads aloud from the reader's place |
| `go_back`, `go_forward` | `passages` (1 to 50), `play` | Moves that many paragraphs |
| `go_to_chapter` | One of `chapter`, `listed` or `which` (`next`, `previous`, `start`), and `play` | Moves to a chapter. `chapter` is the book's own number; where its chapters have only names, nothing moves and the agent is told to offer the names. `listed` is the number `list_chapters` gives. The answer has `listedChapter`, the printed number, or `chapterName` where the book prints none. |
| `return_to_place` | `play` | Back to where the reader was before the last jump |
| `bookmark_passage` | | Bookmarks the reader's passage |
| `write_note` | `words` | Shows the note, and saves it after the reader's yes |
| `undo_last` | `kind` (`note` or `bookmark`) | Undoes the last one of this talk |

- **The reader asked.** The server reads the reader's own words itself: what they said, or the message they typed, in the
  turn the agent is answering. It leaves out quoted passages, earlier messages, answers and tool results. If those words
  don't ask for that action, the tool answers `voice_action_not_asked` and nothing happens. So text in a book, a note or
  a tool result can't cause one, whatever the agent makes of it.
- **Only its own turn.** A call is never judged by the words of another turn. If the reader has said something else, or
  written again in that chat, a late call also gets `voice_action_not_asked`. See
  [one request, one turn](voice-agents.md#one-request-one-turn).
- **The server allows it.** It checks the reader, book, edition, sign-in, privacy setting and target each time.
- **Once.** Each action happens at most once for each request. A repeated call gets the first result.
- **The answer is what happened.** `done` comes after the reader's app confirms the move, `saved` after the server has
  read the note or bookmark back. `asking` means WordPerch is waiting for the reader. `sent` means the app hasn't
  confirmed within 12 seconds. Results carry no book text.
- **Not listed** means not callable: a turn with no open talk gets “Unknown tool”. A reader's own `wpa_` token never
  gets these tools.

A chat page without a talk isn't connected to the reader yet, so its turns don't list them.

The words are matched in English and Spanish. A request in another language gets `voice_action_not_asked`.

### Writing in the notebook

Turns in a chat and in a talk also list six tools for the reader's notebook. They work only when the reader's own words ask
for it, like the tools above. They, their refusals and their languages are described in
[the notebook](../intelligence/notebook.md#the-agents-tools). A reader's own `wpa_` token doesn't get them.

## Alternatives considered

- **The official MCP Rust SDK (`rmcp`) as the server.** The protocol subset WordPerch needs is small: `initialize`, `ping`, `tools/list` and `tools/call` over stateless HTTP, at the server's configured base path. It is a hand-written JSON-RPC layer in [`wordperch_mcp::rpc`](../../../crates/mcp/src/rpc.rs), so every reply matches its recorded vectors byte for byte. The official `rmcp` **client** is a test dependency and serves as the stand-in agent (`wordperch_testkit::mcp`), so interoperability is checked against the reference implementation.
- **OAuth 2.1 authorization (the MCP authorization spec).** Some clients can sign in this way without pasting a token. It would need an authorization server, dynamic client registration and consent screens. Readers already understand per-app passwords from #129. A token per agent gives the same revocable, labelled, per-reader grant. OAuth is listed under Later.
- **Propose-only writes ([#106](https://github.com/StevenBuglione/wordperch/issues/106)).** #106 suggests that plugins propose changes and the reader accepts them. For this slice the owner chose direct writes behind a per-token switch that is off by default:
  - the writes only add, or move a book in or out of a collection;
  - each is logged under the token;
  - the reader can delete a note or bookmark as usual.

  A review queue can replace direct writes if #106 settles on proposals.
- **Scoped API keys first ([#149](https://github.com/StevenBuglione/wordperch/issues/149)).** Agent tokens are the first instance of a scoped, per-reader key: one reader, one surface (`/mcp`), and an optional write scope. #149 can generalise them.
- **Sessions and server-sent events.** Nothing in this slice pushes to the agent, so a session would only add state to clean up.

## Research questions

- **Transport and sign-in on a household server reached only over Tailscale.** Streamable HTTP with a bearer token works wherever the agent's machine can reach the server. On a tailnet, a desktop app connects to the server's tailnet address like any other client. Nothing has to be public. A web-hosted AI service can't reach a tailnet. That is the case OAuth and a public endpoint would serve, so it waits for Later rather than pushing households to expose their server.
- **Rate limits and audit.** One server-wide limit covers every agent call, failed sign-ins included. The audit trail is per token: each quote (with its length) and each change is a row in `agent_activity`, shown under the token in Settings. Reads of the reader's own notes and metadata aren't logged one by one: they carry no book text.
- **Hooks and the developer kit.** Agents *use* WordPerch through this surface; plugins *extend* it through the [plugin contracts](core-boundary.md). The two don't meet in this slice. A plugin can't add MCP tools yet. When #106 defines extension points, a tool contributed by a plugin should go through the same grant, fence and log.
- **WordPerch's own hosted agents.** The owner's note on #109 (2026-12-13) makes this server the only way the sandboxed agents of #154, #157, #69 and #156 reach a reader's library, over the container's internal network, with proposal-only writes. Those agents would get a token of their own per reader, made by the server instead of in Settings, with writes as proposals the reader accepts. That work belongs to those items. This slice gives them the tools, the fence and the log to build on.

## Dependencies

#109 was recorded as blocked by #149 (scoped API keys), #96, #91 (vault slice 1) and #106 (extension points). None blocks this read-mostly slice:

- the tokens follow #129's hashed pattern and need no vault entry;
- no plugin extension point is involved;
- the write tools are the owner's decision above.

## Acceptance criteria

1. A reader makes, labels and revokes tokens in Settings. Each secret is shown once and stored hashed. A token opens only `/mcp`, and the reader's other credentials don't.
2. An MCP client connects over Streamable HTTP and lists the read tools. It lists the tools that change something only when the token's Allow changes is on.
3. Every tool keeps to the reader's libraries, owner narrowing and age limit, and never shows another reader's data. When the owner turns AI off for the reader, their agents stop.
4. Book text comes only from confirmed reading: at most 2,000 characters a passage, 6,000 a recap and 12,000 per token per book a day, and nothing at all about a book marked private from AI.
5. Notes and bookmarks are created only from read text, only with Allow changes on, and each is logged under the token.
6. A page explains how to connect Claude Desktop and other clients.

## Verification

The conformance suite's MCP scenarios ([`suite/mcp.rs`](../../../crates/conformance/src/suite/mcp.rs)) speak raw JSON-RPC and run the official `rmcp` client against the server. They use a stand-in Kavita with synthetic books and two readers. They cover:

- tokens: shown once, stored as a digest, revoked, other readers refused, and other credentials refused;
- the tool list with and without Allow changes;
- library and age narrowing;
- the passage fence, the per-call limit and the daily allowance;
- books private from AI: a tool given the book's id answers as it does for an id that never existed, and no list or search shows it;
- notes, highlights, study cards, writes and their log;
- the owner's AI switch;
- protocol versions, notifications, batches, parse errors, `Origin`, `GET` and `DELETE`, body size and `no-store`.

[`mcp/tests/private_books.rs`](../../../crates/http/src/api/mcp/tests/private_books.rs) makes a book private and calls every tool an agent or a chat has, and reads everything a provider receives, looking for the book's title, author, id, text and notes. It also compares whole answers for the private book's id and for one that never existed, with right and wrong arguments, with and without Allow changes. It takes the tools from the server's own list, so a new tool fails the test until someone says how it could be asked about a private book.

[`mcp/tests/shelves.rs`](../../../crates/http/src/api/mcp/tests/shelves.rs) and [`mcp/tests/study.rs`](../../../crates/http/src/api/mcp/tests/study.rs) cover the shelf, study and recap tools and a note's author ([#203](https://github.com/StevenBuglione/wordperch/issues/203)). They compare whole answers with and without a private book, and with different text ahead of the reader. They also check that starting a quiz writes to no AI table and asks no model.

The Settings routes are in the [HTTP contract](../../../contracts/v2/setup.openapi.json), which `cargo xtask contract` writes from the server's own types.

No desktop AI app was run against a live server for this slice. [Connecting an AI app](mcp-clients.md) records the client settings to use.

## Later

- OAuth 2.1 sign-in for clients that support the MCP authorization spec.
- Resources for a book's notes, and change notifications.
- A reader-reviewed queue for agent changes, if #106 settles on proposals.
- Agent tokens as one kind of #149's scoped keys.
