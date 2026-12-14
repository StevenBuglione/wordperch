# Server-side provider plugins

[Core boundary](../platform/core-boundary.md) · [Providers](providers.md) · [Contracts](contracts.md) · [Qualification](qualification.md)

**Decision record · December 13, 2026 · [#96](https://github.com/StevenBuglione/wordperch/issues/96).** WordPerch Intelligence runs on the server through provider plugins. Each one implements one contract, `IntelligenceProvider`, in [`plugins/api`](../../../plugins/api/src/main/kotlin/wordperch/plugin/api/Intelligence.kt). Core keeps every policy decision, as the [core boundary](../platform/core-boundary.md#what-stays-in-core) requires. The device-side personal runtime retires once server-side providers cover its tasks.

## The contract

| Part | Type | What it carries |
| --- | --- | --- |
| Capability declaration | `ProviderDeclaration` | Id and label; `execution` (`IN_PROCESS` or `HARNESS`); destination, recipient and payer, which must match the shared `InferencePath`; account model; each task with its exact input and output modalities; the cost, data handling, licensing and sign-in text shown at consent and approval; and the recipe for a harness. `problems()` refuses an inconsistent or over-broad declaration before registration. |
| Per-reader account | `ReaderAccounts`, `SignIn` | `status`, `beginSignIn` and `disconnect` for one named reader. `SignIn` exposes the provider's own page and domain, `prepare` (shape check, so a bad paste keeps the flow open), a single `submit` and `cancel`. Account models are `NONE`, `HOUSEHOLD_KEY`, `READER_SIGN_IN` and `READER_KEY`. |
| Request | `TaskRequest` | Reader, task, passages already fenced and approved by core, language and resolved model. Its `toString` prints the task only. |
| Result | `TaskResult`, `Draft`, `Usage` | A typed draft (`Explanation`, `Question`, `Summary`) that core still validates, plus usage: model, units, cost in millionths, the provider's own reference and every host contacted, including an agent's web requests. Unknown values stay null. |
| Failure | `ProviderFailure`, `ProviderProblem` | A category only (signed out, wrong account, cancelled, unavailable, failed, sign-in failed, code format, unsupported). The optional detail is safe for an operator. |
| Cancellation | Coroutine cancellation | Cancelling `run` must stop the work and close the upstream request. Core cancels on the reader's request, on disconnect and when the caller goes away. |
| Container recipe | `HarnessRecipe` | The fields [#154](https://github.com/StevenBuglione/wordperch/issues/154) needs: program, version, vendor source over https, exactly one of SHA-256 and signature source, base image pinned by digest (or none, for an image built from scratch), launch mode (ACP, stream-JSON or app server), egress hosts, tool allowlist (`wordperch:<tool>` and `files:/work` only), sign-in method, whether the terms require the unmodified program, and memory and process limits. |

Core's side is [`ReaderProviders`](../../../services/server/src/main/kotlin/wordperch/server/providers/ReaderProviders.kt), which wraps any per-reader provider:

- Every call acts for the signed-in reader only. A request for any other reader is refused before the provider runs.
- The TV only shows a single-use QR reference that the same reader's phone redeems. The provider's page and code never involve the TV.
- Sign-in flows and handoffs are held by core under secret ids and expire after 10 and 5 minutes.
- Only one task per reader runs at a time, and only that reader can cancel it.
- A task runs only if its exact capability is declared **and** the reader's connection permits it on the shared inference path (`ReaderConnection.permits`). Claude is the only server-held path qualified today, so a new provider stays unavailable until its path is qualified in `shared/core`.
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

## Answers to the research questions

**Do provider terms allow server-side use of a personal plan?** This is tracked per provider, not decided by the contract. The contract makes the existing rule enforceable: a provider cannot run for a reader until its `InferencePath` is qualified for server-held connections, and its declaration cannot widen that path.

| Provider | Server-side status |
| --- | --- |
| Ollama | Household model, qualified. Still behind `ReadingProvider`. |
| Claude | Qualified for each reader's own plan, Explain only ([#69](providers.md#claude-subscription)). **Now behind the contract.** |
| Antigravity | Owner decision for each adult reader's own account, Explain only ([#156](https://github.com/StevenBuglione/wordperch/issues/156)). No server code yet. |
| ChatGPT and Codex | The plan route runs on the reader's own desktop today ([#47](https://github.com/StevenBuglione/wordperch/issues/47)). Server-side use of a ChatGPT plan needs its own reading of OpenAI's terms. Live voice is a loopback preview. |
| OpenRouter | Conditional on [#17](https://github.com/StevenBuglione/wordperch/issues/17) and [#68](https://github.com/StevenBuglione/wordperch/issues/68). Device-side code only, in `shared/accounts`. |

**How do `ReadingProvider`, `ProviderRegistry` and the pinned Ollama path move?** `ProviderRegistry` stays in core as the registry and policy: no silent fallback, and the consent gate. `ReadingProvider` and the plugin-assistant shim keep working until Ollama moves. Ollama then becomes an `IntelligenceProvider` with account `NONE`, keeping its digest pin and loopback rule, and the registry resolves both kinds through the same path.

**How do streaming, cancellation, receipts and one-use approvals cross the boundary?**
- **Streaming.** A result is returned whole, because core validates the complete draft before anything reaches the reader. Progress events that carry no model text can come later without breaking the contract.
- **Cancellation.** Coroutine cancellation, as described above. Claude's provider kills the process tree. The [OpenCode trial](provider-lab.md#opencode-sandbox-trial--december-13-2026) showed that an agent's connection closes on cancel, but not whether the provider stopped (#159).
- **Receipts.** The provider reports `Usage` and core writes the receipt (`Intelligence.record` and `settle`). A provider never writes receipts and never estimates what it doesn't know.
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
| OpenRouter, API keys | Device-side `shared/accounts`. | The in-process provider for tool-free tasks ([#172](https://github.com/StevenBuglione/wordperch/issues/172)), and the OpenCode recipe for agent tasks ([#157](https://github.com/StevenBuglione/wordperch/issues/157)). See [route per task](#route-per-task). |
| ChatGPT and Codex | Device-side runtime (`apps/connector`, `apps/personal`, `RuntimeBroker`). | A server-side provider after the terms review ([#170](https://github.com/StevenBuglione/wordperch/issues/170)); then retire the device-side runtime ([#171](https://github.com/StevenBuglione/wordperch/issues/171)). |
| Ollama | `LocalReadingProvider` behind `ReadingProvider`. | `IntelligenceProvider` with account `NONE`, as the core boundary's first deliverable ([#169](https://github.com/StevenBuglione/wordperch/issues/169)). |

## First deliverable

**Done December 13, 2026:**
- [x] The contract is in `plugins/api`, as plugin API 1.1.
- [x] Claude runs behind it as a built-in provider, with no change in behaviour: the six `ClaudeReadersTest` cases pass unchanged.
- [x] Core's policy lives in `ReaderProviders`. Its tests cover failure naming, undeclared tasks and modalities, unqualified paths, one task per reader, cancellation, and a request made for another reader.
- [x] The contract suite, `ProviderContract`, ships as test fixtures of `plugins/api`. The fake provider (with and without accounts) and Claude, on a stand-in binary and engine, pass it.

**Verification:** `tools/dev/gradlew :plugins:api:test :services:server:test`. The tests use synthetic text and stand-ins only: no account, key or kept lab profile.

## Adding a provider (#71)

1. Start from [`FakeProvider`](../../../plugins/api/src/testFixtures/kotlin/wordperch/plugin/api/testing/FakeProvider.kt) and write the declaration first. Declare only tasks and modalities you have qualified. Unknown or conflicting capabilities are refused.
2. Implement `run` and, for per-reader accounts, `ReaderAccounts` with the provider's own sign-in. Map every failure to a `ProviderProblem`, and keep passage text, output and codes out of `detail`.
3. For an agent program, write the `HarnessRecipe`. It runs only in core's container sandbox (#154); there is no host launch path.
4. Extend `ProviderContract` in the provider's tests with a stand-in upstream, and add provider-specific cases.
5. Qualify the inference path in `shared/core` (`InferencePath`, `ReaderConnection`) with the evidence from [qualification](qualification.md). Until then core refuses every task.
6. Register the provider with `ReaderProviders` or the registry, and add its failure reasons to `http/FailureStatus.kt`.
