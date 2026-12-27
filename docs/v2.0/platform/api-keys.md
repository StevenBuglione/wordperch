# API keys for scripts

Decision record for [#149](https://github.com/StevenBuglione/wordperch/issues/149). A reader's own scripts, and the owner's monitoring, can call WordPerch's HTTP API with a scoped key. A reader's key acts as that one reader. The owner's key reaches the everyday parts of Admin. AI agents keep their [MCP tokens](mcp.md), which became one kind of API key and behave exactly as before.

## Decision

- **One table, two kinds.** Migration 78 renames `agent_token` to `api_key` and adds a `kind` column. MCP tokens (`wpa_…`) are kind `agent`. Scripts' keys (`wpk_…`) are kind `script`. Each kind is checked only by its own code:
  - an agent token opens `/mcp` only;
  - a script key never opens `/mcp`.

  An agent token keeps its id, label, digest, switch, dates and logs through the upgrade. `crates/store/tests/continuity.rs` checks this.
- **Making a key.** A reader makes keys in Settings → Library and server → **API keys**. The owner makes them in Admin → **API keys**. Keys are made only from a signed-in browser or app session, with the server's own `Origin`. A key can't make, list or revoke keys.
  - Each key has a name of up to 60 characters, at least one scope and a lifetime: 30 days, 90 days, a year, or none (1 to 3,650 days through the API).
  - A reader's key can also be limited to some of the reader's libraries, up to 50.
  - The secret is `wpk_` plus 43 base64url characters. It is shown once and stored only as a SHA-256 digest with its last four characters.
  - A reader or the owner may have 20 live keys.
- **A key for an agent on another computer** ([#344](https://github.com/StevenBuglione/wordperch/issues/344)). `wordperch agent connect <address>` asks the server for access and shows an eight-character code, a link and a QR code. An admin with administration open enters the code or opens the link in the app. The app says what the agent can do and until when, and the admin allows it or not. The agent then gets one `admin` key, which is listed and revoked like any other.
  - Nobody has to sign in to ask, so a request opens nothing by itself. It lasts ten minutes, lives in memory only, and at most 20 wait at once, under the TV pairing rate limit. `crates/accounts-api/src/agent_requests.rs` holds them.
  - The key goes only to whoever holds the proof given with the request, once. Knowing the code isn't enough.
  - The access lasts 30 days unless the admin chooses 7 or 90. The API takes 1 to 90 days and never "no expiry".
  - A key can't approve an agent: those operations need `ManageServer` from a signed-in admin.
- **Scopes.** Each scope opens a fixed list of routes. A request to any other route gets `403 api_key_scope` before it reaches the route. Each operation in the contract names the scope that opens it ([Declaring a permission](permissions.md#declaring-a-permission)).

  | Scope | Who | Opens |
  | --- | --- | --- |
  | `library:read` | Reader | Home, books, a book's detail and cover, series, authors, search |
  | `notes:read` | Reader | A book's notes and bookmarks, the notebook, note search, a note's revisions |
  | `notes:write` | Reader | Adding, changing and deleting notes and bookmarks |
  | `progress:read` | Reader | An edition's reading progress, reading statistics |
  | `admin` | Owner | The overview, readers and their permissions, settings, feedback, jobs, libraries, AI usage and Home rows, and starting a backup or steering a job |

  Neither kind of key reaches setup, recovery, sign-in, keys, MCP, exports, uploads or book text. A key's changes carry no `Origin`, so the server takes the key's scope as the proof a browser's `Origin` gives.
- **Only in the header.** A key is accepted in `Authorization` and nowhere else. Until December 2026 a reader's key in the `wordperch-reader` cookie counted as that reader's full sign-in: its scopes weren't checked and its use wasn't logged. It now signs nobody in and gets `401 sign_in_required`.
- **Acting as the reader.** A reader's key goes through the same grant as the reader's sign-in. That covers their libraries narrowed by the owner's [permissions](../../../crates/accounts/src/permissions.rs) and their age limit, then narrowed again to the key's own libraries.
  - **A key without a library limit** opens every library the reader sees in the app: the server's Kavita, shared folders, the reader's own library and any linked server. It works the same on a server without Kavita. Until December 2026 ([#427](https://github.com/StevenBuglione/wordperch/issues/427)) such a key opened only the server's Kavita, so a key made earlier can open more books now, never more than its reader can.
  - **A key limited to some libraries** opens only those, whatever the reader gains later. The page that makes a key offers all of the reader's libraries.
  - **What a limited key gets of the reader's own writing** ([#428](https://github.com/StevenBuglione/wordperch/issues/428)). Notes, highlights, bookmarks, study notes and cards belong to a book, so a limited key lists, searches, exports, changes and deletes only those of books in its libraries. Any other note or bookmark answers `note_not_found` or `bookmark_not_found`, as if it didn't exist. Adding a note with an id that already belongs to a note or draft outside those libraries is refused with `invalid_note` and shows nothing of it. A note without a book, such as one imported from a vault, is left out. While a library is out of reach the key gets that error instead of a saved copy of the notebook or Home.
  - **Progress and statistics.** A limited key reads an edition's progress only for books in its libraries. In the reading statistics it sees those books by name. The totals, such as minutes, days and streaks, stay the reader's whole reading, because they name no book.
  - **Recordings and places in other libraries.** A book can stand in several libraries, as a text in one and a recording in another. A limited key is told of a recording only when the recording is in its libraries. A place in a recording, and the page a library keeps for itself, count towards a book's status, percentage, order and opening place only when they come from the key's libraries. A place in the text itself belongs to the book, so it counts wherever the text was opened. No key, limited or not, reaches the recordings themselves, their place or music, chapter questions, catching up, [helpers](creations.md) or the reader's export: those answer `api_key_scope`. Home leaves helpers out when a key asks for it. A new route for readers' keys fails a test (`keys/tests/opened.rs`) until it is listed there, so that its answer is first checked against the library limit.
  - A key stops when its reader is turned off or removed, or has no library left.
- **Ending a key.** An expired or revoked key gets `401 api_key_invalid`, as does an unknown one. Revoked and expired keys stay listed with their log. Removing a reader's profile removes their keys and logs.
- **The log.** Every request a key makes is written to `api_key_use` after the response, with its method, path and status. Refused requests are included. Settings and Admin show each key's last three requests and its count. Uses older than 90 days are pruned as new ones are written.

## Alternatives considered

- **Separate tables for agents and scripts.** That would keep #109's table untouched, but listing, revoking and the audit view would each be built twice. One table with a `kind` keeps the token rules in one place.
- **Scopes checked inside each route.** Many routes would need changing, and a new route would be open to every key until someone remembered it. An allowlist checked before routing fails closed.
- **Letting keys reach book text.** Scripts don't have the reading fence that MCP's `get_passage` keeps. Book text stays with the reader's apps and agents.

## Verification

The conformance suite's key scenarios ([`suite/keys.rs`](../../../crates/conformance/src/suite/keys.rs) and [`suite/script_keys.rs`](../../../crates/conformance/src/suite/script_keys.rs)) run against a stand-in Kavita with synthetic books. They cover:

- read-only and note-writing keys;
- refused routes, MCP included;
- a key limited to one library;
- expiry, revocation and the digest;
- what each holder may ask for;
- the owner's admin key.

The MCP scenarios (`suite/mcp.rs`) use agent tokens from the same table.
