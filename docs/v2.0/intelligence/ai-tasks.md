# AI tasks: one store, one stream, real Stop

[#212](https://github.com/StevenBuglione/wordperch/issues/212) is slices (a) and (b) of [#211](https://github.com/StevenBuglione/wordperch/issues/211). It gives the conversation redesign one place that says which AI work is running. The activity indicator, the Activity view and the chat all read it. The [AI interactions inventory](ai-interactions-inventory.md) lists the processes it covers.

## What counts as a task

A task is one run that sends a reader's text, a book's text or audio to a model. Features that run no model never register one: Debrief, X-Ray lists, note suggestions, quiz grading, dictation, a dictionary hit, and an Ask answered from a built view. So nothing in Activity looks like AI without being AI.

| Task kind | Where it registers | Stop |
|---|---|---|
| `ask`, `explain`, `recap`, `quiz`, `compare`, `word`, `describe`, `study_prompt` | `Library.runLocal`, the one path every reader-facing model call takes. Ask, Word and Describe are titled with the question, the word or the person. | It cancels the model call on the server. Ask, Word and Describe then answer `409 ai_task_stopped` instead of dropping the request. The study stream ends with "Stopped". The receipt is settled `cancelled`. |
| `prepare_books` | One background task per book in a metadata job. Each chapter is a step. | The owner stops it in Admin. The job ends partial or failed with `ai_task_stopped`. |
| `home_edition` | Each Home rows or Home tags call, as a background task. | Stopping it falls back to the rules, as any model failure does. |
| `talk` | One task per live voice session, with a listening or answering step. | It ends the session, as End does. |
| `preview` | Every connector sample, plan trial, companion practice and paired-runtime Explain, on the `RuntimeBroker` action. | It withdraws the request, as the screen's own Cancel does. |

- **Status:**
  - `queued`, while waiting for Home Library, which answers one request at a time; the step says so.
  - `running`.
  - `done`.
  - `stopped`.
  - `failed`, with the reason code.
  - `refused`, when it never ran: a limit, consent, a private book or the provider said no.
- **Provider:** the provider's #202 declaration supplies the label, the monogram and `via`.
  - The account line is `your plan`, `your account` or `your key`.
  - A free model (a `:free` id) shows as "Free · OpenRouter", with `free` set. The label comes from the server, so its wording changes in one place.
  - This server's own Ollama model is Home Library.
- **What was sent:** every model run records `sent` when its request leaves the server: how many passages and notes, and the destination by name ("Anthropic", "OpenAI", "OpenRouter", "your server"). A SENDING step says "Sent 6 passages to <model>" before "Writing". When the run ends, `summary` gives the collapsed line, such as "Read 6 passages".
- **Queue:** a queued task carries `queue`, its place in line and the reason (`model_busy` or `after_task`).
- **Retry:** `retryable` is set when the failure was the provider's, the network's or a restart's, or when a busy free model refused it.
- **Mode:** the thread preset the run belongs to: ask, explain, words, xray, recap, study or talk.

## Storage

- **Durable:** `ai_task` (migration V82) keeps each task for 30 days after it ends. A task still running when the server stopped reads as `failed` with `server_restarted`.
- **Live:** an in-memory registry, `AiTaskStore`. There is one per database, so a library switch keeps it. It holds each running task's job for Stop, and each reader's event flow.
- **The older stores** keep their own jobs: receipts for usage and limits, job tables for scheduling, study tickets for sealing. Nothing reads what is running from them any more.

## API

The paired TV uses the same routes under `/api/v2/display/me/ai/tasks`. The types are in `shared/core` (`wordperch.study.AiTasks.kt`), and the routes are in the [API contract](../../../contracts/v2/setup.openapi.json).

| Route | Answer |
|---|---|
| `GET /api/v2/me/ai/tasks` | `AiTasks`: `running`, and `recent` (seven days, at most 50, newest first). |
| `GET /api/v2/me/ai/tasks/events` | NDJSON. A `snapshot` of what is running comes first. Then a `task` frame (the whole task) on each start and status change, a `step` per step, `text` deltas while an answer streams, and a `ping` every 25 s. |
| `GET /api/v2/me/ai/tasks/{id}` | One task. Another reader's task is `404`. |
| `POST /api/v2/me/ai/tasks/{id}/cancel` | Stops the task on the server and returns it. A task that already ended comes back unchanged. |
| `GET /api/v2/admin/ai/tasks` | `AdminAiTasks`: background work in full, plus a count of readers' running tasks. It never includes a reader's question or book. |
| `POST /api/v2/admin/ai/tasks/{id}/cancel` | Stops a background task. |

## Client

`wordperch.client.AiActivity` (in `shared/client`) follows the stream for the signed-in reader:
- `tasks` lists running tasks first, then ended ones, newest first in each.
- `running` is the count the indicator shows.
- `task(id)` and `answer(id)` follow one task and its text so far.
- `cancel(id)` stops a task; `refresh()` reads the list again.

It reconnects with backoff and reads the list again after each reconnect. Against a server without these routes, `supported` turns false and nothing is retried.

## Not yet

- **Streamed text:** only providers that stream can send `text` deltas, and none of the reading providers does yet. Talk shows steps; its spoken answer stays on its own socket.
- **Threads:** the thread model (persistent titled threads, mode presets, messages carrying OpenUI payloads) is agreed with the #211 design lane before it is built. `AiTask.thread` is reserved for it.
- **UI:** the indicator, the Activity view and the chat belong to #211 slices (c) to (e).
