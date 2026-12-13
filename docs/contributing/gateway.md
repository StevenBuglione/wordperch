# Gateway and data operations

> V1 reference for migration. For the current Compose apps and web checks, see [WordPerch 2.0](README.md#wordperch-20).

## Run and configure

The entry point is [server/flowread.py](../../server/flowread.py), a threaded Python HTTP service listening on loopback. It uses stdlib HTTP and SQLite for basic library and notebook operation. Optional speech, image tooling, CLI providers and edition preparation have separate dependencies. Running `python3 -m unittest discover -s server` exercises a disposable loopback OPDS and gateway, including the access-key, CORS, EPUB, progress, and KOReader paths. A running personal server is unnecessary for tests.

Use an unprivileged service account. Keep config and data outside the checkout. Supply the JSON config using its file path, then mount the service through the chosen private HTTPS proxy. The JSON loader normally expects string values. `WORDPERCH_AI_CLI_PROFILES` also accepts an object.

```sh
FLOWREAD_CONFIG=/path/to/private-config.json python3 server/flowread.py
curl -fsS http://127.0.0.1:8785/health
```

| Setting group | Main values and intent |
| --- | --- |
| Library | `FLOWREAD_OPDS` required. `FLOWREAD_OPDS_USER` and `FLOWREAD_OPDS_PASSWORD` for authenticated feeds. Validate the correct per-reader feed and library before changing clients. |
| Listener and storage | `FLOWREAD_PORT` defaults to 8785. Set `FLOWREAD_DB` to an absolute writable SQLite path and `WORDPERCH_VAULT` to the vault root. `FLOWREAD_WEB_ROOT` serves built web shell assets. |
| Network routing and authorization | `FLOWREAD_TAILSCALE_LOGIN` accepts a verified owner identity supplied by the trusted proxy. `FLOWREAD_GATEWAY_TOKEN` adds optional bearer authorization. `FLOWREAD_ALLOWED_ORIGINS` supplies the WebView/PWA origins, not the remote destination allowlist in Even. `FLOWREAD_LOG_DENIED_ORIGINS=1` temporarily logs rejected origin metadata. |
| Kindle/KOReader | `FLOWREAD_KOSYNC_URL`, `FLOWREAD_KOSYNC_USER`, and `FLOWREAD_KOSYNC_KEY` work with an existing compatible service. Wordperch uses a fingerprint compatible with Kavita's matching, distinct from the SHA used for exact edition checks. |
| Basic speech | `FLOWREAD_VOICE_EXECUTABLE`, `FLOWREAD_VOICE_MODEL` for local Whisper. Assistant turns can use a separate `WORDPERCH_ASSISTANT_VOICE_MODEL` or configured `WORDPERCH_ASSISTANT_STT_COMMAND`. Direct Perch streaming recognition uses `WORDPERCH_VOSK_MODEL` and optionally `WORDPERCH_VOSK_PACKAGES`. |
| AI answer provider | `WORDPERCH_AI_URL`, `WORDPERCH_AI_ADAPTER`, `WORDPERCH_AI_KEY`, `WORDPERCH_AI_MODEL`, `WORDPERCH_AI_MODELS`, `WORDPERCH_AI_DEFAULT`. The server validates selected model IDs. Adapter variants are described in the main README. |
| AI CLI providers | `WORDPERCH_AI_CLI_PROFILES` and optional `WORDPERCH_AI_NODE`. Use the configured service user's private profile for each CLI. Codex, Claude Code, Copilot and Antigravity model discovery differ. [Provider setup](../../README.md#codex-claude-code-copilot-and-antigravity) |
| Realtime media | The authenticated Codex profile supports the active Realtime integration. `WORDPERCH_GPT_RELAY_RUNTIME` supplies an optional media runtime location. `WORDPERCH_LIVE_PROMPT` and `WORDPERCH_REPLY_PROMPT` customize the existing voice routing. Inspect current code and profile availability before changing prompts. |
| TV | `WORDPERCH_TV_EDITIONS` points to a private prepared edition folder. `WORDPERCH_TV_AI_MODEL` selects companion inference. Codex is the default image provider; the configured endpoint alternative uses `WORDPERCH_TV_IMAGE_PROVIDER=endpoint`, URL, model and optional key. |

The shared private-beta hostname uses split DNS and trusted managed HTTPS on each reader's own network. Tailscale Serve on a real tailnet hostname is a second supported deployment pattern. The service trusts the verified identity header at loopback. The proxy must replace caller-issued identity and forwarded headers and keep the application port private. Keep credentials out of screenshots, logs, app bundles, and issue content. [Tailnet setup skill](../../.agents/skills/wordperch-tailnet-setup/SKILL.md) · [Shared hostname and Caddy](../../.agents/skills/wordperch-tailnet-setup/references/shared-hostname.md) · [Host, service and release setup](../../.agents/skills/wordperch-tailnet-setup/references/host.md)

## API families

These are the current on-wire families for contributors. The handler accepts `/wordperch` and the legacy `/flowread` mount, as well as bare loopback routes. Read the handler and its adjacent client declarations before changing payloads. Storage and business behavior belong in the modules behind the transport.

| Use | Routes and behavior |
| --- | --- |
| Health and web shell | `GET /health` is process reachability. `/reader/` and its allowed assets are handled separately. A healthy shell says nothing about library authorization. |
| Library and EPUB | `GET /library`, `/covers/{id}`, `/books/{id}`. The feed follows supported OPDS navigation and pagination. It identifies acquisitions from Kavita chapter paths and calibre EPUB retrieval paths. Downloads enforce upstream origin and file bounds. The `?format=reader` path accepts byte ranges and exposes both the original edition fingerprint and the reader-copy digest. |
| Bookmark and widget | `GET/POST /progress/{id}`, `GET /resume`, `GET/POST /session`, `GET /widget`, `POST /widget/reading`. Exact progress is durable. The live mirror is short-lived. A widget uses visit/progress and the selected edition's cover rather than blindly reusing the last image. |
| Notes and dictation | `GET/POST /notes`, `GET /notes/export`, `GET/POST /notes/recordings/{id}`. A queued recording carries metadata and PCM. Structured writes have a stable operation ID and revision. Legacy writes are Markdown with a receipt. A stale edit returns conflict state. |
| Assistant and model selection | `GET /assistant/options`, `GET/POST /assistant/profile` and `/assistant/history`, `POST /assistant`, `POST /assistant/chapter-quiz`. Model options describe configured content providers. Batch quiz returns a prepared set with validated evidence. |
| Reader actions | `POST /assistant/tool-turn`, follow-up exchange at `/assistant/tool-turn/{token}`, `POST /assistant/mcp`. Inspect the authenticated tool catalog and current turn state. The client receives tool calls and returns receipts from the reader. |
| Speech and audio | `POST /voice-search`, `/assistant/transcribe`, `/assistant/live` and its session actions, `/assistant/perch-mic`, `/assistant/perch-speech`, `/assistant/voice-reply`, `/assistant/audio-receiver`. Short-lived media and receiver capability URLs have special handling. Keep these URLs private. |
| TV data and experience | `GET /tv/editions/{id}` and its edition-scoped art/chapter children, `GET/POST /tv/boards`, `GET /tv/assets/{id}`, `POST /tv/present`, `/tv/chapter`, `/tv/guide`, `/tv/display`, `/tv/live`, `/tv/live/action`. Display polling reports focus context and receives presentation changes and a targeted conversation snapshot. |
| Perch relay and debugging | `POST /perch-link/{open,frame,host,peer,close}` for the optional Even companion. `GET/POST /diagnostics` for capped, filtered beta events. |

Use the shipped client or a fixture for writes. Read-only `/health`, `/library`, and `/assistant/options` are useful probes. Fetch private endpoints only from an authorized device. A 409 can be a correct concurrency, scope or stale-revision rejection. Preserve the request context and the user's local changes before retrying.

## Prepared TV editions and images

The general library route exposes real book metadata and covers. The TV can browse a book without a compiled companion edition. For full TV chapter reading, export from that exact EPUB through the [TV preparation process](../tv-redesign/pen/README.md#android-tv-emulator-review).

```sh
python3 docs/tv-redesign/pen/prepare-reader.py "$WORDPERCH_GATEWAY" "$BOOK_ID" --ca "$WORDPERCH_CA"
node docs/tv-redesign/pen/export-tv-edition.mjs "$WORDPERCH_TV_EDITIONS" "$BOOK_ID"
```

A prepared entry lives at `<root>/<catalog-id>/<edition-sha>/index.json` with text blocks and any eligible artwork. The gateway compares the pack edition to the known remote download fingerprint. It gates artwork and people by the saved reader offset. If a section has no prepared art, the client can still use the cover or an appropriate fallback. The TV reader fetches blocks and preloads ahead. A changed edition or missing pack needs a matching export, rather than a forced reuse of cached content.

For runtime visuals, `tv_workspace.py` holds the active presentation, generation state and saved board rules. `chapter_companion.py` validates chapter data. `codex_images.py` uses the private Codex profile, while the alternate image provider returns an image through its configured endpoint. Pending, ready and saved are different states. Existing pending visual generation is not a durable, resume-anywhere queue.

## Persistence, Obsidian and recovery

- The active database lives on gateway-local storage. Core tables include `books`, `progress`, `widget_covers`, `widget_reading`, `reader_preferences`, and `reading_conversations`. Notes use `note_receipts` plus Markdown for legacy storage, and `structured_notes`, `structured_note_revisions`, and `structured_note_receipts` for new structured storage. Other lazy tables include `dictations`, `tv_live`, `tv_boards`, and `diagnostics`. Inspect schema on a copy, since some tables only exist after first use.
- Legacy `Wordperch Notes` files retain the note identity in their front matter. The reader reads regular file edits and renames on sync and can report simultaneous changes. New structured notes export organized Markdown and revision JSON via `/notes/export`. The ZIP export is a portable copy. Reviewed inbound edits for structured notes remain unimplemented.
- [nas_backup.py](../../server/nas_backup.py) takes a consistent SQLite backup, checks integrity and archive CRC, adds vault files, uploads a partial snapshot via SFTP, downloads it to compare SHA-256, and renames it after verification. The existing pilot timer is `wordperch-nas-backup.timer`. The protected NAS key, location and actual service config live on the operator's infrastructure.
- For a restore drill, download a known final archive using the deployed authenticated SFTP method. Compare its recorded hash. Extract only into a new private directory, check archive integrity, and open the copy with `PRAGMA integrity_check`. Run an isolated gateway with the copied DB and vault. Check a known bookmark, a note and its exact passage, and board images. Exercise a structured draft and saved revision explicitly if they are in the archive. An empty table or pre-feature snapshot cannot prove that path.
- Back up the prepared-edition directory and the upstream EPUB library separately if they need recovery. Preserve the current DB, vault and approved client configuration during deployment. Roll back program files first if a rollout breaks, retaining the additive data and providing direct evidence before restoring a production database.
