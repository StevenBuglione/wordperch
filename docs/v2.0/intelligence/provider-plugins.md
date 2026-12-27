# Server-side provider plugins

[Core boundary](../platform/core-boundary.md) · [Providers](providers.md) · [Contracts](contracts.md) · [Qualification](qualification.md)

**Decision record · December 13, 2026 · [#96](https://github.com/StevenBuglione/wordperch/issues/96).** WordPerch Intelligence runs on the server through providers. Each one implements one contract. Core keeps every policy decision, as the [core boundary](../platform/core-boundary.md#what-stays-in-core) requires.

The contract has two forms:

- The server's built-in providers implement `AccountProvider` in [`providers.rs`](../../../crates/providers/src/lib.rs): a declaration, each reader's status, sign-in and disconnect, one task, and the provider's own record of a request.
- The full contract, with branding, model discovery, modalities, live voice and actions, is the `Provider` trait of the provider contract kit in [`wordperch-testkit`](../../../crates/testkit/src/provider). The server's providers carry less, so their contract tests wrap them in the kit's `Adapter` with the whole declaration restated. A plugin provider implements the test-only `provider` world in [`plugins/wit/provider.wit`](../../../plugins/wit/provider.wit). The server registers no AI provider of that kind from a plugin. A plugin brings an AI program through the [agent harness contract](../platform/harness-contract.md) instead, as Antigravity's does.

## The contract

| Part | Type | What it carries |
| --- | --- | --- |
| Capability declaration | `Declaration` | Id and label; execution (in process or harness); destination, recipient and payer, which must match the reader's inference path; account model; each task with its exact input and output modalities; the cost, data handling, licensing and sign-in text shown at consent and approval; and the recipe for a harness. `problems()` refuses an inconsistent or over-broad declaration before registration. |
| Branding | `Branding` | A monogram of one or two letters or digits, the provider's own site and, for a harness, the program that carries its requests, such as OpenCode for OpenRouter keys. Core draws every badge and name itself, as "OpenRouter through OpenCode", and never loads a provider's logo, colors or page. The site must be a host the provider declares or under the same domain. (#202) |
| Model discovery | `ModelDiscovery`, `ModelInfo` | Where the models a reader may choose come from: `Default` (the provider's own, so requests name none: Claude), `Declared` (a fixed list), `Configured` (the one model this server names: Codex, OpenRouter's named route, and OpenCode's one model per session, #160) or `Account` (the reader's own account's list, read with their sign-in or key). Each id is what core passes back as `TaskRequest::model`, and a model may run only some of the declared tasks. (#202) |
| Live voice | `RealtimeVoiceProvider`, `VoiceRequest`, `VoiceEvent` | Experimental. The conversation task alone, live, voice both ways, as 24 kHz 16-bit mono PCM. A session takes the reader's speech or a typed line and delivers what was heard (in pieces, then whole, named by turn), the answer in words and audio, any proposed action and one end. (#202) |
| Actions | `ActionCapability`, `ProposedAction`, `ActionGate` | Each action a provider may propose and the task it comes from. Only `bookmark`, from the conversation, is known. A proposal names the action and the reader's turn, never a place or text. Core takes it only when `ActionGate` admits it: declared, offered in this session, for a turn the reader finished, and once. Voice never implies an action. (#202) |
| Per-reader account | `AccountProvider`, `SignIn` | `status`, `begin_sign_in` and `disconnect` for one named reader. `SignIn` exposes the provider's own page and domain, a shape check (so a bad paste keeps the flow open), a single submit and `cancel`. Account models are none, household key, reader sign-in and reader key. |
| Request | `TaskRequest` | Reader, task, passages already fenced and approved by core, language and resolved model. |
| Result | `TaskResult`, `Draft`, `Usage` | A typed draft that core still validates, plus usage: model, units, cost in millionths, the provider's own reference and every host contacted, including an agent's web requests. Unknown values stay empty. |
| Failure | `Failure`, `Problem` | A category only (signed out, wrong account, cancelled, unavailable, failed, sign-in failed, code format, unsupported, credit, outcome unknown, quota). The optional detail is safe for an operator. `Credit` means nothing was sent because the reader's credit or key limit can't cover the task. `OutcomeUnknown` means the request was sent but whether it ran, or what it cost, can't be confirmed; nothing is retried and no usage is made up. |
| Cancellation | Dropping the task | Cancelling a task must stop the work and close the upstream request. Core cancels on the reader's request, on disconnect and when the caller goes away. |
| Container recipe | `HarnessRecipe` | The fields [#154](https://github.com/StevenBuglione/wordperch/issues/154) needs ([`recipes.rs`](../../../crates/agents/src/recipes.rs)): program, version, vendor source over https, exactly one of SHA-256 and signature source, base image pinned by digest (or none, for an image built from scratch), launch mode (ACP, stream-JSON or app server), egress hosts, tool allowlist (`wordperch:<tool>` and `files:/work` only), sign-in method, whether the terms require the unmodified program, and memory and process limits. |

Core's side is [`providers/readers.rs`](../../../crates/providers/src/readers.rs), which wraps any per-reader provider:

- Every call acts for the signed-in reader only. A request for any other reader is refused before the provider runs.
- The TV only shows a single-use QR reference that the same reader's phone redeems. The provider's page and code never involve the TV.
- Sign-in flows and handoffs are held by core under secret ids and expire after 10 and 5 minutes.
- Only one task per reader runs at a time, and only that reader can cancel it.
- A task runs only if its exact capability is declared **and** the reader's connection permits it on its inference path. Claude and ChatGPT (Explain) and a reader's own OpenRouter key ([#172](#openrouter-in-process-provider)) are the server-held paths qualified today (`Identity::qualified`), so a new provider stays unavailable until its path is qualified.
- Provider failures become `<provider id>_<problem>` reasons (`providers::code`). An undeclared task or modality is `intelligence_conflict`.

## Route per task

**Decided December 13, 2026, by the parent session under the owner's delegation.** This reconciles [#154](https://github.com/StevenBuglione/wordperch/issues/154), which keeps plain HTTP providers in the server process, with [#157](https://github.com/StevenBuglione/wordperch/issues/157), which makes OpenCode the harness for API keys and OpenRouter. WordPerch chooses the route by **whether the task needs tools, not by provider**.

| Task | Route | Needs |
| --- | --- | --- |
| Tool-free: Explain, quiz, recap, word help, and any other single structured completion | A built-in in-process provider with the reader's key ([#172](https://github.com/StevenBuglione/wordperch/issues/172)) | Nothing beyond the server |
| Agent tasks that use tools: WordPerch MCP ([#109](https://github.com/StevenBuglione/wordperch/issues/109)), `/work` files, the web | The OpenCode recipe, a harness ([#157](https://github.com/StevenBuglione/wordperch/issues/157)), optional | Podman |

**Today.** The server runs every reader's OpenRouter task through OpenCode, tool-free or not. The in-process OpenRouter route signs readers in, checks keys and endpoints, and reads OpenRouter's generation records, but refuses to run a task itself ([`providers/router.rs`](../../../crates/providers/src/router.rs)).

- The reader chooses a provider and an account once. WordPerch picks the route for each task. Both routes use the same key from the reader's vault ([#91](https://github.com/StevenBuglione/wordperch/issues/91)); the recipe route passes it into the container.
- Without a container engine, agent tasks show "Needs Podman on your server". Tool-free tasks keep working.
- Both routes record the same receipt and usage shape, and keep [#68](https://github.com/StevenBuglione/wordperch/issues/68)'s guarantees: the named route only, a receipt that matches the provider's generation record, and cancellation that closes the upstream request.
- **Receipts on the recipe route match the generation record** ([#159](https://github.com/StevenBuglione/wordperch/issues/159), decided December 14, 2026). OpenCode exposes no generation ID, so the key relay that holds the reader's key outside the container reads it from each response on the way through. It keeps only the ID, finish, usage and outcome (`complete` or `client_closed`), and reads OpenRouter's `/generation` record for it. The receipt carries that ID as `reference`, and the cost and native token counts reconciled from the record. A record that never appears, or doesn't match, is an unknown outcome, as on the in-process route. The relay is part of the trusted path: it never reads or logs content. Cancelling closes OpenCode's request, the relay's and OpenRouter's, and is recorded as `cancelled` from the relay's `client_closed` and a record with no finish reason. On the free Meta upstream, OpenRouter's own `cancelled` flag stayed false on both routes, so it isn't required.
- **One model per session on the recipe route** ([#160](https://github.com/StevenBuglione/wordperch/issues/160), decided December 14, 2026). OpenCode 2.5.1 has no model allowlist: its built-in `openrouter` provider lists its whole catalog snapshot (341 models), and the provider `whitelist` and `blacklist` keys are dropped as legacy. So the recipe gives OpenCode a provider of WordPerch's own, `wordperch`, on the same bundled OpenRouter SDK, whose `models` holds only the model the reader chose for the feature, and enables only that provider. Three layers hold the choice:
  - **OpenCode.** The session's `model` option lists that one model. A switch to any other, under `wordperch` or `openrouter`, is rejected by OpenCode as `model not found`.
  - **The ACP adapter.** It refuses a session that starts on another model or offers more than one, never sends `session/set_model` or a `session/set_config_option` for the model setting, and logs each refusal. If an update shows the agent on another model anyway, it cancels the turn and takes no more prompts in that session.
  - **The key relay.** Every completion must name the pinned model, with no fallback list naming another; OpenRouter's model lists (`/models`, `/models/user`) are answered with that model alone, and other models' detail pages are refused. Each refusal is logged with the model it named. This holds whatever the key's limit is, so a reader's own key without a ceiling still can't reach a model they didn't choose.

## OpenRouter in-process provider

**Done December 14, 2026 · [#172](https://github.com/StevenBuglione/wordperch/issues/172).** [`providers/router.rs`](../../../crates/providers/src/router.rs) is the OpenRouter route: reader key, recipient `openrouter`, payer `personal-credits`. In the current server it signs readers in, makes the checks below before anything is sent and reads OpenRouter's records; the tasks themselves run through OpenCode ([route per task](#route-per-task)).

| Part | What it does |
| --- | --- |
| Tasks | Every tool-free reading task, text in and text out, each one structured completion with its own strict JSON schema ([`formats.rs`](../../../crates/providers/src/formats.rs)). Explain, quiz and recap without a study set draft an `Explanation`, `Question` or `Summary`. Ask drafts an `Answer`, X-Ray an `Entity` named exactly as its subject, and Word a `Definition`, translated only when asked. Recap, quiz and Explain with a `StudySpec` draft a `StudySet`. An Explain set may cite only the passage it explains, and each item's kind comes from its mode's list ([#183](https://github.com/StevenBuglione/wordperch/issues/183)). Passages are numbered from 1 in the prompt and from 0 in a draft. Every draft passes the grounding check ([`task::check`](../../../crates/providers-api/src/task.rs)) in the provider, and again in core. A reply that doesn't fit its schema is `FAILED` and is never repaired. |
| Output budget | Each format has its own `max_tokens`: 600 for a single draft, a Word or an Explain, 900 for Ask, 800 for X-Ray, and 220 plus 155 per item for a study set, up to 2000. The price ceiling and the reply's token check use that budget. If the endpoint's `max_completion_tokens` is below it, nothing is sent (`UNSUPPORTED`). |
| Key | The reader's own key from the `intelligence/openrouter` slot of their vault ([#91](../platform/credential-vault.md)), used only for that reader's requests. It is checked with OpenRouter's `/key` before it is kept: a management key, or a key without a credit limit, is refused. It never appears in a failure, a result, a receipt or a log. A key OpenRouter refuses (`401`) marks the slot `needs_relink`, and the reader is signed out. Since [#17](https://github.com/StevenBuglione/wordperch/issues/17), an organization's key (`organization_id` set) is refused too, so the reader is always the payer. Disconnecting removes the key from this server only. **Disabling the key stays a manual step for the reader:** WordPerch holds only an inference key, which can't disable itself. The reader disables or deletes it on [OpenRouter's keys page](https://openrouter.ai/settings/keys), and Settings links there (`router::KEYS_PAGE`). |
| Named route | The server names one route (`RouterRoute`): a model, one endpoint tag and a price ceiling per task. Before sending, the account's own privacy filter (`/models/user`) must still list the model, or the task is `ACCOUNT` (#17). Every request sets `provider.only` to that tag, `allow_fallbacks: false`, `require_parameters: true`, `data_collection: deny`, `zdr: true` and a `max_price` from the endpoint's own prices. A request for another model is refused. A reply from another provider or model is an unknown outcome. Nothing is retried. A task that uses WordPerch's tools sends one completion request for each step. |
| Price and credit | Before anything is sent, the endpoint listing must name exactly one matching endpoint with numeric prompt and completion prices, no other paid billing dimension (cached prompt reads may only cost less) and support for `max_tokens` and structured outputs. Otherwise the price is unknown and the task is `UNAVAILABLE`. The ceiling bounds the prompt tokens by the request's size in bytes and the output by `max_tokens`. If the ceiling is above the route's, or above the key's remaining limit, nothing is sent (`UNAVAILABLE` or `CREDIT`). If it's above the reader's own bound for one request (`TaskRequest::max_cost`, from their [consent](implementation.md#usage-limits-and-uncertain-charges)), nothing is sent either (`QUOTA`). An answer that uses tools is [several requests](#what-an-answer-with-several-steps-may-cost). |
| Receipt | The reply's tokens and cost must match OpenRouter's generation record (`/generation`), read every 15 seconds for up to three minutes, since records lagged one to three minutes in #68's live run. A record names the catalog's dated slug (`model-YYYYMMDD:variant`), which the route accepts, and reports `streamed: true` for OpenRouter's own upstream call, which isn't matched. Its service tier may only be `default`. `Usage` carries the model, the record's native token counts, its cost in millionths of a dollar (rounded up), `USD`, the generation id as `reference` and the API host as the destination: the same shape the OpenCode route records. |
| Unknown outcome | A connection that ends after sending, a `408` or `5xx` other than `503`, an unfinished answer, a tool call, a missing id or a record that is missing or doesn't match are all `OUTCOME_UNKNOWN`, with the generation id in the operator detail when there is one. No receipt is made up. Known refusals before anything ran keep their category: `401` signed out, `402` credit, `429` and `503` unavailable, other `4xx` failed. An answer that ran but doesn't follow the schema or quote the passages is `FAILED`. |
| Cancellation | The answer streams (#17), so its first event names the generation, and the provider passes that id to `TaskRequest::on_reference` before anything else. Cancelling closes the stream, which closes the connection. A cancelled or unclear task is billed only as OpenRouter reports: `AccountProvider::usage` reads the generation record with that reader's key and sends nothing. Before the record appears it returns null. |
| Reasoning | When the endpoint lists `reasoning`, the request asks for `effort: minimal` with the reasoning excluded from the reply. In #17's live run, a reasoning model spent 555 of the 600 output tokens thinking without it, and 143 with it. |
| Inference path | The household's reader-key path: recipient `openrouter`, payer `personal-credits`, text only, Explain, Ask, quiz, recap, X-Ray and Word (`Identity::qualified` in [`providers.rs`](../../../crates/providers/src/lib.rs)). A reader's connection permits only that path, only for that reader. |
| Failures | `openrouter_<problem>` in [`failure.rs`](../../../crates/http/src/api/failure.rs). `openrouter_credit` is `402`. `openrouter_outcome_unknown` is `409`, never a status a client retries. |

### What an answer with several steps may cost

An answer that looks things up is several requests, each longer than the one before. Two limits apply, both from the server:

| Limit | Amount | Compared with |
| --- | --- | --- |
| One request | The route's price ceiling, or the reader's limit if that is lower | Each request by itself |
| The whole answer | The reader's own limit, or what is left on the key if that is lower | All requests of the answer together |

- **Before each request**, the [key relay](../../../tools/dev/opencode/relay/main.go) works out the most it can cost: a token for every byte sent and all of `max_tokens`, at the endpoint's prices. If that is above the first limit, or what was already spent plus that is above the second, the request isn't sent. The program can't change either limit.
- **After each request**, the cost OpenRouter reports replaces the estimate. A request that doesn't report one keeps the estimate. One that OpenRouter refused costs nothing.
- **After the answer**, the server compares OpenRouter's records with both limits again.
- **If the first request is refused**, nothing was sent and the reader sees that it could cost more than their limit (`openrouter_quota`). **If a later one is refused**, the answer fails (`openrouter_failed`) and is never counted as free.
- **An answer of several requests that fails** names no reference, because one record would stand for all of them. It counts at the reader's whole limit for the day.

Free models have a limit of $0 and a price of $0, so they are never stopped by this. Tests: `tools/dev/opencode/relay/limits_test.go` and `crates/server/tests/opencode_harness/spending.rs`. Not tested with a real paid model.

Readers reach it only when the operator lists it, and only for the features they chose it for ([#191](implementation.md#reader-accounts-on-the-study-routes)).

**Live check, December 14, 2026 (#17).** A developer lab ran this provider with the kept free-only lab key from [#68](https://github.com/StevenBuglione/wordperch/issues/68). That lab is not part of the current server. It used `meta/muse-ember-1.1:free` on endpoint `meta` and sent only the fixture sentence. The route used the free-sample retention, which sends `data_collection: allow` (free endpoints may log prompts) and refuses any endpoint with a non-zero price. The lab read the key and never replaced, rotated or removed it.

| Check | Result |
| --- | --- |
| Parameter names | The `meta` endpoint lists `max_tokens` and `structured_outputs` under those names, so `require_parameters` holds the request to both. |
| Privacy and payer | The account's model filter permits the route. The key has a USD 0.01 limit with no reset, isn't a management key and has no organization. |
| Receipt | One streamed Explain: 147 prompt and 143 completion tokens, cost 0. The answer's id, provider, tokens and cost matched OpenRouter's generation record, which named the dated slug and `streamed: true`. The evidence was an exact quote of the sentence. |
| Cancellation | One task, cancelled as soon as its first event named the generation. Reading the record afterwards, without sending anything, gave 97 prompt and 25 completion tokens at cost 0. |

**Verification:** [`providers_router.rs`](../../../crates/server/tests/intelligence_providers_router.rs) runs the route against a stand-in OpenRouter API on a loopback socket, with synthetic keys. It covers the key check before a key is kept, refused and unbounded keys, the checks made before sending, a route that can't run, a key revoked later, settling a completion against OpenRouter's record, reading usage without sending, and the route refusing to run a task. [`providers_opencode.rs`](../../../crates/server/tests/intelligence_providers_opencode.rs) and the [OpenCode contract](../../../crates/server/tests/contract/opencode.rs) cover the tasks through OpenCode. No test reaches OpenRouter. `tools/dev/rust-gate check` runs them.

## Answers to the research questions

**Do provider terms allow server-side use of a personal plan?** This is tracked per provider, not decided by the contract. The contract makes the existing rule enforceable: a provider cannot run for a reader until its inference path is qualified for server-held connections, and its declaration cannot widen that path.

| Provider | Server-side status |
| --- | --- |
| Claude | Qualified for each reader's own plan, Explain only ([#69](providers.md#claude-subscription)). Behind the contract. |
| Antigravity | Owner decision for each adult reader's own account. Built as a [plugin](providers.md#antigravity-plugin) ([#320](https://github.com/StevenBuglione/wordperch/issues/320)), off by default and [not yet qualified](qualification.md#antigravity-plugin). |
| ChatGPT and Codex | The [terms reading](providers.md#chatgpt-and-codex-on-the-household-server) for the server ([#170](https://github.com/StevenBuglione/wordperch/issues/170)) defers Sign in with ChatGPT for readers. `CodexProvider` (a harness recipe with vault-held tokens) serves the server's operator only, behind the owner's switch, and so does Talk, the operator's live voice. The server has no OpenAI API key provider. |
| OpenRouter | Each reader's own key from their vault, with [#68](https://github.com/StevenBuglione/wordperch/issues/68)'s guarantees: [the OpenRouter route](#openrouter-in-process-provider) (#172) and OpenCode for the tasks (#157). [#17](https://github.com/StevenBuglione/wordperch/issues/17) verified it live on a free route. Disabling a key at OpenRouter stays the reader's manual step. |
| Ollama | Retired with local models ([#271](https://github.com/StevenBuglione/wordperch/issues/271), [local models retired](implementation.md#local-models-retired)). |

**How do streaming, cancellation, receipts and one-use approvals cross the boundary?**
- **Streaming.** A result is returned whole, because core validates the complete draft before anything reaches the reader. A provider may also pass complete partial study sets to `TaskRequest::progress`; core grounds each one exactly like a final draft before showing any of it.
- **Cancellation.** Dropping the task, as described above. Claude's provider stops its container. On the OpenCode recipe, `session/cancel` closes the agent's request, and the key relay logs it as `client_closed` and finds OpenRouter's record stopped with no finish reason ([#159](provider-lab.md#opencode-sandbox-trial--december-13-2026), result 9).
- **Receipts.** The provider reports `Usage` and core writes the receipt (`TaskReceipt` in [`gate.rs`](../../../crates/intelligence/src/gate.rs)): written before the call, settled however the task ends ([#52](implementation.md#usage-limits-and-uncertain-charges)). A provider never writes receipts and never estimates what it doesn't know. It sets `Usage::estimated` when the cost is its own estimate, such as credits, and fails with `Problem::Quota` when the account's allowance is used up and it didn't run the task.
- **One-use approvals.** Core checks and spends the approval before it calls `run`. The provider never sees an approval, grant or consent token, only the approved passages.

## Alternatives considered

| Option | Why not |
| --- | --- |
| Extend the household model's provider interface | It was shaped around one local model's study tasks and had no account model. A plugin couldn't implement it. |
| Put the contract in the reading core | Plugins would depend on the reading core. The contract lives in the provider kit and the plugin world instead, and core maps it onto its inference paths. |
| Let providers stream text to the reader | Unvalidated model text would reach the screen. |
| Let providers hold sign-in flows, QR handoffs and the one-task rule | That is policy, and each provider would reimplement it differently. Core holds it once in `readers.rs`. |

## Providers today

| Provider | Today | Next |
| --- | --- | --- |
| Claude | `ClaudeProvider` in [`providers/claude.rs`](../../../crates/providers/src/claude.rs), behind the contract. | Routes and Settings ([#155](https://github.com/StevenBuglione/wordperch/issues/155)); the managed image from the recipe ([#154](https://github.com/StevenBuglione/wordperch/issues/154)). |
| Antigravity | A [harness plugin](providers.md#antigravity-plugin) that brings its own pinned program ([#320](https://github.com/StevenBuglione/wordperch/issues/320)). | The [live checks](qualification.md#antigravity-plugin). |
| OpenRouter | The key route in `router.rs` and the tasks through OpenCode ([`opencode.rs`](../../../crates/providers/src/opencode.rs)). Registered on the study routes when the operator lists it ([#191](implementation.md#reader-accounts-on-the-study-routes)). | Settings ([#155](https://github.com/StevenBuglione/wordperch/issues/155)). See [route per task](#route-per-task). |
| ChatGPT and Codex | `CodexProvider` in [`providers/codex.rs`](../../../crates/providers/src/codex.rs), for the operator ([#241](https://github.com/StevenBuglione/wordperch/issues/241)). The device-side runtime was retired in [#260](https://github.com/StevenBuglione/wordperch/issues/260). | Readers' own plans stay off until qualified ([#170](https://github.com/StevenBuglione/wordperch/issues/170)). |

## First deliverable

**Done December 13, 2026:**
- [x] One contract for every provider, with failure categories, quota and estimated usage, sign-in completion and device sign-in.
- [x] Claude runs behind it as a built-in provider, with no change in behaviour.
- [x] Core's policy lives in one place, `readers.rs`. [`readers.rs`](../../../crates/providers/tests/readers.rs) covers failure naming, undeclared tasks, unqualified paths, one task per reader, cancellation, and a request made for another reader.
- [x] The contract suite ships in the provider contract kit. The fake provider (with and without accounts) and Claude, on a stand-in binary and engine, pass it.

The tests use synthetic text and stand-ins only: no account, key or kept lab profile.

## Drafts for every task

**Done December 14, 2026 ([#183](https://github.com/StevenBuglione/wordperch/issues/183)):**
- **Drafts.** `Draft::Answer` for Ask (title, facts, a direct answer, citations to passages, follow-ups and an `AnswerForm` layout), `Draft::Entity` for X-Ray (a person or place with its description, facts and citations), `Draft::Definition` for Word (part of speech and definition, or a translation of the word and its sentence) and `Draft::StudySet` for recaps, quizzes and Explain with a lens (`StudyItem`s, each from one passage with an optional exact quote). A `Citation` names a passage by its index.
- **Requests.** `TaskRequest` carries what each task needs: `question` and `previous` for Ask, `question` and `subject` for X-Ray, `word` and `translate_to` for Word (its one passage is the sentence), and a `StudySpec` (mode, count, lens, depth, focus) for a study set. A provider refuses a request without them as `Unsupported`. Study sets are optional: Codex and Claude keep their single drafts and refuse a request with a study set.
- **One check.** `check` in [`task.rs`](../../../crates/providers-api/src/task.rs) is the single grounding rule: an explanation's evidence and a question's or summary's quote must be exact substrings of a passage; citations and study items must name a real passage; a study item's quote stays only if its passage contains it. Core applies it to every draft before the task's own checks (Ask's line checks, the study page, the word checks).
- **Streaming recaps.** A provider may pass each complete partial recap to `TaskRequest::progress`; core grounds it before the reader sees it.
- **Tests.** The contract check `each_declared_format_is_grounded_in_the_passage` runs every declared format and checks it passes grounding with nothing removed. The fake provider answers every format.

## Adding a provider (#71)

Every provider runs one suite, the 20 checks of the provider contract kit ([`contract.rs`](../../../crates/testkit/src/provider/contract.rs)), run with `provider_contract!` on a subject: the provider with a stand-in for its program or service and synthetic text. Claude, Codex and OpenCode ([`provider_contract.rs`](../../../crates/server/tests/intelligence_provider_contract.rs)), the kit's own `FakeProvider` and the [`hello-provider`](../../../plugins/samples/hello-provider) sample all pass it. Since [#269](https://github.com/StevenBuglione/wordperch/issues/269) a plugin's provider is a component of the test-only `provider` world, and the kit runs it; [`hello-provider-contract`](../../../plugins/samples/hello-provider-contract) is the one to copy. `wordperch-plugin new provider` makes a plugin that only installs, starts and logs, because the server runs no provider of that kind. For an AI program, start with `wordperch-plugin new agent-harness`.

Some checks steer the stand-in. They count what reached it, make it answer with a quote that isn't in the passage, limit it, cut off a reply, or revoke a key. A subject drives each of these checks, or waives it in `Subject::waived` with the reason its stand-in can't drive it. `every_steered_check_is_driven_or_waived` fails a subject that does neither, so a new provider can't skip a check silently. Claude and Codex waive the limited-upstream and interrupted-reply checks, each with its reason.

**Steps**

1. Start from `FakeProvider` ([`fake.rs`](../../../crates/testkit/src/provider/fake.rs)), or from `hello-provider-contract` for a plugin, and write the declaration first, with its branding and where its models come from. Declare only tasks, modalities and actions you have qualified.
2. Implement `run` and, for per-reader accounts, the provider's own sign-in. Map every failure to a `Problem`.
3. For an agent program, write the `HarnessRecipe`. It runs only in core's container sandbox (#154); there is no host launch path.
4. Run `provider_contract!` with a stand-in that drives every steered check, and add provider-specific cases beside it.
5. Qualify the inference path (`Identity::qualified`, [`routes.rs`](../../../crates/providers/src/routes.rs)) with the evidence from [qualification](qualification.md). Until then core refuses every task.
6. Register the provider in [`accounts.rs`](../../../crates/providers/src/accounts.rs), and add its failure reasons to `providers::code` and [`failure.rs`](../../../crates/http/src/api/failure.rs).

**Checklist.** Each rule names the check that fails when it is broken. Declaration rules are enforced by `Declaration::problems` in [`declaration.rs`](../../../crates/testkit/src/provider/declaration.rs).

| Rule | Enforced by |
| --- | --- |
| The declaration is valid: id, tasks, disclosure, reader accounts exactly when each reader has one. A text provider declares reading tasks only. | `the_declaration_is_complete_and_consistent`, `Declaration::problems` |
| Unknown or conflicting capabilities are refused: an unknown task, a live task without voice both ways, any task that makes images, a modality task without exactly its modalities. | `Declaration::problems`, `modality_tasks_take_exactly_their_modalities` |
| A remote in-process provider declares every host it contacts. A harness uses its recipe's egress, and a local provider its configured address. | `Declaration::problems`, `hosts_and_sites_are_matched_by_domain` |
| Usage names the model, reports a reference at most once and matching the result, gives a cost with its currency, and names only declared hosts. | `usage_is_reported_for_the_receipt` |
| An undeclared task, or a model the provider doesn't serve, is refused as `Unsupported` before anything is sent. | `an_undeclared_task_is_refused_before_anything_runs`, `a_model_the_provider_does_not_serve_is_refused_before_anything_runs` |
| An upstream that can't write the format sends nothing: an output limit that is too short, no structured output, or a model that isn't the pinned one or isn't ready. | `an_upstream_that_cannot_write_the_format_sends_nothing` |
| Every declared format comes back as its own draft and passes grounding with nothing removed. A study set comes back as one, or is refused and sends nothing. | `each_declared_format_is_grounded_in_the_passage`, `an_explanation_cites_the_passage` |
| An answer that quotes text not in the passage fails. | `an_ungrounded_answer_fails` |
| A signed-out reader runs nothing. Each reader uses only their own account, and disconnecting one leaves the others. A malformed or refused code never connects. | `a_signed_out_reader_runs_nothing`, `each_reader_uses_only_their_own_account`, `a_second_line_or_refused_code_never_connects_and_is_never_repeated` |
| A key or sign-in revoked at the provider ends every task as signed out. | `a_revoked_account_runs_no_task` |
| A reply cut off after sending ends the task without a draft, and is never sent again. | `an_interrupted_reply_is_never_retried` |
| Cancelling stops the upstream request and leaves the provider usable. | `cancelling_stops_the_task_and_leaves_the_provider_usable` |
| The reader's spend bound (#17) holds: refused with `Quota` and nothing sent, or no dearer than the bound. | `the_readers_spend_bound_holds` |
| Core asks for the reader's consent and checks their limits before any provider runs. | The server's gate ([`gate.rs`](../../../crates/intelligence/src/gate.rs)) and the AI accounts [conformance suite](../../../crates/conformance/src/suite/ai_accounts.rs) |
| No failure repeats the passage. No code, key or token reaches a log, standard output, a failure, usage or a draft. | `failures_carry_no_text_or_secret`, and the secrets check after every test |

**Modalities.** Speech for Listen (#104), transcription for dictation, and image description for figures (#72) each have their own experimental interface in the kit's [`modality.rs`](../../../crates/testkit/src/provider/modality.rs). Each also has a contract (`Speech`, `Transcription`, `ImageDescriptions`) and a stand-in in [`standin.rs`](../../../crates/testkit/src/provider/standin.rs) that passes it (`StandInSpeech`, `StandInTranscription`, `StandInImageDescription`); [`modality_contract.rs`](../../../crates/testkit/tests/modality_contract.rs) runs them. A provider for one modality never receives another's input. Audio and images leave the server only in a request built from the reader's own choice of that modality (`ReaderChoice`), which the request types require. Every modality contract checks:

- one declared task with exactly its modalities;
- an `UNSUPPORTED` refusal, with nothing sent, for an unknown voice or language, an overlong segment, an audio or image type the provider doesn't take, or an image over its size;
- the spend bound, cancellation and declared hosts;
- failures without text, and no secret in logs.

Each modality then adds its own checks:

- Speech returns standard audio, with word timings in order inside the text, or `null` timings for core to estimate.
- Transcription returns the recording's words.
- Image description cites only the approved context it was given.

Real-time voice stays the conversation task's alone, and no task makes images.

**Branding, model discovery, live voice and actions (#202).** Every provider declares its `branding` and its models, and the contract suite checks both:

| Rule | Enforced by |
| --- | --- |
| The branding is drawable by core: a short monogram, a site the provider declares, and a carrying program only for a harness. | `the_provider_is_branded_for_core_to_draw`, `Declaration::problems` |
| The models it lists are ones it serves. Listing sends nothing, matches the declared source, and each listed model runs when named for its tasks and refuses the others before sending. An account's list needs that reader's sign-in. | `the_models_it_lists_are_ones_it_serves`, `a_signed_out_reader_lists_no_account_models` |
| Live voice is the conversation alone, live and voice both ways. A text task can't be live, and the conversation can't be text. | `Declaration::problems` |
| A live voice hears a finished turn whole and answers it in words and sound, never answers an unfinished one, answers a typed line, names each turn once, proposes nothing when no action is offered, and ends once, after which nothing arrives. It also passes every modality check. | The voice agent checks in [`contract.rs`](../../../crates/voice-api/src/contract.rs), run against the stand-in services in [`voice.rs`](../../../crates/testkit/src/voice.rs) |
| Actions are known and declared on their one task. A finished turn that asks proposes the action once, for that turn. An unfinished, declined or unrelated turn, or an action core didn't offer, proposes nothing. Every proposal passes core's `ActionGate`. | The action checks in `voice.rs`, run through `VoiceTurns` |

The built-in providers declare:

| Provider | Badge | Site | Models |
| --- | --- | --- | --- |
| OpenRouter (key route, sign-in and records) | OR | openrouter.ai | `CONFIGURED`: the named route's model |
| OpenRouter through OpenCode (#157) | OR, via OpenCode | openrouter.ai | `CONFIGURED`: the one model this reader's route pins for the session (#160) |
| ChatGPT plan with Codex | CG | chatgpt.com | `CONFIGURED`: the route's model |
| ChatGPT voice (#170) | CG | chatgpt.com | `DECLARED`: `chatgpt-voice`; the conversation only, no action, App Server launch |
| Claude plan | CL | claude.ai | `DEFAULT`: Claude's own |

Settings and the model picker still draw from their own records. Showing the declared badge and the `models` list there is Settings work ([#207](https://github.com/StevenBuglione/wordperch/issues/207)). The Codex voice route checks its declaration, but still runs its own session ([`voice`](../../../crates/intelligence/src/voice)) rather than the kit's `RealtimeVoiceProvider`. No action is offered anywhere yet: bookmarking by voice is [#59](https://github.com/StevenBuglione/wordperch/issues/59).
