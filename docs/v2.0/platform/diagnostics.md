# Diagnostics

Decision record for [#325](https://github.com/StevenBuglione/wordperch/issues/325). The server records how it and the readers' devices are doing: errors, crashes, timings and failed requests. The records stay on the reader's own server. Nothing is sent anywhere until the server's owner enters the address of a collector they run. No WordPerch address exists for this.

The owner reads them on the phone in [**Your server › Problems**](#the-problems-page), or from the [command line](#one-file). A reader finds development mode in **Settings › Help**.

## Two levels

The everyday level is always on. Development mode is off until a reader turns it on for their own account.

| What | Everyday | Development mode |
| --- | --- | --- |
| Failed and slow requests: the kind of request, status, time and database time. "Slow" is 2 seconds or more | Yes | Yes |
| Every request in order, with the path and any search in it | No | Yes |
| Averages, longest times and error counts for requests, database, jobs, plugins, library calls and AI answers | Yes | Yes |
| Jobs, plugin calls and library calls that failed or were slow | Yes | Yes |
| All plugin calls, library calls and AI tools behind a request | No | Yes |
| Server warnings and errors: the place in the code, its fixed wording and the kind of error | Yes | Yes |
| The error's own text, without secrets | No | Yes |
| An AI answer: provider, model, [how it ended](#what-is-recorded-about-an-ai-answer), time to its first word, time in all, how many steps, stretches of thinking and passages it used | Yes | Yes |
| The question, the prompt, the thinking the reader was shown, each tool's input and result, the passages in them, the answer | No | Yes |
| A connected agent's calls: the tool's name and the result. A book it may not see is recorded as `book_not_found`, the same as one that doesn't exist | Yes | Yes |
| What a connected agent asked for: arguments, shelf names, books | No | No |
| A device's errors, crashes and hangs: the kind and the places in the code | Yes | Yes |
| A device's frames, start, book opening and voice timings, app version, system and model | Yes | Yes |
| Taps, screen changes, searches and book ids from a device | No | Yes |
| What was said in live voice, as text | No | Yes |
| Recorded sound | No | No |
| Passwords, keys, tokens, cookies, sign-in and pairing codes | Never | Never |

Everyday records name the account and device they came from by id, so the owner can see whose device has a problem.

## How content stays out

Privacy rests on types, not on care at each call site. [`wordperch-signals`](../../../crates/signals) is the only way to record anything:

- An event is a declared type with declared fields. A field holds a `Label` (text fixed in the source), a `Name` (a short identifier that passes a filter, or `other`), a number, a yes or no, a cleaned stack or an id. None of them takes free text.
- Only `Content` holds free text, and making one takes a `Development` token. The hub gives that token only for an account whose development mode is on. The everyday level has no way to get one.
- `Content` is cleaned when it is made. [`clean.rs`](../../../crates/signals/src/clean.rs) removes passwords, keys, tokens, cookies, codes, addresses with a sign-in in them, the keys of a backup storage, recovery keys in any spelling, and long random strings. It would rather remove an ordinary word than keep a secret.
- `Debug` for `Content` prints only its length.
- A line from `tracing` is stored as its place, its fixed wording and a known kind of error. Its fields are kept only in development mode. Messages in the server's code are literals with fields, never text built from data.
- A device's report is read field by field. Error types, stack lines, screens and routes are matched against what WordPerch knows, and anything else becomes `other` or is dropped. A device's own text is taken only in development mode.

What a cleaner can't do is recognise a secret that looks like ordinary prose with nothing naming it, such as a passphrase a reader types into a chat. In development mode, a chat is recorded as it was written. That is why the mode is off by default, ends by itself and is never sent on.

## What is recorded about an AI answer

An answer is recorded after the checks that decide what the reader may see, never before.

- **The prompt** is recorded when the server sends it. A question that was refused before that isn't recorded.
- **Thinking** is recorded as the reader was shown it. A sentence that tells something past their place, and everything after it, is in no record. A sentence with a name the book hasn't used is left out too, with the sentences after it that lean on it ("She…", "They…"). A chat without a book shows only steps, so its thinking isn't recorded either. The record then says why something was held back, in `wordperch.ai.thinking.held_back`: `unread`, `no_book` or `private_book`.
- **The answer's words** are recorded only when the answer finished. For any other ending the record says that words were left out, in `wordperch.ai.answer.held_back`.
- **A refused step** keeps its name and the reason, not what the model asked for.
- **Live voice** follows the same rules. What was said and thought is recorded once it is saved in the chat, and its steps share the talk's trace.

Each ending has its own result: `done`, `stopped`, `refused`, `blank`, `too_many_steps`, `too_much_text`, `out_of_time` or `failed`. Only `failed` counts as an error. The owner's page says the others in their own words.

**Why an answer or a talk failed** is in the everyday record too, for Claude, ChatGPT, OpenCode, a plugin's own program and live voice:

| Field | What it holds |
| --- | --- |
| `wordperch.ai.reason` | WordPerch's own name for the cause, such as `not_a_reply` or `unfinished` |
| `wordperch.ai.setting` | the setting that was wrong when a program started with more than WordPerch allows (`open`), such as `skills` or `tools` |
| `wordperch.ai.frame` | the form of the program's last message, such as `user/text` or `item.completed/tool_call` |
| `wordperch.ai.plugin`, `wordperch.ai.plugin.version` | the plugin that read the program's messages |
| `wordperch.ai.program.version` | the vendor's program, when the server started it |

A plugin gives its reason as a sentence, and a plugin isn't trusted to leave a reader's words out of it. So the sentence is never kept. The server looks it up in a declared list, [`reason.rs`](../../../crates/harness-api/src/reason.rs), and records the name it finds, or `other`. A filter wouldn't be enough here: one word of a book passes any filter. A test reads the shipped plugins and fails when one of their sentences has no name. To add a sentence, add it to the list with a name. What follows the colon in a sentence is dropped, except the setting of `open`: that is looked up in a second list there, and a setting that isn't listed is `other`.

The server works out the form itself from the message, so no plugin is asked for it. It takes only the values that say what kind a message is (`type`, `subtype`, `method` and the types inside), never its text. A value longer than 40 characters or with anything but letters, digits, `.`, `_` and `/` becomes `unnamed`.

**Where the time went** is in the everyday record of every answer, as names and milliseconds only. The first five are the parts of the wait before a program shows anything, one after the other. A program from a plugin has all five. The others are counted from the moment the question was asked, except `tools.ms`.

| Field | What it holds |
| --- | --- |
| `wordperch.ai.checks.ms` | checking the image, the reader's sign-in folder, the way out and the tools' address |
| `wordperch.ai.container.ms` | writing the program's settings, and making and starting its container |
| `wordperch.ai.program.ms` | from the start of the container to the program's first message |
| `wordperch.ai.session.ms` | from there until it has the question: connecting to WordPerch's tools, the vendor's sign-in and choosing the model |
| `wordperch.ai.model.ms` | from the question to the first sign of work: a thought, a step or a word |
| `wordperch.ai.asked.ms` | when the question left for the provider. Until then WordPerch was finding passages, or the question waited its turn |
| `wordperch.ai.first_thought.ms` | when the first thinking arrived |
| `wordperch.ai.tools.ms` | how long WordPerch's own tools worked in all. Two at once count once |
| `wordperch.ai.last_tool.ms` | when the last of them ended |
| `wordperch.ai.first_word.ms`, `wordperch.ai.last_word.ms` | when the first and the last piece of the answer arrived |
| `wordperch.ai.pieces` | in how many pieces it arrived. One piece means the program sent its text only at the end |

**Making a book private** deletes every development record about it for that reader, under every id the book goes by. The server also drops what a device sends about it later. An answer or a talk about the book that is still running records no more content, and only its everyday record remains.

## One id from tap to answer

A trace id follows the work. The app sends the W3C `traceparent` header, and the server makes an id when there is none or it isn't valid. The request, its database time, plugin and library calls, the AI turn, its tools and the agent program's MCP calls all carry the id. Jobs get an id of their own. Names follow OpenTelemetry's conventions (`http.route`, `gen_ai.request.model`), with `wordperch.` for the rest.

## Reports from devices

`POST /api/v2/me/diagnostics/reports` takes a batch from a signed-in device; a paired TV uses the same path under `/api/v2/display`. The server knows the account and the device from the sign-in and ignores anything a batch claims. Signed-out, revoked and API-key callers are refused.

| Limit | Value |
| --- | --- |
| Batch size | 256 KB and 200 entries |
| Batches | 6 a minute for each device |
| Entries | 5,000 a day for each device |
| Entry text (development mode only) | 16 KB |

One wrong field refuses the whole batch with 400. A time in the future counts as now, and one older than 14 days as 14 days ago. A batch id counts once, so sending it again is harmless.

- **The server is offline.** The device keeps a small queue, drops the oldest entry first, and sends the batch again with the same id. See [what the app does](#what-the-app-does).
- **The disk is nearly full** (less than 512 MB free). Recording pauses, development records are deleted, and the reply says `recorded: false`. The device drops the batch.
- **The server is busy.** Records wait in a queue of 4,096 records or 8 MB. When it is full the oldest go, and a counter says how many. A request never waits for a record.

## What the app does

[`DeviceReports`](../../../apps/flutter/lib/data/diagnostics/reports.dart) collects and sends. [`ReportHooks`](../../../apps/flutter/lib/reader/diagnostics/hooks.dart) listens to Flutter.

| Always | Only while the server says development mode is on |
| --- | --- |
| Flutter errors: the type and the places in the code | The error's own text |
| Crashes, hangs and memory stops from the last run | Taps, by the name of the control |
| A frame summary for each screen | Screens and books opened |
| Requests that failed or took over 3 seconds | Searches |
| Start and book-opening times, voice quality | |

- **Page turns.** `page_slide`, `page_curl`, `page_fade` and `page_scroll` break down the frames of `reader` by page turn style. The app counts the same frames in its `reader` summary, so the server keeps these four in its records and never counts them as problems. `focus` is a screen of its own, and its frames aren't in `reader`. With Reduce Motion, a turn counts as `page_fade`.
- **Late timings.** Flutter reports a frame's times up to a second after it was shown. `TurnFrames` notes the number of each frame in which a page moved, and the times find their style by that number.
- **Older servers.** One that doesn't know these names keeps them as `other`. Install the server before the app.
- **When it sends.** 5 seconds after start, every 3 minutes while open, and on going to the background. It waits while a finger is down, a page is turning or a list is moving.
- **The queue** holds 500 entries or 256 KB (64 KB in a browser) and drops the oldest first. It belongs to one server and account, survives a killed app, and is erased on sign-out.
- **Answers.** An unanswered batch goes again with the same id. A refused one (400, 413, 422) is dropped. A server too old to know the route (404, 405) isn't asked again for a day, and nothing is kept for it.
- **Trace ids.** Every request carries `traceparent`, with a new trace for each tap.
- **Android** gives the last run through its own exit reasons (Android 11 and newer). An uncaught exception also leaves its type and places in the app's own storage. See [`DiagnosticsBridge.kt`](../../../apps/flutter/android/app/src/main/kotlin/com/wordperch/app/DiagnosticsBridge.kt).
- **iPhone** uses MetricKit, which delivers crashes and hangs at the next start or up to a day later. See [`DiagnosticsBridge.swift`](../../../apps/flutter/ios/Runner/DiagnosticsBridge.swift). No crash service is added on either.

A small purple mark shows at the top of the phone while development mode is on, but never on the page of a book. A screen reader says "Development mode is on" for it, and the note in **Settings › Help** explains it.

## The Problems page

**Your server › Problems** lists what went wrong in the last 14 days, in plain words without codes: "Opening a book took too long", "A backup didn't finish: the disk is full". Records with the same sentence, account and device make one row. [`words.rs`](../../../crates/telemetry/src/words.rs) holds the sentences.

Making a backup, copying it to the owner's storage, fetching one back and restoring one are each recorded when they end, with the reason if they fail: "Copying a backup to your storage didn't finish: the storage refused the key". A warning the server logged while such a job failed belongs to that job, so it isn't listed as a problem of its own. It stays in the file and among the steps before.

A row opens a page for someone who has to fix it, from `GET /api/v2/admin/diagnostics/problems/{problem}` (the owner only):

- when it happened first and last, and how often
- the device, its model and system, and the versions of the app and the server at the time
- the technical codes, and the places in the code for a crash. For an AI answer or a live talk that failed, the code also says why, the form of the message that ended it, and the versions of the plugin and its program
- up to 12 everyday records from the half hour before, from the same device and account or the same trace.

**Copy** puts the page on the clipboard without the reader's name or the device's name. The page is built from everyday records only, so it has no book text, titles, searches or questions, whatever development mode recorded.

Sending a copy to a collector is in **Your server › Advanced**, because few people run one.

## Development mode

`PUT /api/v2/me/diagnostics/development` turns it on for the reader's account, on every device they use. `DELETE` turns it off, and `?delete=true` deletes what it recorded.

**It ends by itself after 24 hours.** It records what someone reads and asks, and people forget switches. A day is enough to repeat a problem and look at it, and turning it on again starts another 24 hours. A reader can turn it on only for themselves. Another reader's words are never recorded because of it.

`WORDPERCH_DEVELOPMENT_MODE=true` keeps it on for the owner's own reader accounts, with no end, for a development install. The app then shows it as `fixed`, and it can't be switched off there.

The owner sees which accounts have it on, never what it recorded. The owner's file and page hold everyday records only.

## Storage

Records live in `telemetry.sqlite3` in the state folder, apart from the library database. Losing it costs nothing, so a damaged or older file is started again.

| | Age | Size |
| --- | --- | --- |
| Everyday | 14 days | 16 MB |
| Development mode | 3 days | 64 MB |
| The whole file | | 160 MB at most |

The oldest go first. Deleted records are overwritten on disk.

- **Backups** leave the file out. A restore turns development mode off and keeps today's collector setting, so an old backup never starts recording or sending again.
- **A reader's export** doesn't include it. The reader has their own file for that.
- **Deleting an account** deletes its records and settings. Deleting a chat deletes every development record about it. Deleting a note deletes the development records that hold its id, its text or any earlier wording kept in its history (the last 200). A wording under 12 letters is too short to look for, so only the note's id finds it. Making a book private or deleting a reader's data about a book deletes the development records about that book. Records of a deleted account or chat that a crash left behind go within the hour.
- **AI and plugins** have no tool, permission or route to it, and neither have API keys.

## Sending to the owner's collector

`PUT /api/v2/admin/diagnostics/collector` takes an address and an optional key. The server then posts OTLP as JSON to `/v1/traces`, `/v1/logs` and `/v1/metrics` there. The key is sealed with the installation key and never shown again. The address must start with `https`, unless it is on the owner's own network. Most home collectors have no certificate, so plain `http` works for a private, link-local or loopback address, including the 100.64.0.0/10 range home VPNs such as Tailscale use. The server looks a name up when the owner enters it, and refuses `http` if any address it finds is on the internet (`collector_needs_https`), whatever the name ends in. A `.local` or single-label name that isn't answering yet is accepted, and another name that leads nowhere is refused (`collector_not_found`). The name is looked up and checked again at each connection, so one that moves to the internet later gets nothing, and the page then asks for an `https` address. With `http`, the key and the records cross the home network unencrypted. Redirects are not followed. Development records are never sent. If the collector is down, 32 waiting batches are kept, each is tried 4 times, and the page says what is wrong in plain words.

## One file

The owner's file is `GET /api/v2/admin/diagnostics/file`, and a reader's is `GET /api/v2/me/diagnostics/file`. Both are gzipped JSON lines. The first line says whether the file holds reading content. A device is a number in it, not an id.

From the command line, `wordperch diagnostics export <file.jsonl.gz>` writes the everyday records only, readable by its owner alone, and `wordperch diagnostics delete` deletes everything. On a server installed with the `wordperch` command, `wordperch logs` lists the recorded problems.

## Checks

- [`diagnostics/tests/planted.rs`](../../../crates/http/src/api/diagnostics/tests/planted.rs) plants book text, a note, a search, a chat message, thinking, a password, a key, a token, a cookie and codes in every kind of event and failure, then looks for them in the export, on the disk, in both files and on the owner's page.
- [`diagnostics/tests.rs`](../../../crates/http/src/api/diagnostics/tests.rs) opens a problem as the owner does, and [`records/tests/problems.rs`](../../../crates/telemetry/src/records/tests/problems.rs) checks its codes, versions and steps, and that every sentence is free of codes.
- [`mcp/tests/recorded.rs`](../../../crates/http/src/api/mcp/tests/recorded.rs) checks that a connected agent's calls leave only tool names and results, and that a private book looks like an unknown one.
- [`question.rs`](../../../crates/http/src/api/diagnostics/tests/question.rs) follows one AI question from the tap to the answer, and checks that a second reader leaves no words behind.
- [`answers.rs`](../../../crates/http/src/api/diagnostics/tests/answers.rs) checks what each ending of an answer leaves behind, and [`recorded.rs`](../../../crates/http/src/api/mcp/tests/spoken/recorded.rs) does the same for live voice.
- [`sending.rs`](../../../crates/http/src/api/diagnostics/tests/sending.rs) runs a stand-in collector.
- [`device_reports_test.dart`](../../../apps/flutter/test/device_reports_test.dart), [`report_hooks_test.dart`](../../../apps/flutter/test/report_hooks_test.dart) and [`diagnostics_pages_test.dart`](../../../apps/flutter/test/diagnostics_pages_test.dart) check the app's half. Set `PAGE_PICTURES` to a folder to save pictures of the pages.
- [`crates/telemetry`](../../../crates/telemetry) checks the limits over a long run, the nearly full disk and deletion from the disk.

## Not built yet

- The two pages on tablets, computers and TVs. Those devices do send reports.
- Spans for each database statement. A span covers each piece of database work instead, inside the work that asked for it, with the number of statements and writes in it. Timing every read on its own cost more than everything else the records do. These spans go only to the owner's collector. Without one, a request's own record carries its number of statements and its database time.
