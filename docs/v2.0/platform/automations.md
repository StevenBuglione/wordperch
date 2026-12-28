# Automations and hooks

**Decision record for [#108](https://github.com/StevenBuglione/wordperch/issues/108). December 14, 2026.**

A reader can send what they do in WordPerch somewhere else, such as highlights to an Obsidian vault or Readwise, or a
post to a book club's webhook when they finish a book. Each reader sets up their own automations in
Settings → Automations. A plugin can offer more targets as hooks.

## What ships

| Piece | Where |
|---|---|
| Typed events | `reader-event` in the `hooks` interface of `plugins/wit/plugin.wit`. Written with the reader's change: saving a note, marking a book finished, completing a chapter, the quiz's last answer, and catalog sync (`wordperch_library::events`). |
| Outbox | `automation`, `automation_event` and `automation_delivery` (migration V68). Kept by `wordperch_notify::automations` and delivered by the round in `wordperch-http` (`api/automations.rs`), which runs every two seconds. |
| Targets | A webhook, Readwise and Markdown in `wordperch_notify::targets`; plugin hooks in `wordperch_notify::hooks`. |
| Plugin hooks | The `hooks` interface (`deliver`, `hook-failure`), the `events:<kind>` permissions, and the `http` interface's `post`. |
| Reader API | `/api/v2/me/automations`: list, create, change (pause, rename, events), delete, `deliveries`, `test` and `retry`. |
| Settings | Settings → Automations (`apps/flutter/lib/reader/connections/automations.dart`), and a line for each below the reader's helpers. Not on a TV. |
| Owner settings | `WORDPERCH_AUTOMATION_EXPORT_DIR`: where Markdown exports go. `WORDPERCH_AUTOMATION_ALLOW_PRIVATE=true`: lets webhooks reach the home network. |

## The event model

| Kind | When | Carries | Happens once per |
|---|---|---|---|
| `book.finished` | A book is marked finished. | The book. | Each finish. |
| `chapter.completed` | A chapter is completed (#181). | The book and the chapter's href. | Book and chapter. |
| `highlight.created` | A note with no body is saved. | The book, the quote and where it is. | Note. |
| `note.created` | A note with a body is saved. | As for a highlight, plus the note. | Note. |
| `quiz.completed` | The last question of a quiz is answered. | The book, and how many answers were right out of how many. | Quiz session. |
| `book.added` | A library lists a book no library listed before, after that library's first sync. | The book. | Book. |

- **Written with the change.** An event is written in the same transaction as the reader's change. So the event and
  the change happen together, or neither does.
- **Only when someone listens.** An event is written only when one of that reader's automations takes its kind. A
  reader with no automations pays one indexed query per change.
- **No text at rest.** The outbox keeps ids and numbers only. The text is read when the event is sent. So an edited
  note sends its new words, a deleted note sends nothing, and a book made private since sends no text.
- **Idempotency.** `automation_event` is unique on reader, kind and subject. Saving the same note again, or completing
  a chapter again, is not a new event. The event id is the idempotency key: webhooks get it as `X-WordPerch-Delivery`,
  and hooks get it as `reader-event.id`.
- **Delivery.**
  - Each automation gets each event once in `automation_delivery`, at least once and in order.
  - The worker takes only the oldest waiting event of each automation. A failing event holds back later ones, so a
    receiver never sees them out of order.
  - Failures retry with exponential backoff: 30 seconds doubling to six hours, plus up to a quarter more at random. A
    longer `Retry-After` wins, up to a day.
  - After ten tries the delivery is `failed`. A 401, 403, redirect or other 4xx is failed at once. The reader can
    retry failed sends from Settings.
  - A delivery in progress when the server stops is still waiting, and goes again after the restart.
- **Dead letters.** Failed deliveries stay in the automation's history, the last hundred per automation, until the
  reader retries or deletes them. There is no separate dead-letter queue: the reader's history is it.
- **A library that has to be linked again** makes its events wait. They are looked at every five minutes, no try is
  counted, and events about other books go first. Those about the same book keep their order. Settings says what they wait for. They are sent once the
  library is linked again.
- **Pausing** keeps the queue. Resuming sends what waited, in order.

**Alternatives considered:**
- Emitting from the HTTP routes rather than the stores: rejected. Agents' changes (MCP), TV changes and device queues
  would each need their own call.
- Keeping the full event JSON in the outbox: rejected. It keeps readers' text at rest and goes stale when notes
  change.
- An in-memory bus: rejected. It loses events on restart, and delivery must be at least once.

## Privacy and permissions

- **Private books.** A book the reader keeps private from AI is private from automations too. Its notes and
  highlights make no events at all. Its other events carry `textWithheld: true` and no text. A Markdown export of it
  keeps only the book's details.
- **Excerpt caps.** Quotes are capped at 1,000 characters and notes at 4,000, as for an agent's notes over MCP (#109).
  Events carry only what the reader highlighted or wrote, never passages of the book. So the spoiler fence holds:
  nothing goes beyond what the reader marked.
- **Chapter names.** A webhook gets the name from the book's contents beside the number: `chapter.name` for a finished
  chapter, `highlight.chapterName` for a note. A Markdown export puts it above the notes. The names are only of chapters
  the reader marked or finished, and a private book's finished chapter has none. A plugin's hook hears the name
  when it exports `event-chapters` (plugin API 2.10): the host calls `named` just before `deliver`. The event itself is
  as it was, so a plugin built before that works unchanged.
  In Rust, write `wordperch_plugin::export!(MyPlugin, chapter_names)` and ask `wordperch_plugin::chapter_name(&event)`.
- **Visibility.** Each event's book is checked again when it is sent, against the reader's libraries, the owner's
  narrowing and their age limit, as for an agent. A `book.added` goes only to readers who can see that book; the rest
  skip it.
- **Consent per automation.** Nothing is sent until a reader adds an automation and chooses its events. Changing the
  events stops anything waiting that is no longer chosen. Each reader manages only their own automations, and another
  reader's are as missing as ones that never existed.
- **Secrets.**
  - A webhook's signing secret is made by the server and shown once.
  - A Readwise token is entered once and never shown again.
  - Both are sealed with the installation key for that reader and automation, in `automation.secret`.

  The vault's table only allows library and intelligence credentials, and changing that would mean rebuilding it. The
  sealing uses the same key and the same context binding as the vault.
- **Where webhooks may go.**
  - https only; plain http only when the owner allows the home network.
  - No credentials in the address, and redirects are not followed.
  - The address is checked again before every send, so a name that later points inside is refused. It never reaches
    this machine or link-local addresses, and the home network only with the owner's setting.
- **Plugin hooks.**
  - A hook declares the events it takes. The plugin must hold `events:<kind>` for each, plus `network:` for every host
    it sends to, and the owner approves both before it runs. The host refuses a hook that takes an event not granted.
  - A registry plugin's hook serves a reader only once that reader turned the plugin on (#95).
- **Receipts.** Each automation lists its recent sends: kind, when it happened, the result and the reason. That is
  the reader's record of every outbound transfer. Reasons never carry the reader's text or a secret.

## Scheduling

Not in this deliverable. Plugins already have `PluginContext.schedule` for their own periodic work, at most once a
second and stopped with the plugin.

Reader-facing schedules (a weekly digest, say) would be a seventh event kind, `schedule.fired`. A row per automation
would hold its cron expression, at most hourly, and the same outbox would deliver it. Its resource limit would be the
automation limit (20 per reader) times the cadence.

That waits for a target that needs it. The first targets react to what readers do.

## Export or sync

Export only, for now. Every target is one-way, and WordPerch stays the record of the reader's notes.

The Markdown export writes each book's file from WordPerch's state every time, so edits made in Obsidian to a file
WordPerch writes are overwritten. Readers who want to annotate in Obsidian keep their own notes in other files.

Two-way sync needs a conflict model, as the legacy Markdown vault's sync had (`vault_sync_conflict`). It would also need
a way to read back from each target, which Readwise and webhooks don't offer. It is left for a target that can do it,
such as a Git-backed vault.

## What readers see

Settings → Automations lists what the reader can automate on this server, and why a target isn't available, such as
no export folder set by the owner. Then it lists each automation with:
- what it sends and its last result in plain words;
- the number of events waiting;
- Paused;
- Send a test, which never sends the reader's data. For Readwise it checks the token at `/api/v2/auth/`; for Markdown
  it checks that the folder can be written;
- Try failed sends again;
- Recent sends;
- Delete.

## First targets

| Target | Sends | Notes |
|---|---|---|
| Markdown folder | One file per book under `<export root>/<reader digest>/<folder>/`. | Front matter (`title`, `authors`, `wordperch-book`, `finished`, `updated`, `tags`), then the reader's highlights and notes grouped by chapter. Rewritten atomically from current state, so repeats change nothing. Readers' folders are named by a digest of their id. |
| Signed webhook | Each event as JSON. | `X-WordPerch-Signature: sha256=<hex>`, an HMAC-SHA256 keyed with the secret over `<timestamp>.<body>`, with `X-WordPerch-Timestamp`. |
| Readwise | Highlights and notes, to `POST /api/v2/highlights/`. | `Authorization: Token …`. Each highlight has `text`, `title`, `author`, `note`, `category: books`, `source_type: wordperch`, `location` (chapter) and `highlighted_at`. |
| Plugin hook | Each event the reader chose, to the hook's `deliver`. | `hook-failure` (`retry`, `retry-after-seconds`) controls retries. |

Anki is not built in. It has no HTTP API of its own, and AnkiConnect runs on the reader's computer, which the server
can't reach. A plugin hook can send cards to an AnkiConnect the reader exposes, or to a sync service.

## Verification

```bash
tools/dev/cargo nextest run -p wordperch-notify
python3 tests/integration/conformance.py   # includes the automations scenarios
```

The unit tests in `wordperch-notify` cover backoff, target order, address rules, the answers each target maps to and
what a reader is told of each hook delivery. The conformance suite's automation scenarios
(`crates/conformance/src/suite/automations.rs`) run with synthetic readers, the stand-in receivers of
`tests/integration/receivers.py` and a scratch export folder. They cover:
- adding, changing, testing and retrying automations;
- signatures and idempotency keys;
- the Readwise shape and Markdown output;
- sending readers' events in order.

Readwise and real accounts are never contacted.

## Later

- Scheduled triggers.
- Two-way sync.
- A plugin kit template for hooks (`wordperch-plugin new hook`).
- Exporting automations in the reader's archive.
- An owner view of automations' totals.
