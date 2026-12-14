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
  - A reader may have 10 active tokens. Revoking one stops its next call. Removing the reader's profile removes their tokens and the tokens' logs. Deactivating the reader stops every token.
  - The page appears on phones, tablets and the web, never on a TV. It shows the MCP address, each token's label, its last four characters, its last use, its recent activity and its change count. Each token has an **Allow changes** switch and a Revoke action.
- **The reader's permissions.** Every tool uses the reader's own grants: their Kavita libraries, narrowed by the owner's [permissions](../../../services/server/src/main/kotlin/wordperch/server/auth/ReaderPermissions.kt), and their age limit. A book the reader can't see is "not found" to their agent. When the owner turns AI off for a reader (the `intelligence` permission), that reader's agents get `403` and the reader can't make a token or turn on changes. Revoking a token is always allowed.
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

  With **Allow changes** on, the token also lists `create_note` and `add_bookmark`. With it off, those tools aren't listed, and a call to one is a JSON-RPC `-32602` error, not a write. No tool deletes or overwrites anything, so no tool needs a confirmation step. Every tool declares `readOnlyHint`, `destructiveHint: false` and `openWorldHint: false`.
- **The spoiler fence.** Book text reaches an agent only from the reader's confirmed reading: the same [`confirmedReach`](../../../services/server/src/main/kotlin/wordperch/server/reading/ReadingEvidence.kt) prefix that limits Ask and study.
  - `get_passage` refuses an offset past that prefix and cuts at the reader's place.
  - A note's quote and a bookmark's quote must be found in read text. A bookmark without a quote goes at the reader's saved place.
  - A book the reader marked private from AI gives agents no text, no notes and no writes. Its sections show 0 characters read.
- **No full-book export.** `get_passage` returns at most 2,000 characters a call. Each token may quote at most 12,000 characters of one book in 24 hours. After that it gets `passage_allowance_used`. Each quote is logged against the token with its length, so the reader sees what was quoted. Notes, highlights and metadata are the reader's own data and have no allowance.
- **Writes.** `create_note` adds a note on a read passage. The reader sees it with their own notes, and study can use it. `add_bookmark` bookmarks a read quote or the reader's place. Each change is recorded under the token that made it: tool, book, a one-line summary and the time.
- **Limits.** All agent calls, including refused ones, share one server-wide limit of 300 a minute. Request bodies are capped at 64 KB. Answers carry `Cache-Control: no-store`. A browser page from another site is refused: its `Origin` must match the server's own host.

## Chat turns (#215)

[#215](https://github.com/StevenBuglione/wordperch/issues/215) answers each chat question as an agent with WordPerch's book tools. The server gives that agent a token of its own for each turn. The agent never sees the reader's `wpa_` tokens or sign-in.

- **Turn tokens.** [`TurnTokens.mint`](../../../services/server/src/main/kotlin/wordperch/server/mcp/TurnTokens.kt) makes a `wpt_` token for one reader, one book and one turn.
  - It is kept in memory only, as a SHA-256 digest, so a restart ends every turn.
  - It opens `/mcp` with the turn's tools and nothing else.
  - `TurnTokens.revoke(turn)` ends it at once. It also stops on its own 30 seconds after the turn's time is up.
- **Tools.** A turn token lists only these. Each tool works on the turn's book, and a `book_id` for any other book gets `book_not_in_turn`.

  | Tool | Returns |
  | --- | --- |
  | `list_chapters` | The chapters reached, with names where the book has them, words read in each, and the book's chapter count |
  | `get_chapter` | A chapter's read text, 12,000 characters a call, paged with `offset`. When the turn can't hold the page, the chapter's outline instead. |
  | `search_book` | Where words appear in read text, whole words only: as a phrase, or else passages holding all of them. Each match has its chapter, offset and a snippet. |
  | `xray` | A person or place as of the reader's place: mentions per chapter, who they appear with, and moments |
  | `recap` | Material for a recap of a chapter range: how each chapter opens and leaves off, and who is in it. The agent writes the recap. |
  | `render_card` | A quiz, compare, timeline, character or recap card, as an object of up to 16 KB. The thread checks it against the OpenUI catalog. |
  | `list_notes` | The reader's notes in the book |

  No turn tool writes. Changes stay behind the reader's **Allow changes** and their own tokens.
- **The fence, in the tools.** Every call rebuilds the reader's Ask scope through [`Library.turnScope`](../../../services/server/src/main/kotlin/wordperch/server/library/Library.kt). That is the same `askScope` and `confirmedReach` place that Ask, X-Ray and recaps use. So a call:
  - never returns text past the reader's place;
  - refuses a chapter past it with `passage_not_read`;
  - stops as soon as the book is made private from AI, the reader loses the library, or the owner turns AI off.

  Results that carry book text are marked as untrusted.
- **Budget.** A turn has `TurnBudget(calls = 12, chars = 60_000, seconds = 90)` by default.
  - Each call counts before anything is read.
  - What a call sends counts against the characters.
  - A call past either limit gets `turn_budget_used`.
  - The seconds and the Stop button belong to the thread (#212), which revokes the token.
- **Steps.** Each call reports an `AgentToolEvent` to the turn: once as it starts (`running`), and once as it ends (`done` or `failed`). The event carries:
  - the call id, the tool and its arguments;
  - a summary with no book text ("3 matches", "4,210 words", or the reason it failed);
  - how many chapters or matches were sent, and how many characters;
  - for a card, the card itself.

  The thread turns these into steps. Turn tokens write nothing to the `agent_activity` log, which belongs to the reader's own tokens.
- **Harnesses.** A harness in its sandbox has no route to the server, so each turn gets a bridge. [`TurnTokens.bridge`](../../../services/server/src/main/kotlin/wordperch/server/mcp/TurnTokens.kt) starts it as the tools image's [bridge mode](../../../tools/dev/opencode/tools/bridge.go), a container on the provider's internal network.
  - It has no volume, no book and no token in its settings.
  - It listens at `http://<address>:8090/mcp` and passes each request to the server over its standard streams, with the request's bearer token. The server answers through `turnAnswer`.
  - Like every agent on that network it is given the egress proxy, and it never dials out.
  - It refuses anything but a `POST` to `/mcp` with a `wpt_` token, a body of up to 64 KB, and an answer within 60 seconds.

  The harness reaches the bridge directly, through `NO_PROXY` for its address alone. Everything else still goes through the egress proxy.

  | Harness | How it gets the turn's tools | What stops anything else |
  | --- | --- | --- |
  | Claude | `ClaudeProcess.turnArguments`: the turn server as the only `--mcp-config` server (`--strict-mcp-config`), with the token in its `Authorization` header. `--allowedTools` names the seven `mcp__wordperch__*` tools; built-in tools are off (`--tools ""`) and `dontAsk` refuses everything else. | `ClaudeTurnGuard` requires exactly those tools and that one connected server at `init`. It stops the turn at any other tool, a permission denial or an unknown event. |
  | Codex | `CodexProcess.turnArguments`: `mcp_servers.wordperch` with the bridge URL and `enabled_tools`. The token comes from `WORDPERCH_TURN_TOKEN` (`bearer_token_env_var`), never the command line. The read-only sandbox stays, with the shell tool and web search off. | `CodexStream.turn` allows replies, reasoning and `mcp_tool_call`s to `wordperch`'s turn tools. A command, a file change, a web search or any other server or tool stops the turn. |
  | OpenCode | `OpenCodeContainers.run(turn = …)`: the allowlist configuration without reads. Its only MCP server is `wordperch` at the bridge, with the token in `headers`. Only `wordperch_*` is permitted, and `read` is denied like the shell, edit and web tools. | The ACP client stops the task at any tool outside `OpenCodeTools.TURN_ALLOWED`. |

  The turn loop itself (steps, cards, the budget's clock and Stop) belongs to #212. The loop starts a bridge, mints the token, runs the harness with `bridge.tools(token.secret)`, reads its stream through the guard, and revokes the token and closes the bridge at the end.
- **Not yet.** `search_book` is whole-word only: the server has no embedding index for semantic search. Claude and Codex turns have not run against a real account, because tests never use real sign-ins. Their MCP settings follow each program's documented flags, and the guards refuse anything else if a flag behaves differently. A Claude turn runs without `--safe-mode`, because that mode may also turn off MCP servers; the `init` check holds the same isolation.

`AgentMcpTest` covers each turn tool with synthetic books:
- what a turn token lists, and the reader's tools it can't call;
- refusals before the reader opens the book and past their place;
- whole-word and all-words search;
- X-Ray and recaps that stop at the place;
- card kinds, another book, and the steps reported with no book text;
- revocation;
- the call budget, and the outline when the characters left are too few;
- another reader's turn on a book they can't see;
- a book made private while a turn runs;
- the bridge's entry `turnAnswer`, which opens only for a live turn token.

The harness tests are these:
- `TurnToolsTest` checks Claude's and Codex's turn arguments and their stream guards against tools, servers and events outside the turn.
- `OpenCodeAllowlistTest` checks an OpenCode turn and the bridge end to end in the stand-in engine.
- The Go tests check that the bridge passes only turn requests on.

## Alternatives considered

- **The official MCP Kotlin SDK on the server.** `io.modelcontextprotocol:kotlin-sdk-server` is on Maven Central, but it doesn't fit this server:
  - Its Ktor endpoints need the app-wide content negotiation set to the SDK's JSON. That conflicts with the server's own JSON settings, and Ktor allows only one.
  - It mounts at the application root instead of the configured base path.
  - Its stateless handler is private.

  The protocol subset WordPerch needs is small: `initialize`, `ping`, `tools/list` and `tools/call` over stateless HTTP. It is a hand-written JSON-RPC layer in [`Mcp.kt`](../../../services/server/src/main/kotlin/wordperch/server/mcp/Mcp.kt). The official SDK **client** is a test-only dependency and serves as the stand-in agent, so interoperability is checked against the reference implementation.
- **OAuth 2.1 authorization (the MCP authorization spec).** Some clients can sign in this way without pasting a token. It would need an authorization server, dynamic client registration and consent screens. Readers already understand per-app passwords from #129. A token per agent gives the same revocable, labelled, per-reader grant. OAuth is listed under Later.
- **Propose-only writes ([#106](https://github.com/StevenBuglione/wordperch/issues/106)).** #106 suggests that plugins propose changes and the reader accepts them. For this slice the owner chose direct writes behind a per-token switch that is off by default:
  - the two writes only add;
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
2. An MCP client connects over Streamable HTTP and lists the eight read tools. It lists the two write tools only when the token's Allow changes is on.
3. Every tool keeps to the reader's libraries, owner narrowing and age limit, and never shows another reader's data. When the owner turns AI off for the reader, their agents stop.
4. Book text comes only from confirmed reading: at most 2,000 characters a call and 12,000 per token per book a day, and none from a book marked private from AI.
5. Notes and bookmarks are created only from read text, only with Allow changes on, and each is logged under the token.
6. A page explains how to connect Claude Desktop and other clients.

## Verification

[`AgentMcpTest`](../../../services/server/src/test/kotlin/wordperch/server/AgentMcpTest.kt) runs the official MCP Kotlin client (`kotlin-sdk-client` 0.16.0) and raw JSON-RPC against the server. It uses a stand-in Kavita with synthetic books and two readers. It covers:

- tokens: shown once, stored as a digest, revoked, other readers refused, and other credentials refused;
- the tool list with and without Allow changes;
- library and age narrowing;
- the passage fence, the per-call limit and the daily allowance;
- books private from AI;
- notes, highlights, study cards, writes and their log;
- the owner's AI switch;
- protocol versions, notifications, batches, parse errors, `Origin`, `GET` and `DELETE`, body size and `no-store`.

`ContractCoverageTest` keeps the Settings routes in the [HTTP contract](../../../contracts/v2/setup.openapi.json).

The Settings page has catalog scenes `ai-agents` and `ai-agents-made` for phone and tablet, against synthetic tokens.

No desktop AI app was run against a live server for this slice. [Connecting an AI app](mcp-clients.md) records the client settings to use.

## Later

- OAuth 2.1 sign-in for clients that support the MCP authorization spec.
- Resources for a book's notes, and change notifications.
- A reader-reviewed queue for agent changes, if #106 settles on proposals.
- Agent tokens as one kind of #149's scoped keys.
- Notes that carry the agent as their author in the notebook, beside the per-token log.
- The issue's other proposed tools: shelves and collections, and starting a study session or recap.
