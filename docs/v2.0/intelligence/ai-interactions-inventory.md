# AI interactions inventory

This is every AI process WordPerch can start, recorded on 2026-12-14 against `main` at 1cfd3d38 for [#211](https://github.com/StevenBuglione/wordperch/issues/211). An AI process is anything that sends a reader's text, a book's text or audio to a model.

**Update · December 17, 2026.** Rows 9, 13 and 14 and the in-memory `RuntimeBroker` actions were removed with the device-side runtime in [#260](https://github.com/StevenBuglione/wordperch/issues/260). Their file references below describe the code at 1cfd3d38. See [Device-side runtime retired](implementation.md#device-side-runtime-retired-2026-12-17).

#211 redesigns these into one chat engine with visible activity, and that redesign has to cover every row below. File and line references point to `main` at that commit. Paths are relative to `services/server/src/main/kotlin/wordperch/server/` (server), `ui/screens/src/commonMain/kotlin/wordperch/ui/screens/` (UI) and `shared/client/src/commonMain/kotlin/wordperch/client/WordPerchClient.kt` (client).

## Summary

| | Count | Rows |
|---|---|---|
| Reader-facing AI processes on a household server | 9 | 1–9 |
| Owner or server background AI processes | 3 | 10–12 (12 has no client caller yet) |
| Preview processes, available only on a loopback install with preview flags | 2 | 13–14 |
| Stream to the UI | 2 kinds | the study path (2–5, 9) and Talk (8) |
| Stop that cancels on the server | 8 | 2–5, 8, 9, 10, 14 |
| Stop that only drops the client request | 3 | Ask (1), Word (6), X-Ray Describe (7) |
| Name the provider or account while running or on the result | 7 | 2–5, 7, 8, 9 |
| Show elapsed time | 0 | |
| One place that lists all running AI tasks | 0 | |
| Keep no receipt or record | 2 | Home edition (11), preview demos (14) |

## Providers today

- **Home Library** is the server's own pinned Ollama model, through `LocalReadingProvider` and `OllamaProvider`.
  - It answers one request at a time: `admission = Semaphore(1)`, `providers/OllamaProvider.kt:82`. A second request waits, with nothing on screen to say why.
  - The owner grants it per reader (`local_provider_grant`).
- **Reader accounts** are set up in `providers/AccountRoutes.kt`:
  - **Claude** serves Explain only, through `AgentClaude`.
  - **ChatGPT/Codex** serves Explain and voice, and only for the operator.
  - **OpenRouter** serves all six reading tasks, and only through OpenCode.
- **Never called today:**
  - `OpenAiKeyProvider` is defined but never constructed.
  - Plugin reading providers are checked for readiness, but no task is ever sent to them.
- **How a provider is picked.** `Intelligence.resolve` (`providers/Intelligence.kt:69`) uses the reader's choice for the task, or `auto`, which means granted Home Library models only. An account choice never falls back to another route.
- **What `Intelligence.record` does** (`Intelligence.kt:153`). It writes the `ai_operation` receipt and enforces:
  - the owner's daily and monthly request limits;
  - spend consent;
  - one running account task per reader;
  - book privacy.

## Processes

"Study path" below means the client's `study()` (client:410/502). It POSTs `…/books/{id}/intelligence/prepare`, then `…/intelligence/run`, and reads NDJSON frames back. A cancel is `POST …/intelligence/operations/{id}/cancel` (`intelligence/ConnectorRoutes.kt:159` at that commit, now `intelligence/StudyOperationRoutes.kt`). Older servers fall back to `POST …/books/{id}/study`. TV calls use the same paths with an `/api/v2/display` prefix.

### Reader-facing, on a household server

| # | Process | Trigger (screen and control) | Fg/Bg | Server route | Providers | Streams | Stop | Where status shows today |
|---|---|---|---|---|---|---|---|---|
| 1 | **Ask** | The Ask tab or mic (`Chrome.kt:144, 226, 253`), reader Ask (`reader/TouchReader.kt:1226`, `tv/TvReader.kt:610`), and Ask from Word, X-Ray, Catalog, Search, a note, Debrief and the phone remote, all through `AppModel.ask` (`AppModel.kt:507`). In the reader on phone, tablet and web it opens as a side pane or sheet; elsewhere, and on TV, it is full screen. The TV has suggested questions only. | Fg | `POST /api/v2/books/{id}/ask` (`assistant/AssistantRoutes.kt:165`) → `Library.ask` (`library/Library.kt:3197`) | Home Library or OpenRouter. Claude and ChatGPT only when it explains a note. | No, single JSON | Stop drops the client request only: "Stopped. Your server may still finish the work, but nothing will be shown." (`study/Ask.kt:194`). Minimize keeps it running with no indicator (`study/AskPane.kt:122`). | "Finding passages…" and a skeleton. On error, plain-word messages for limits, consent and provider problems. On success, a footer "AI answer · From Chapters…" (`Ask.kt:504`). **No provider, account or time.** A per-question model picker (`Ask.kt:202`). |
| 2 | **Recap / Catch me up** | Ask "Catch me up", Home catch-up "Recap", Debrief "Recap", Catalog "Recap … so far", or a typed question that reads as a recap (`study/StudySurface.kt:48`) | Fg | Study path → `planStudy` (`Library.kt:3513`) | Home Library or OpenRouter | NDJSON progress frames carry the passages it found; the text itself is not streamed | Stop cancels on the server (client:538) | A progress band, e.g. "Finding where you left off…". A route line naming provider and account (`StudySurface.kt:359`). "Review paused" with the reason. On phone and web, the "About this answer" receipt sheet. |
| 3 | **Quiz generation** | "Quiz me", "Test myself", "Another round", "Resume quiz" (Home, Debrief, Ask, study results) | Fg | Study path, mode `quiz` | Home Library or OpenRouter | As row 2 | As row 2 | "Preparing your questions…". A model picker for the next round only (`study/StudyQuiz.kt:90`). Grading runs no model. |
| 4 | **Explain** (a note or highlight, with Meaning, Simplify and other lenses) | Note detail → Explain tab (`notebook/NoteDetail.kt:127`), and the lens chips re-run it. Also on TV. | Fg | Study path, mode `explain` | Home Library, OpenRouter, Claude (the Meaning lens only), ChatGPT (operator) | As row 2 | As row 2 | "Reading your passage…", "Explain with {account}", "AI explanation" |
| 5 | **Compare with a second model** | Model picker → Compare, on Explain or Recap results (`StudySurface.kt:513`) | Fg | Study path with `compareTo` | Whichever model is picked | No | Leaving cancels it on the server | "Asking {model}…". A paid comparison asks for a cost confirmation first. |
| 6 | **Word: Define and Translate** | Long-press a word (`reader/TouchReader.kt:2207`). Define runs when the sheet opens; Translate runs when its tab is chosen. **Not on TV.** | Fg | `POST /api/v2/books/{id}/word` (`AssistantRoutes.kt:209`). The local dictionary is tried first. | Home Library or OpenRouter | No | Closing the sheet drops the request only | "Looking up {word}", then "Defined by your server's AI" or "Server dictionary" (`reader/WordSheet.kt:121`). No picker on the sheet. |
| 7 | **X-Ray Describe** | X-Ray → a person or place → Describe (`reader/Xray.kt:264`, `TvReader.kt:987`). The X-Ray list and pages themselves run no model. | Fg | `POST /api/v2/books/{id}/xray/person` (`AssistantRoutes.kt:201`) | Home Library or OpenRouter | No | Its button turns into Stop, which drops the request only: "Stopped. The server may have started work." (`Xray.kt:171`) | "Preparing a description…", then "From your reading · {model}" |
| 8 | **Talk** (voice conversation) | Reader → Talk (`TouchReader.kt:1185`). Android, iPhone, iPad and web; the TV has no voice transport (`AppModel.kt:761`). Offered only when `GET /api/v2/me/voice` allows it. | Fg session, up to 15 min | WebSocket `/api/v2/me/voice/live` (`providers/VoiceRoutes.kt:123`) | The operator's ChatGPT voice only | **Yes**: partial "Heard" and "Answer" frames and audio | Stop sends a cancel frame; End closes the socket | Phase text, a "Microphone on" chip and "Account: ChatGPT" (`voice/VoicePanel.kt:97`). No picker. |
| 9 | **Explain on your computer / with your ChatGPT plan** (retired in #260) | Model picker → highlight or personal options (`StudySurface.kt:515`) → `notebook/HighlightReview.kt:62` | Fg, waits for approval on the reader's device | Study path, routed by `RuntimeBroker` | The reader's paired device | NDJSON | Back cancels on the server and stops the device | "Waiting for approval", "Plan limit reached", "Request declined". Server side this is a preview; see row 13. |

### Owner and server background

| # | Process | Trigger | Fg/Bg | Server route or worker | Providers | Stop | Where status shows today |
|---|---|---|---|---|---|---|---|
| 10 | **Prepare books** (chapter summaries, the "X-Ray guide") | Admin → AI and X-Ray → "Prepare N books" or Schedule (`setup/Admin.kt:2133`) | **Bg**: `metadata_job` worker (`Main.kt:442`), up to 24 model calls a book | `POST /api/v2/metadata/batches`, `…/schedules` (`MetadataRoutes.kt:127, 162`) | Home Library only | Cancel and Retry on the admin Jobs table | Admin Jobs table, refreshed every 4 s while work runs. Readers see an Inbox alert "X-Ray guides ready" and the X-Ray "Book guide". |
| 11 | **Home edition** (row titles and theme tags for Home) | The owner turns on AI for Home (`PUT /api/v2/admin/home`), plus an hourly loop (`library/HomeEditions.kt:452`) | **Bg** | `HomeEditions` loop → `model.draft` (`HomeEditions.kt:322, 405`) | Home Library only; it sends library metadata, not book text | None | **No receipt and no quota.** Only `GET /api/v2/admin/home` shows the result. |
| 12 | **Study prompt and study jobs** (one question, queued or scheduled) | **Retired in M10 (#271).** The study prompt and queueing a job are gone; stored jobs can still be read and cancelled. | Fg (`study-prompt`) or Bg (`study_prompt_job` worker, `Main.kt:411`, polled) | `POST /api/v2/editions/{e}/study-prompt`, `…/study-jobs` (`study/StudyRoutes.kt:94, 158`) | Home Library only | `DELETE …/study-jobs/{id}` stops the result from being published. A model call already running isn't interrupted (unverified). | Job row and receipt |

### Previews (loopback install with preview flags only)

| # | Process | Trigger | Route | Notes |
|---|---|---|---|---|
| 13 | **Explain through the paired runtime** (row 9's server side, retired in #260) | As row 9 | Study path → `RuntimeBroker.explain` (`intelligence/RuntimeBroker.kt:406`). The device polls `POST /api/v2/intelligence/runtime/events`. | Needs `WORDPERCH_PERSONAL_PASSAGES` or `WORDPERCH_CONNECTOR_DEMO` (`Main.kt:321`). Holds the request up to 70 s. |
| 14 | **Connector demo, plan trial, companion practice** (retired in #260) | Settings → Intelligence → "Try sample", "Request sample", "Request explanation" (`settings/CompanionPractice.kt`, `Settings.kt:2036, 2115`) | `POST /api/v2/intelligence/demo`, `/plan-trial`, `…/intelligence/companion` (`ConnectorRoutes.kt:81-97`), polled every 1.5–1.8 s | Uses sample text; a live plan trial runs on the reader's own ChatGPT plan. **Status is kept in memory only, with no receipt.** It can be cancelled. |

### Looks like AI, but runs no model

These matter to the redesign because readers may expect them to show up as AI activity:
- **Chapter Debrief** (`assistant/Debrief.kt`).
- **X-Ray lists and pages.** Only Describe (row 7) runs a model.
- **Notebook suggestions and "Suggest changes".** Note suggestions are rule-based heuristics, and Suggest changes uses an on-device `LocalProposer`.
- **Quiz grading.**
- **Dictation.** It uses the operating system's speech recognition, and the server's `ingestDictation` is not wired up.
- **Assistant turns** (`/api/v2/assistant/turns`). Deterministic, and no client calls it.
- **MCP tools.** They read data only.
- **Automations, and the `Jobs` queue.** The queue runs backup, PDF pages and catalog syncs.
- **Voice bookmarks.** These use sample text.
- **Plugin views and actions.** Core sends nothing to a model. Whether a plugin calls one itself is unverified.

## OpenUI today

- **Ask answers** are a small OpenUI Lang program, checked on the server.
  - The model only chooses the layout; the server evaluates it with OpenUI's Kotlin runtime (`assistant/ReadingUi.kt`, `Ask.kt:442`).
  - Allowed components: `Stack`; evidence (`Sources`, `Trail`, `Compare`); blocks (`Summary`, `Recall`, `Practice`); an `Entry` form with fields (`Thought`, `Idea`, `Reason`, `Question`, `Answer`, `Tags`); and `Study*` versions of every study block and quiz kind.
  - The client renders them in `study/AnswerLayout.kt`, `StudyForm.kt` and `StudyEvidence.kt`.
- **Note proposals** ("Suggest changes") use an OpenUI component family checked on the client (`notebook/NoteProposal.kt`). They are produced on the device, not by a model.
- **Not OpenUI.** Recap, Quiz and Explain results arrive as a server-checked `StudyPage` of typed blocks (`shared/core/.../ReadingStudy.kt:52`). It uses the same vocabulary that Ask's OpenUI can embed as `Study*` components, but it is not sent as OpenUI Lang. Word, X-Ray Describe, Talk and the admin jobs are plain text or native screens.

So the closed OpenUI catalog already covers citations, recall and practice, quiz kinds and entry forms. The new chat needs it to grow:
- word cards;
- X-Ray entity cards;
- recap timelines, which today are only a `Timeline` study block;
- confirmable action cards backed by the #202 action contracts.

## Where AI status shows today

Nothing lists running AI tasks in one place, and nothing shows elapsed time. Status is spread over:

- **On screen while it runs:** a different loading line on each surface. The study path also names the provider and account; Ask, Word and Describe don't.
- **Settings → Intelligence → Usage:** totals for the last day and 30 days against limits, reported cost and "Cost unknown". Reader sessions only, never on TV.
- **Settings → Intelligence → Recent activity** (`settings/Activity.kt`):
  - It lists the last 20 receipts from 30 days, with task, start time, state, provider, model, tokens and cost.
  - It refreshes every 5 s, but only while the page is open and something is in progress.
  - Its source is `GET /api/v2/me/intelligence/usage` (`AssistantRoutes.kt:119`).
  - Only receipt-writing processes appear, so Home edition, previews and Talk sessions that never connect are missing.
- **"About this answer":** a receipt for study results, on phone and web only.
- **"What your server's AI read"** (`GET /api/v2/me/ai-log`): Ask history and metadata jobs, loaded once.
- **Admin:** the AI and X-Ray Jobs table, per-reader usage totals, and the last 20 agent runs per program (`GET /api/v2/admin/agent-runtime`, kept in memory).

### Running work on the server lives in seven places

1. `ai_operation` rows with state `started`, per reader. A sweep marks them unknown after 15 minutes (`Intelligence.kt:274`).
2. The `study_prompt_job` table.
3. The `metadata_job` table.
4. In-memory study tickets (`StudyOperations`). These are readable one id at a time.
5. In-memory `RuntimeBroker` actions. Also readable one id at a time. Removed in #260.
6. `ReaderProviders.running`: one running task per reader per account (`ReaderProviders.kt:277`). There is no route to list it, and only signing out stops it.
7. The Home edition loop, which keeps no record.

## What this means for #211

- A server task list (`/me/ai/tasks`) needs every row above to report into it. That includes Home edition and Talk, which today keep no or partial records.
- It also needs a real server-side cancel for Ask, Word and Describe, whose Stop today only drops the client request.
- Steps are not streamed anywhere except the study path's progress frames and Talk's partial transcripts. Ask, Word and Describe need step events to show "Reading chapter 3", "Checking your notes", "Writing".
- Each account runs one request at a time (`ReaderProviders.running`), and Home Library's own runtime admits one request at a time. The Activity view should show a queued task as **Waiting for the free model, 1 ahead**, not as a silent spinner.
- Talk is fixed to the operator's ChatGPT voice. Word and Describe have no per-request choice, and Ask's picker applies to the next question. A model chip in the composer should replace all of these with one choice per thread, remembered as the default for new threads in that mode.
- OpenRouter runs only through OpenCode. That stays additive: Claude and ChatGPT keep their own sign-ins and their own rows.

## References

The redesign takes interaction patterns from these products and projects, not their assets, logos, colors or copy. WordPerch keeps its own look. Checked on 2026-12-14.

### Products

| Source | What we adopt | Why |
| --- | --- | --- |
| [ChatGPT app](https://help.openai.com/en/articles/20001354-choosing-a-model-in-chatgpt) | The model and thinking-level choice sits in the composer, not the header. A choice stays selected for the thread's follow-ups. Tools and long jobs start from the composer's **+** menu. Sidebar search covers every chat. Long-press a chat to archive or delete it; delete is final. Long jobs show a plan you can edit, progress you can interrupt, and a notification when done ([deep research](https://help.openai.com/en-us/articles/10500283-deep-research-in-chatgpt), [search](https://help.openai.com/en/articles/10056348-how-search-works-in-chatgpt), [archive](https://help.openai.com/en/articles/8809935-deleting-and-archiving-chats-in-chatGPT)). | Readers already know these places. A picker in the composer is visible at the moment of asking, so the reader sees who answers before sending. |
| [Claude app](https://support.claude.com/en/articles/8664678-change-the-model-effort-and-thinking-settings) | The model name is a control in the message box, with effort in the same list. While it works, a row shows **Thinking** with an elapsed timer. When done, it collapses above the answer and expands to a summary ([extended thinking](https://support.claude.com/en/articles/10574485-using-extended-thinking)). Research starts from **+** and shows an active indicator at the bottom of the chat ([research](https://support.claude.com/en/articles/11088861-using-the-research-feature)). | The elapsed timer and collapsed summary answer the owner's "what is running" question without a separate screen. |
| Claude Code transcript | Each step is one line: a verb, its target and a status mark. Runs of the same step group into one line ("Read 3 files"). A live line shows elapsed time and how to interrupt, and expanding a line shows its detail. | This is the step grammar the owner asked for. It stays readable at a glance and expands only on request. The UI never names Claude Code. |

Not verified from official sources, and taken from community posts only: ChatGPT's send/stop toggle, regenerate, copy and edit on mobile, its "Thought for Ns" label, and Claude mobile's tool and search steps. Both apps behave this way on the web, and the design follows that.

### Open-source projects

| Project | License | What we adopt |
| --- | --- | --- |
| [Open WebUI](https://github.com/open-webui/open-webui) | Open WebUI License (BSD-3 plus a branding clause). Patterns only, no code. | Status history collapsed to its latest line, expanding to a dot-and-line timeline (`ResponseMessage/StatusHistory.svelte`). Grouped steps with tense ("Searching 3 times" becomes "Searched 3 times"). Headers that change from "Working for N seconds" to "Worked for N seconds". Search with typed filters (`tag:`, `pinned:`, `archived:`). |
| [LibreChat](https://github.com/LibreChat-AI/LibreChat) | MIT | Curated presets at the top of the model menu, grouped by account, with search (`Chat/Menus/Endpoints/ModelSelector.tsx`). Tool progress and approve-and-resume (`Messages/Content/ApprovalContext.tsx`). We do not follow its header placement. |
| [LobeHub](https://github.com/lobehub/lobehub) | LobeHub Community License (Apache-2.0 plus a commercial term for derivatives). Patterns only, no code. | Model chip in the composer action bar with effort in the same popover (`ChatInput/ActionBar/Model`). Three views per tool: a one-line inspector with status and time, a result card, and an approval block. A pending bar above the composer while a run waits for the reader. |
| [assistant-ui](https://github.com/assistant-ui/assistant-ui) | MIT | Action bar (copy, edit, retry) shown on the last answer. A branch picker after edit or retry. Reasoning and tool parts grouped into one disclosure. Tool status `running`, `requires-action`, `complete` and `incomplete` (cancelled, error, length). An approval card with request, running, done and denied states. |
| [Vercel chatbot](https://github.com/vercel/chatbot) and [AI SDK](https://ai-sdk.dev/docs/ai-sdk-ui/chatbot-tool-usage) | Apache-2.0 | Model selector in the composer toolbar, with send turning into Stop. A message is an ordered list of parts (text, reasoning, tool and step boundaries). Tool states: `input-streaming`, `input-available`, `approval-requested`, `approval-responded`, `output-available`, `output-denied`, `output-error`, each with a fixed label and icon. History grouped by Today, Yesterday and older. |

The server task store and its step events (slice a) follow the AI SDK part and state model: every step and action card moves through those states, and Activity rows are built from them. All of these projects are React or Svelte, so we port patterns to Compose. If any code is copied, it must come from an MIT or Apache-2.0 project, with credit in the commit and in this section (Apache-2.0 also needs its NOTICE).

### WordPerch and platform guidance

- **OpenUI in WordPerch** (`ReadingUi.kt`, `study/AnswerLayout.kt`): extended with the word, X-Ray entity, timeline and action cards. Recap, Quiz and Explain move into it from the typed `StudyPage`.
- **Apple HIG:**
  - [Sheets](https://developer.apple.com/design/human-interface-guidelines/sheets): the model sheet and Activity use medium and large heights with a grabber, one sheet at a time.
  - [Keyboards](https://developer.apple.com/design/human-interface-guidelines/virtual-keyboards): the composer and model sheet stay above the keyboard.
  - [Progress](https://developer.apple.com/design/human-interface-guidelines/progress-indicators): steps say what is happening, show elapsed time and offer Stop.
  - [tvOS focus](https://developer.apple.com/design/human-interface-guidelines/focus-and-selection) and the lack of pull-down menus on tvOS: TV uses focusable buttons and a list, never a menu.
- **Material 3:**
  - [Input chips](https://developer.android.com/develop/ui/compose/components/chip): the removable book context chip.
  - Suggestion chips: follow-ups.
  - [Modal bottom sheets](https://developer.android.com/develop/ui/compose/components/bottom-sheets): the model sheet and Activity.
  - [TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system): one focused element, scale and fill, a D-pad path to every control.
