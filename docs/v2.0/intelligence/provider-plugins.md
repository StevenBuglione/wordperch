# Server-side provider plugins

[Core boundary](../platform/core-boundary.md) · [Providers](providers.md) · [Contracts](contracts.md) · [Qualification](qualification.md)

**Decision record · December 13, 2026 · [#96](https://github.com/StevenBuglione/wordperch/issues/96).** WordPerch Intelligence runs on the server through provider plugins. Each one implements one contract, `IntelligenceProvider`, in [`plugins/api`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/api/src/main/kotlin/wordperch/plugin/api/Intelligence.kt). Core keeps every policy decision, as the [core boundary](../platform/core-boundary.md#what-stays-in-core) requires. The device-side personal runtime retires once server-side providers cover its tasks.

## The contract

| Part | Type | What it carries |
| --- | --- | --- |
| Capability declaration | `ProviderDeclaration` | Id and label; `execution` (`IN_PROCESS` or `HARNESS`); destination, recipient and payer, which must match the shared `InferencePath`; account model; each task with its exact input and output modalities; the cost, data handling, licensing and sign-in text shown at consent and approval; and the recipe for a harness. `problems()` refuses an inconsistent or over-broad declaration before registration. |
| Branding | `Branding` | A monogram of one or two letters or digits, the provider's own site and, for a harness, the program that carries its requests, such as OpenCode for OpenRouter keys. Core draws every badge and name itself, as "OpenRouter through OpenCode", and never loads a provider's logo, colors or page. The site must be a host the provider declares or under the same domain. (#202, plugin API 1.13) |
| Model discovery | `ModelDiscovery`, `ModelInfo`, `IntelligenceProvider.models` | Where the models a reader may choose come from: `DEFAULT` (the provider's own, so requests name none: Claude), `DECLARED` (a fixed list), `CONFIGURED` (the one model this server names: Ollama, the OpenAI key, Codex, OpenRouter's named route, and OpenCode's one model per session, #160) or `ACCOUNT` (the reader's own account's list, read with their sign-in or key). `models(reader)` lists them; each id is what core passes back as `TaskRequest.model`, and a model may run only some of the declared tasks. (#202) |
| Live voice | `RealtimeVoiceProvider`, `VoiceRequest`, `VoiceSession`, `VoiceEvent` | Experimental. The conversation task alone, live, voice both ways, as 24 kHz 16-bit mono PCM. A session takes the reader's speech or a typed line and delivers what was heard (in pieces, then whole, named by turn), the answer in words and audio, any proposed action and one end. (#202) |
| Actions | `ActionCapability`, `ProposedAction`, `ActionGate` | Each action a provider may propose and the task it comes from. Only `bookmark`, from the conversation, is known. A proposal names the action and the reader's turn, never a place or text. Core takes it only when `ActionGate` admits it: declared, offered in this session, for a turn the reader finished, and once. Voice never implies an action. (#202) |
| Per-reader account | `ReaderAccounts`, `SignIn` | `status`, `beginSignIn` and `disconnect` for one named reader. `SignIn` exposes the provider's own page and domain, `prepare` (shape check, so a bad paste keeps the flow open), a single `submit` and `cancel`. Account models are `NONE`, `HOUSEHOLD_KEY`, `READER_SIGN_IN` and `READER_KEY`. |
| Request | `TaskRequest` | Reader, task, passages already fenced and approved by core, language and resolved model. Its `toString` prints the task only. |
| Result | `TaskResult`, `Draft`, `Usage` | A typed draft (`Explanation`, `Question`, `Summary`) that core still validates, plus usage: model, units, cost in millionths, the provider's own reference and every host contacted, including an agent's web requests. Unknown values stay null. |
| Failure | `ProviderFailure`, `ProviderProblem` | A category only (signed out, wrong account, cancelled, unavailable, failed, sign-in failed, code format, unsupported, credit, outcome unknown). The optional detail is safe for an operator. `CREDIT` means nothing was sent because the reader's credit or key limit can't cover the task. `OUTCOME_UNKNOWN` means the request was sent but whether it ran, or what it cost, can't be confirmed; nothing is retried and no usage is made up. |
| Cancellation | Coroutine cancellation | Cancelling `run` must stop the work and close the upstream request. Core cancels on the reader's request, on disconnect and when the caller goes away. |
| Container recipe | `HarnessRecipe` | The fields [#154](https://github.com/StevenBuglione/wordperch/issues/154) needs: program, version, vendor source over https, exactly one of SHA-256 and signature source, base image pinned by digest (or none, for an image built from scratch), launch mode (ACP, stream-JSON or app server), egress hosts, tool allowlist (`wordperch:<tool>` and `files:/work` only), sign-in method, whether the terms require the unmodified program, and memory and process limits. |

Core's side is [`ReaderProviders`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/providers/ReaderProviders.kt), which wraps any per-reader provider:

- Every call acts for the signed-in reader only. A request for any other reader is refused before the provider runs.
- The TV only shows a single-use QR reference that the same reader's phone redeems. The provider's page and code never involve the TV.
- Sign-in flows and handoffs are held by core under secret ids and expire after 10 and 5 minutes.
- Only one task per reader runs at a time, and only that reader can cancel it.
- A task runs only if its exact capability is declared **and** the reader's connection permits it on the shared inference path (`ReaderConnection.permits`). Claude (`InferencePath.CLAUDE`) and a reader's own OpenRouter key (`InferencePath.ROUTER_KEY`, [#172](#openrouter-in-process-provider)) are the server-held paths qualified today, so a new provider stays unavailable until its path is qualified in `shared/core`.
- Provider failures become `<provider id>_<problem>` reasons. An undeclared task or modality is `intelligence_conflict`.

## Route per task

**Decided December 13, 2026, by the parent session under the owner's delegation.** This reconciles [#154](https://github.com/StevenBuglione/wordperch/issues/154), which keeps plain HTTP providers in the server process, with [#157](https://github.com/StevenBuglione/wordperch/issues/157), which makes OpenCode the harness for API keys and OpenRouter. WordPerch chooses the route by **whether the task needs tools, not by provider**.

| Task | Route | Needs |
| --- | --- | --- |
| Tool-free: Explain, quiz, recap, word help, and any other single structured completion | A built-in in-process provider, `IN_PROCESS` with `READER_KEY` ([#172](https://github.com/StevenBuglione/wordperch/issues/172)) | Nothing beyond the server |
| Agent tasks that use tools: WordPerch MCP ([#109](https://github.com/StevenBuglione/wordperch/issues/109)), `/work` files, the web | The OpenCode recipe, `HARNESS` ([#157](https://github.com/StevenBuglione/wordperch/issues/157)), optional | Docker or Podman |

- The reader chooses a provider and an account once. WordPerch picks the route for each task. Both routes use the same key from the reader's vault ([#91](https://github.com/StevenBuglione/wordperch/issues/91)); the recipe route passes it into the container.
- Without a container engine, agent tasks show "Needs Docker or Podman on your server". Tool-free tasks keep working.
- Both routes record the same receipt and `Usage` shape, and keep [#68](https://github.com/StevenBuglione/wordperch/issues/68)'s guarantees: the named route only, a receipt that matches the provider's generation record, and cancellation that closes the upstream request.
- **Receipts on the recipe route match the generation record** ([#159](https://github.com/StevenBuglione/wordperch/issues/159), decided December 14, 2026). OpenCode exposes no generation ID, so the key relay that holds the reader's key outside the container reads it from each response on the way through. It keeps only the ID, finish, usage and outcome (`complete` or `client_closed`), and reads OpenRouter's `/generation` record for it. The receipt carries that ID as `reference`, and the cost and native token counts reconciled from the record. A record that never appears, or doesn't match, is an unknown outcome, as on the in-process route. The relay is part of the trusted path: it never reads or logs content. Cancelling closes OpenCode's request, the relay's and OpenRouter's, and is recorded as `cancelled` from the relay's `client_closed` and a record with no finish reason. On the free Meta upstream, OpenRouter's own `cancelled` flag stayed false on both routes, so it isn't required.
- **One model per session on the recipe route** ([#160](https://github.com/StevenBuglione/wordperch/issues/160), decided December 14, 2026). OpenCode 2.5.1 has no model allowlist: its built-in `openrouter` provider lists its whole catalog snapshot (341 models), and the provider `whitelist` and `blacklist` keys are dropped as legacy. So the recipe gives OpenCode a provider of WordPerch's own, `wordperch`, on the same bundled OpenRouter SDK, whose `models` holds only the model the reader chose for the feature, and enables only that provider. Three layers hold the choice:
  - **OpenCode.** The session's `model` option lists that one model. A switch to any other, under `wordperch` or `openrouter`, is rejected by OpenCode as `model not found`.
  - **The ACP adapter.** It refuses a session that starts on another model or offers more than one, never sends `session/set_model` or a `session/set_config_option` for the model setting, and logs each refusal. If an update shows the agent on another model anyway, it cancels the turn and takes no more prompts in that session.
  - **The key relay.** Every completion must name the pinned model, with no fallback list naming another; OpenRouter's model lists (`/models`, `/models/user`) are answered with that model alone, and other models' detail pages are refused. Each refusal is logged with the model it named. This holds whatever the key's limit is, so a reader's own key without a ceiling still can't reach a model they didn't choose.

## OpenRouter in-process provider

**Done December 14, 2026 · [#172](https://github.com/StevenBuglione/wordperch/issues/172).** [`OpenRouterProvider`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/providers/OpenRouterProvider.kt) is the in-process route for tool-free tasks: `IN_PROCESS`, `READER_KEY`, recipient `openrouter`, payer `personal-credits`.

| Part | What it does |
| --- | --- |
| Tasks | Every tool-free reading task, text in and text out, each one structured completion with its own strict JSON schema ([`RouterFormat`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/providers/RouterFormats.kt)). Explain, quiz and recap without a study set draft an `Explanation`, `Question` or `Summary`. Ask drafts an `Answer`, X-Ray an `Entity` named exactly as its subject, and Word a `Definition`, translated only when asked. Recap, quiz and Explain with a `StudySpec` draft a `StudySet`. An Explain set may cite only the passage it explains, and each item's kind comes from its mode's list ([#183](https://github.com/StevenBuglione/wordperch/issues/183)). Passages are numbered from 1 in the prompt and from 0 in a draft. Every draft passes `Grounding.check` in the provider, and again in core. A reply that doesn't fit its schema is `FAILED` and is never repaired. |
| Output budget | Each format has its own `max_tokens`: 600 for a single draft, a Word or an Explain, 900 for Ask, 800 for X-Ray, and 220 plus 155 per item for a study set, up to 2000. The price ceiling and the reply's token check use that budget. If the endpoint's `max_completion_tokens` is below it, nothing is sent (`UNSUPPORTED`). |
| Key | The reader's own key from the `intelligence/openrouter` slot of their vault ([#91](../platform/credential-vault.md)), used only for that reader's requests. It is checked with OpenRouter's `/key` before it is kept: a management key, or a key without a credit limit, is refused. It never appears in a failure, a result, a receipt or a log. A key OpenRouter refuses (`401`) marks the slot `needs_relink`, and the reader is signed out. Since [#17](https://github.com/StevenBuglione/wordperch/issues/17), an organization's key (`organization_id` set) is refused too, so the reader is always the payer. Disconnecting removes the key from this server only (`Removal.LOCAL_KEY`). **Disabling the key stays a manual step for the reader:** WordPerch holds only an inference key, which can't disable itself. The reader disables or deletes it on [OpenRouter's keys page](https://openrouter.ai/settings/keys), and Settings links there (`OpenRouterProvider.KEYS_PAGE`). |
| Named route | The server names one `RouterRoute`: a model, one endpoint tag and a price ceiling per task. Before sending, the account's own privacy filter (`/models/user`) must still list the model, or the task is `ACCOUNT` (#17). Every request sets `provider.only` to that tag, `allow_fallbacks: false`, `require_parameters: true`, `data_collection: deny`, `zdr: true` and a `max_price` from the endpoint's own prices. A request for another model is refused. A reply from another provider or model is an unknown outcome. Nothing is retried: one task sends at most one completion request. |
| Price and credit | Before anything is sent, the endpoint listing must name exactly one matching endpoint with numeric prompt and completion prices, no other paid billing dimension (cached prompt reads may only cost less) and support for `max_tokens` and structured outputs. Otherwise the price is unknown and the task is `UNAVAILABLE`. The ceiling bounds the prompt tokens by the request's size in bytes and the output by `max_tokens`. If the ceiling is above the route's, or above the key's remaining limit, nothing is sent (`UNAVAILABLE` or `CREDIT`). If it's above the reader's own bound for one request (`TaskRequest.maxCost`, from their [consent](implementation.md#usage-limits-and-uncertain-charges)), nothing is sent either (`QUOTA`). |
| Receipt | The reply's tokens and cost must match OpenRouter's generation record (`/generation`), read every 15 seconds for up to three minutes, since records lagged one to three minutes in #68's live run. A record names the catalog's dated slug (`model-YYYYMMDD:variant`), which `RouterRoute.names` accepts, and reports `streamed: true` for OpenRouter's own upstream call, which isn't matched. Its service tier may only be `default`. `Usage` carries the model, the record's native token counts, its cost in millionths of a dollar (rounded up), `USD`, the generation id as `reference` and the API host as the destination: the same shape the OpenCode route records. |
| Unknown outcome | A connection that ends after sending, a `408` or `5xx` other than `503`, an unfinished answer, a tool call, a missing id or a record that is missing or doesn't match are all `OUTCOME_UNKNOWN`, with the generation id in the operator detail when there is one. No receipt is made up. Known refusals before anything ran keep their category: `401` signed out, `402` credit, `429` and `503` unavailable, other `4xx` failed. An answer that ran but doesn't follow the schema or quote the passages is `FAILED`. |
| Cancellation | The answer streams (#17), so its first event names the generation, and the provider passes that id to `TaskRequest.onReference` before anything else. Cancelling `run` cancels the HTTP exchange with `cancel(true)` and closes the stream, which closes the connection. The JDK client keeps the connection open on `cancel(false)`, which a plain coroutine `await` sends, so the provider doesn't use it. A cancelled or unclear task is billed only as OpenRouter reports: `IntelligenceProvider.usage(reader, reference)` reads the generation record with that reader's key and sends nothing. Before the record appears it returns null. |
| Reasoning | When the endpoint lists `reasoning`, the request asks for `effort: minimal` with the reasoning excluded from the reply. In #17's live run, a reasoning model spent 555 of the 600 output tokens thinking without it, and 143 with it. |
| Inference path | `InferencePath.ROUTER_KEY` in `shared/core`: `openrouter`, `personal-credits`, the new `Permission.READER_KEY`, `Distribution.HOUSEHOLD`, text only, Explain, Ask, quiz, recap, X-Ray and Word. `ReaderConnection(Provider.OPENROUTER, reader)` permits only that path, only for its reader. The device fixture `InferencePath.ROUTER` is unchanged. |
| Failures | `openrouter_<problem>` in [`FailureStatus.kt`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/main/kotlin/wordperch/server/http/FailureStatus.kt). `openrouter_credit` is `402`. `openrouter_outcome_unknown` is `409`, never a status a client retries. |

Readers reach it only when the operator lists it, and only for the features they chose it for ([#191](implementation.md#reader-accounts-on-the-study-routes)).

**Live check, December 14, 2026 (#17).** `tools/dev/intelligence-lab openrouter-server check|explain|cancel|record GEN` ([`RouterLab`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/lab/kotlin/wordperch/server/RouterLab.kt), `src/lab` only) runs this provider with the kept free-only lab key from [#68](https://github.com/StevenBuglione/wordperch/issues/68). It uses `meta/muse-ember-1.1:free` on endpoint `meta` and sends only the fixture sentence. The route uses `Retention.FREE_SAMPLE`, which sends `data_collection: allow` (free endpoints may log prompts) and refuses any endpoint with a non-zero price. The lab reads the key and never replaces, rotates or removes it.

| Check | Result |
| --- | --- |
| Parameter names | The `meta` endpoint lists `max_tokens` and `structured_outputs` under those names, so `require_parameters` holds the request to both. |
| Privacy and payer | The account's model filter permits the route. The key has a USD 0.01 limit with no reset, isn't a management key and has no organization. |
| Receipt | One streamed Explain: 147 prompt and 143 completion tokens, cost 0. The answer's id, provider, tokens and cost matched OpenRouter's generation record, which named the dated slug and `streamed: true`. The evidence was an exact quote of the sentence. |
| Cancellation | One task, cancelled as soon as its first event named the generation. Reading the record afterwards, without sending anything, gave 97 prompt and 25 completion tokens at cost 0. |

**Verification:** `tools/dev/gradlew :plugins:api:test :shared:core:desktopTest :shared:client:desktopTest :services:server:test`. `OpenRouterProviderContractTest` runs `ProviderContract` against [`StandInRouter`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/services/server/src/test/kotlin/wordperch/server/StandInRouter.kt), a stand-in OpenRouter API on a loopback socket, with a real vault in a temporary database. `OpenRouterProviderTest` covers the request's routing fields and receipt, an expired key, low credit, an organization's key, a privacy-filter mismatch, unknown-price listings, unclear streams and records (including a dated slug that still matches), known refusals, cancellation closing the upstream connection and billing from the record, the free-sample route, key checks and local removal, and core's `ReaderProviders` on the qualified path. All keys are synthetic. No test reaches OpenRouter. Each format's schema, budget and routing lock, an endpoint too short for a study set and one without structured outputs are covered too. `ProviderContract` checks every declared format against the stand-in, and `AccountRoutingTest` points every feature at a reader's key through the study routes, with confirmed receipts.

## Answers to the research questions

**Do provider terms allow server-side use of a personal plan?** This is tracked per provider, not decided by the contract. The contract makes the existing rule enforceable: a provider cannot run for a reader until its `InferencePath` is qualified for server-held connections, and its declaration cannot widen that path.

| Provider | Server-side status |
| --- | --- |
| Ollama | Household model, qualified. **Behind the contract** as `OllamaProvider` ([#169](https://github.com/StevenBuglione/wordperch/issues/169)). |
| Claude | Qualified for each reader's own plan, Explain only ([#69](providers.md#claude-subscription)). **Now behind the contract.** |
| Antigravity | Owner decision for each adult reader's own account, Explain only ([#156](https://github.com/StevenBuglione/wordperch/issues/156)). No server code yet. |
| ChatGPT and Codex | The plan route runs on the reader's own desktop today ([#47](https://github.com/StevenBuglione/wordperch/issues/47)). The [terms reading](providers.md#chatgpt-and-codex-on-the-household-server) for the server ([#170](https://github.com/StevenBuglione/wordperch/issues/170)) defers Sign in with ChatGPT there. `CodexProvider` (a harness recipe with vault-held tokens) serves the server's operator only, behind the owner's switch. Live voice for the operator is decided and not built yet. `OpenAiKeyProvider` (in process, the reader's own key) is built and off until qualified. |
| OpenRouter | Each reader's own key from their vault, tool-free text tasks only, with [#68](https://github.com/StevenBuglione/wordperch/issues/68)'s guarantees: [the in-process provider](#openrouter-in-process-provider) (#172). Not registered in routes until #155. [#17](https://github.com/StevenBuglione/wordperch/issues/17) verified it live on a free route. Disabling a key at OpenRouter stays the reader's manual step. |

**How do `ReadingProvider`, `ProviderRegistry` and the pinned Ollama path move?** `ProviderRegistry` stays in core as the registry and policy: no silent fallback, and the consent gate. Since #169, Ollama is an `IntelligenceProvider` with account `NONE`, keeping its digest pin and loopback rule. The plugin-assistant shim presents each `ReadingAssistant` as one too, and both draft through core's single path (`ContractTasks`). Since #183 every Ollama task runs through `OllamaProvider.run`. See [Ollama on the contract](#ollama-on-the-contract).

**How do streaming, cancellation, receipts and one-use approvals cross the boundary?**
- **Streaming.** A result is returned whole, because core validates the complete draft before anything reaches the reader. A provider may also pass complete partial study sets to `TaskRequest.progress`; core grounds each one exactly like a final draft before showing any of it.
- **Cancellation.** Coroutine cancellation, as described above. Claude's provider kills the process tree. On the OpenCode recipe, `session/cancel` closes the agent's request, and the key relay logs it as `client_closed` and finds OpenRouter's record stopped with no finish reason ([#159](provider-lab.md#opencode-sandbox-trial--december-13-2026), result 9).
- **Receipts.** The provider reports `Usage` and core writes the receipt through `ReaderProviders.run`'s `TaskReceipt`: written before the call, settled however the task ends ([#52](implementation.md#usage-limits-and-uncertain-charges)). A provider never writes receipts and never estimates what it doesn't know. It sets `Usage.estimated` when the cost is its own estimate, such as credits, and throws `ProviderProblem.QUOTA` when the account's allowance is used up and it didn't run the task.
- **One-use approvals.** Core checks and spends the approval before it calls `run`. The provider never sees an approval, grant or consent token, only the approved passages.

## Alternatives considered

| Option | Why not |
| --- | --- |
| Extend `ReadingProvider` | It is internal to the server, shaped around Ollama's study tasks and has no account model. A plugin can't implement it. |
| Put the contract in `shared/core` | Plugins would depend on the reading core. #88 places every plugin contract in `plugins/api`. Core maps the contract onto `shared/core`'s inference paths instead. |
| Let providers stream text to the reader | Unvalidated model text would reach the screen. |
| Let providers hold sign-in flows, QR handoffs and the one-task rule | That is policy, and each provider would reimplement it differently. Core holds it once in `ReaderProviders`. |

## Migration

| Provider | Today | Next |
| --- | --- | --- |
| Claude | `ClaudeProvider` behind the contract. `ClaudeReaders` is a thin blocking view over `ReaderProviders` for the lab and tests. | Routes and Settings ([#155](https://github.com/StevenBuglione/wordperch/issues/155)); the managed image from the recipe ([#154](https://github.com/StevenBuglione/wordperch/issues/154)). |
| Antigravity | Developer lab only. | A built-in provider with an ACP recipe ([#156](https://github.com/StevenBuglione/wordperch/issues/156)). |
| OpenRouter, API keys | `OpenRouterProvider` behind the contract for tool-free tasks ([#172](#openrouter-in-process-provider)). Registered on the study routes when the operator lists it ([#191](../intelligence/implementation.md#reader-accounts-on-the-study-routes)). Device-side `shared/accounts` for the account preview. | Settings ([#155](https://github.com/StevenBuglione/wordperch/issues/155)), and the OpenCode recipe for agent tasks ([#157](https://github.com/StevenBuglione/wordperch/issues/157)). See [route per task](#route-per-task). |
| ChatGPT and Codex | Server Codex ([#241](https://github.com/StevenBuglione/wordperch/issues/241)). The device-side runtime (the desktop connector, `apps/personal` and the runtime broker) was retired in [#260](https://github.com/StevenBuglione/wordperch/issues/260). | `CodexProvider` and `OpenAiKeyProvider` on the server, off until qualified ([#170](https://github.com/StevenBuglione/wordperch/issues/170)). `shared/accounts` stays for the Android and iOS previews ([#171](https://github.com/StevenBuglione/wordperch/issues/171)). |
| Ollama | `OllamaProvider`, an in-process `IntelligenceProvider` with account `NONE`, serving every task ([#169](https://github.com/StevenBuglione/wordperch/issues/169), [#183](https://github.com/StevenBuglione/wordperch/issues/183)). `LocalReadingProvider` is only its registry entry and status. | Move it to a `plugins/ollama` module once its prompts stop using server types. |

## First deliverable

**Done December 13, 2026:**
- [x] The contract is in `plugins/api`, as plugin API 1.1. #52 added `ProviderProblem.QUOTA` and `Usage.estimated` (1.4). #101 added `SignIn.finished` (1.5) and `ProviderDeclaration.deviceSignIn` (1.6).
- [x] Claude runs behind it as a built-in provider, with no change in behaviour: the six `ClaudeReadersTest` cases pass unchanged.
- [x] Core's policy lives in `ReaderProviders`. Its tests cover failure naming, undeclared tasks and modalities, unqualified paths, one task per reader, cancellation, and a request made for another reader.
- [x] The contract suite, `ProviderContract`, ships as test fixtures of `plugins/api`. The fake provider (with and without accounts) and Claude, on a stand-in binary and engine, pass it.

**Verification:** `tools/dev/gradlew :plugins:api:test :services:server:test`. The tests use synthetic text and stand-ins only: no account, key or kept lab profile.

## Ollama on the contract

**Done December 14, 2026 ([#169](https://github.com/StevenBuglione/wordperch/issues/169)):**
- `providers/OllamaProvider.kt` is a built-in `IntelligenceProvider`: in process, local, payer and recipient `local`, account `NONE`, no recipe and no tools. It keeps the loopback-only origin, the model name rule and the digest pin, checked before and after every answer.
- `run` serves Explain, study prompts and chapter summaries. Since #183 it serves every other task too (see [Drafts for every task](#drafts-for-every-task)).
- **Reachability.** The provider tells *not reachable* (nothing answers at the address) apart from *model missing* (Ollama answers without the pinned digest). The owner's AI page says which, as `local_provider_unreachable` or `local_provider_model_missing`.
- **Usage.** Each result reports the pinned profile, Ollama's token counts, a cost of 0 and the loopback host as its only destination.
- **One path.** `ContractTasks` runs a study prompt or summary from any contract provider and validates its quote. `LocalReadingProvider` and the `ReadingAssistant` shim (`ReadingAssistantProvider`) both use it. `TaskRequest.locator` carries the chapter href to the shim (plugin API 1.2).
- **Tests.** `OllamaProviderContractTest` runs `ProviderContract` against a stand-in Ollama on loopback. `OllamaProviderTest` covers the declaration, origin rules, usage, the unreachable and missing states, a model replaced mid-answer, evidence outside the passage, and one task at a time. The existing pin, second-reader, consent and cancellation tests pass unchanged. No model was downloaded.

## Drafts for every task

**Done December 14, 2026 ([#183](https://github.com/StevenBuglione/wordperch/issues/183), plugin API 1.3):**
- **Drafts.** `Draft.Answer` for Ask (title, facts, a direct answer, citations to passages, follow-ups and an `AnswerForm` layout), `Draft.Entity` for X-Ray (a person or place with its description, facts and citations), `Draft.Definition` for Word (part of speech and definition, or a translation of the word and its sentence) and `Draft.StudySet` for recaps, quizzes and Explain with a lens (`StudyItem`s, each from one passage with an optional exact quote). A `Citation` names a passage by its index.
- **Requests.** `TaskRequest` carries what each task needs: `question` and `previous` for Ask, `question` and `subject` for X-Ray, `word` and `translateTo` for Word (its one passage is the sentence), and a `StudySpec` (mode, count, lens, depth, focus) for a study set. A provider refuses a request without them as `UNSUPPORTED`. Study sets are optional: OpenRouter, Codex, the OpenAI key and Claude keep their single drafts and refuse a request with a study set.
- **One check.** `Grounding.check` in `plugins/api` is the single grounding rule: an explanation's evidence and a question's or summary's quote must be exact substrings of a passage; citations and study items must name a real passage; a study item's quote stays only if its passage contains it. Core applies it to every draft, in `ContractTasks` for the household path and in `ReaderProviders.run` for reader accounts, before the task's own checks (Ask's line checks, the study page, the word checks).
- **Ollama.** `OllamaProvider.run` serves all eight tasks with the prompts and schemas it was qualified with, unchanged, and converts each answer to a draft. `LocalReadingProvider`'s own Ask, Word and study prompts, its transport and its parsers are gone. Library calls `ContractTasks.answer`, `word` and `study`.
- **Streaming recaps.** Ollama passes each complete partial recap to `TaskRequest.progress`; core grounds it before the reader sees it, as before.
- **Plugin assistants.** The `ReadingAssistant` interface has only study prompts and chapter summaries, so its shim declares only those, through the same path.
- **Tests.** `ProviderContract.eachDeclaredFormatIsGroundedInThePassage` runs every declared format and checks it passes `Grounding` with nothing removed. `FakeProvider` and the stand-in Ollama answer every format. The existing Ask, Word, X-Ray and study tests pass unchanged.

## Adding a provider (#71)

Every provider runs one suite, in [`:plugins:testing:provider-contract`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/testing/provider-contract). Extend `ProviderContract` in the provider's own tests, with a stand-in for its program or service and synthetic text. OpenRouter, Ollama, Claude, Codex, the OpenAI key, [`FakeProvider`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/testing/provider-contract/src/main/kotlin/wordperch/plugin/testing/provider/FakeProvider.kt) and the [`hello-provider`](https://github.com/StevenBuglione/wordperch/tree/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/samples/hello-provider) sample all pass it. Since [#269](https://github.com/StevenBuglione/wordperch/issues/269) a plugin's provider is a component of the test-only `provider-plugin` world (`plugins/wit/provider.wit`), and the Rust provider contract kit runs it; [`hello-provider-contract`](../../../plugins/samples-rs/hello-provider-contract) is the one to copy. `tools/plugin-kit/new provider` makes the plugin owners install beside it.

Some checks steer the stand-in. They count what reached it, make it answer with a quote that isn't in the passage, limit it, cut off a reply, or revoke a key. A subject drives each of these checks, or waives it in `Subject.waived` with the reason its stand-in can't drive it. `everySteeredCheckIsDrivenOrWaived` fails a subject that does neither, so a new provider can't skip a check silently. Claude and Codex waive the limited-upstream and interrupted-reply checks, and the OpenAI key waives the limited-upstream check, each with its reason. [`TheSuiteCatchesTest`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/testing/provider-contract/src/test/kotlin/wordperch/plugin/testing/provider/TheSuiteCatchesTest.kt) shows the suite failing a provider that logs a key, one whose subject skips a check without a reason, one that sends before refusing another model, and a voice provider that sends what it can't read.

**Steps**

1. Start from `FakeProvider`, or from `hello-provider-contract` for a plugin, and write the declaration first, with its branding and where its models come from. Declare only tasks, modalities and actions you have qualified.
2. Implement `run` and, for per-reader accounts, `ReaderAccounts` with the provider's own sign-in. Map every failure to a `ProviderProblem`.
3. For an agent program, write the `HarnessRecipe`. It runs only in core's container sandbox (#154); there is no host launch path.
4. Extend `ProviderContract` with a stand-in that drives every steered check, and add provider-specific cases beside it.
5. Qualify the inference path in `shared/core` (`InferencePath`, `ReaderConnection`) with the evidence from [qualification](qualification.md). Until then core refuses every task.
6. Register the provider with `ReaderProviders` or the registry, and add its failure reasons to `http/FailureStatus.kt`.

**Checklist.** Each rule names the test that fails when it is broken.

| Rule | Enforced by |
| --- | --- |
| The declaration is valid: id, tasks, disclosure, reader accounts exactly when each reader has one. A text provider declares reading tasks only. | `ProviderContract.theDeclarationIsCompleteAndConsistent`, `ProviderDeclarationTest` |
| Unknown or conflicting capabilities are refused: an unknown task, a live task without voice both ways, any task that makes images, a modality task without exactly its modalities. | `ProviderDeclarationTest.unknownOrConflictingCapabilitiesAreRefused`, `eachModalityTaskTakesExactlyItsOwnModalities` |
| A remote in-process provider declares every host it contacts (`ProviderDeclaration.hosts`, plugin API 1.11). A harness uses its recipe's egress, and a local provider its configured address. | `ProviderDeclarationTest.hostsAreDeclaredWhereTheyApply` |
| Usage names the model, reports a reference at most once and matching the result, gives a cost with its currency, and names only declared hosts. | `usageIsReportedForTheReceipt` |
| An undeclared task, or a model the provider doesn't serve, is refused as `UNSUPPORTED` before anything is sent. | `anUndeclaredTaskIsRefusedBeforeAnythingRuns`, `aModelTheProviderDoesNotServeIsRefusedBeforeAnythingRuns` |
| An upstream that can't write the format sends nothing: an output limit that is too short, no structured output, or a model that isn't the pinned one or isn't ready. | `anUpstreamThatCannotWriteTheFormatSendsNothing` |
| Every declared format comes back as its own draft and passes `Grounding` with nothing removed. A study set comes back as one, or is refused and sends nothing. | `eachDeclaredFormatIsGroundedInThePassage`, `anExplanationCitesThePassage` |
| An answer that quotes text not in the passage fails. | `anUngroundedAnswerFails` |
| A signed-out reader runs nothing. Each reader uses only their own account, and disconnecting one leaves the others. A malformed or refused code never connects. | `aSignedOutReaderRunsNothing`, `eachReaderUsesOnlyTheirOwnAccount`, `aSecondLineOrRefusedCodeNeverConnectsAndIsNeverRepeated` |
| A key or sign-in revoked at the provider ends every task as `SIGNED_OUT`. | `aRevokedAccountRunsNoTask` |
| A reply cut off after sending ends the task without a draft, and is never sent again. | `anInterruptedReplyIsNeverRetried` |
| Cancelling stops the upstream request and leaves the provider usable. | `cancellingStopsTheTaskAndLeavesTheProviderUsable` |
| The reader's spend bound (#17) holds: refused with `QUOTA` and nothing sent, or no dearer than the bound. | `theReadersSpendBoundHolds` |
| Core asks for the reader's consent and checks their limits before any provider runs. | `AccountRoutingTest`, `ProviderReceiptTest` (server) |
| No failure repeats the passage. No code, key or token reaches a log (SLF4J, java.util.logging, standard output), a failure, usage or a draft. | `failuresCarryNoTextOrSecret`, and the secrets check after every test |

**Modalities.** Speech for Listen (#104), transcription for dictation, and image description for figures (#72) each have their own experimental interface in [`Modalities.kt`](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/plugins/api/src/main/kotlin/wordperch/plugin/api/Modalities.kt), behind the `@ExperimentalModalities` opt-in. Each also has a contract (`SpeechContract`, `TranscriptionContract`, `ImageDescriptionContract`) and a stand-in that passes it (`StandInSpeech`, `StandInTranscription`, `StandInImageDescription`). A provider for one modality never receives another's input. Audio and images leave the server only in a request built from the reader's own `ReaderChoice` of that modality, which the request types require. Every modality contract checks:

- one declared task with exactly its modalities;
- an `UNSUPPORTED` refusal, with nothing sent, for an unknown voice or language, an overlong segment, an audio or image type the provider doesn't take, or an image over its size;
- the spend bound, cancellation and declared hosts;
- failures without text, and no secret in logs.

Each modality then adds its own checks:

- Speech returns standard audio, with word timings in order inside the text, or `null` timings for core to estimate.
- Transcription returns the recording's words.
- Image description cites only the approved context it was given.

Real-time voice stays the conversation task's alone, and no task makes images.

**Branding, model discovery, live voice and actions (#202).** Every provider declares its `branding` and its `models`, and the contract suite checks both:

| Rule | Enforced by |
| --- | --- |
| The branding is drawable by core: a short monogram, a site the provider declares, and a carrying program only for a harness. | `ProviderContract.theProviderIsBrandedForCoreToDraw`, `ProviderDeclarationTest.brandingIsDrawnByCoreFromDeclaredFacts` |
| The models it lists are ones it serves. Listing sends nothing, matches the declared source, and each listed model runs when named for its tasks and refuses the others before sending. An account's list needs that reader's sign-in. | `theModelsItListsAreOnesItServes`, `aSignedOutReaderListsNoAccountModels`, `ProviderDeclarationTest.modelDiscoveryIsDeclaredWhereTheModelsComeFrom` |
| Live voice is the conversation alone, live and voice both ways. A text task can't be live, and the conversation can't be text. | `ProviderDeclarationTest.unknownOrConflictingVoiceIsRefused` |
| A live voice hears a finished turn whole and answers it in words and sound, never answers an unfinished one, answers a typed line, names each turn once, proposes nothing when no action is offered, and ends once, after which nothing arrives. It also passes every modality check. | `RealtimeVoiceContract`, run against `StandInRealtimeVoice` and `StandInVoiceActions` |
| Actions are known and declared on their one task. A finished turn that asks proposes the action once, for that turn. An unfinished, declined or unrelated turn, or an action core didn't offer, proposes nothing. Every proposal passes core's `ActionGate`. | `ActionContract`, run against `StandInVoiceActions` through `VoiceTurns`; `ProviderDeclarationTest.unknownOrConflictingActionsAreRefused`, `coresGateAdmitsAnOfferedActionOnceForAFinishedTurn` |
| A voice with unknown or conflicting voice or action capabilities stays unavailable. | `CodexVoiceTest.aVoiceWithUnknownOrConflictingCapabilitiesStaysUnavailable` |

`TheSuiteCatchesTest` also fails a provider that lists a model it doesn't serve, a voice that answers an unfinished turn, and actions proposed for a piece of a turn, twice for one turn, or when core didn't offer them.

The built-in providers declare:

| Provider | Badge | Site | Models |
| --- | --- | --- | --- |
| OpenRouter (in-process route) | OR | openrouter.ai | `CONFIGURED`: the named route's model |
| OpenRouter through OpenCode (#157) | OR, via OpenCode | openrouter.ai | `CONFIGURED`: the one model this reader's route pins for the session (#160) |
| OpenAI API key | OA | platform.openai.com | `CONFIGURED`: the owner's model |
| ChatGPT plan with Codex | CG | chatgpt.com | `CONFIGURED`: the route's model |
| ChatGPT voice (`CodexProvider.VOICE_DECLARATION`, #170) | CG | chatgpt.com | `DECLARED`: `chatgpt-voice`; the conversation only, no action, App Server launch |
| Claude plan | CL | claude.ai | `DEFAULT`: Claude's own |
| Ollama | OL | none (this server) | `CONFIGURED`: the pinned model |
| A plugin's reading assistant | its id's first letter | none | `DEFAULT` |

Settings and the model picker still draw from their own records. Showing the declared badge and the `models` list there is Settings work ([#207](https://github.com/StevenBuglione/wordperch/issues/207)). The Codex voice route checks its declaration, but still runs its own session rather than `RealtimeVoiceProvider`. No action is offered anywhere yet: bookmarking by voice is [#59](https://github.com/StevenBuglione/wordperch/issues/59).
