# Official provider integration plan

[Implementation plan](../11-intelligence.md) · [Data flow](contracts.md) · [Release checks](qualification.md)

**Planning review on December 12, 2026.** See the [local sign-in and Explain evidence](provider-lab.md) for the current desktop experiment. These are candidate integrations. Recheck the linked terms and documentation for the actual app distribution, intended users and provider account before testing with a real account or enabling a release. A documented protocol alone cannot settle whether a particular use is permitted. Record unresolved cases and seek provider clarification before enabling them.

## Decision record

Keep a versioned record for each combination of adapter, credential type, execution host, distribution and task family. Include it with the release evidence. Ship a reviewed capability list with the app and server. The effective set is the intersection of that list, installation policy, current provider permission, live account catalog, device support and reader consent. Operators can narrow it. Custom endpoints, plugin metadata and remote model descriptions cannot expand it.

| Required record | Example for the first personal trial |
| --- | --- |
| Integration and evidence | ChatGPT plan usage, official terms and API pages below, retrieval date, reviewed adapter version and source revision |
| Deployment and audience | Eligible local open-source installation, one adult test reader, desktop runtime under their control, supported region |
| Credential lifecycle | Own registration, system browser, local credential vault, refresh, disconnect, revocation and recovery tests |
| Approved data and tasks | Reader-initiated Explain, one synthetic excerpt, text only, no tools, no account sharing |
| Billing and restrictions | Individual plan, free access through WordPerch, no pooling, no fallback, no scheduled execution |
| Verification | Build and transport, owner of review, redacted test IDs, remaining questions, recheck trigger, disable switch |
| Decision | **Pending** until use, deployment, audience and technical checks are resolved. Then record allowed combinations or defer with a reason. |

Recheck on changes to provider rules, login flow, adapter version, execution host, data handling, monetization or audience. A change that invalidates an assumption disables the affected route until reviewed. Plan for a new release or local operator policy update to disable a provider, without depending on a WordPerch cloud service.

### Common rules

- **Every AI agent program runs in a sandbox.** This is an owner rule from December 13, 2026, and it has no exceptions. It covers Claude Code, Codex, Antigravity and any future harness, in the product, developer labs and tests. In the product the sandbox is the managed container from [#154](https://github.com/StevenBuglione/wordperch/issues/154): a non-root user, a read-only root filesystem, no capabilities, `no-new-privileges`, a tmpfs workspace, only the reader's own profile volume, and outbound traffic limited to the provider's hosts. Developer labs may use Bubblewrap with the same limits. A reader-chosen existing install runs inside the same sandbox, never on the host. A runtime refuses to start without a sandbox, and tests prove it.
- **Agents get an allowlist of tools, never the host.** A general-purpose WordPerch agent needs tools so it knows what it can and cannot do. Each task declares its allowlist:
  - WordPerch's own MCP tools ([#109](https://github.com/StevenBuglione/wordperch/issues/109)), scoped to the reader;
  - file tools limited to the sandbox's staged workspace.

  Web access is open (below). Everything else is denied: the harness's shell, subagents and any other MCP server. The WordPerch MCP server enforces permissions, the spoiler fence and consent itself, and never trusts the agent. Writes are reviewable proposals the reader approves. Text from books and notes is treated as untrusted input, and tests include prompt-injection cases. A task that needs no tools, such as Explain, runs with none. Agents get the full context their task needs: the page on screen, the selection and surrounding text, and the reader's own notes and highlights for reader tasks. **Web access is open (owner decision, December 13, 2026).** Agents may search and fetch the web freely in any task, with no per-query approval or site allowlist. The sandbox still applies, so the agent's own egress goes through WordPerch's proxy, and every web request is logged in the task's receipt for the reader to review. Fetched pages are untrusted input. Results published to shared catalog fields still never carry one reader's notes, highlights or progress (#79).
- Use provider-hosted login or the unmodified official application's published authentication flow. Use WordPerch's own app identity and approved branding. No password fields for third-party services, copied sessions, extracted cookies, imported CLI tokens, borrowed OAuth clients, unofficial subscription endpoints or quota bypasses.
- Follow [native OAuth guidance](https://www.rfc-editor.org/rfc/rfc8252.html) and [current OAuth security practice](https://www.rfc-editor.org/rfc/rfc9700.html) where applicable. Use a maintained library, system browser, single-use state, PKCE with S256, provider-specific redirects and OIDC nonce validation where supported. Bind only the required loopback interface for a local callback. Close the listener on completion, timeout or cancellation.
- Follow [secret lifecycle guidance](https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html). Prefer Keychain, Android Keystore-backed protection, Windows credential storage or Linux Secret Service. If protected storage is unavailable, offer a supported memory-only session or leave persistence off. Do not save secrets in app preferences, generic browser storage, SQLite household backups, arguments, shell history, crash reports or logs.
- Keep personal, institutional and service credentials distinct. No shared personal allowances or automatic account cycling. Use an independently authorized billing source for an approved service job. Never treat a successful CLI test, existing subscription or API key as general permission to redistribute access.
- Validate minimum age, audience, region, copyright and content rights, retention, training controls and data disclosures for each destination. A reader's possession of a book alone does not establish permission to transmit its contents to every service. Default to minimal selected text, no titles or attachments unless necessary, and local processing if external use is disallowed or unresolved.
- Consult [T3 Code's account policies](https://t3.codes/docs/faq), [Codex setup](https://t3.codes/docs/providers-codex), [Claude setup](https://t3.codes/docs/providers-claude) and [ACP support](https://t3.codes/docs/providers-acp) for interaction patterns. Review permission against each provider's own documents. No dependency on T3 Connect, T3 telemetry or copied internal login drivers.

## Ollama

*Not part of the product. WordPerch offers no models that run on the owner's own computer. This is kept as the plan of December 12, 2026.*

**First local target.** Keep the existing loopback pin and add individually approved model profiles. Query [installed models](https://docs.ollama.com/api/tags) and verify the full digest before dispatch. A changed digest requires requalification. Check the model license and tested context budget. Use [structured output](https://docs.ollama.com/capabilities/structured-outputs), bounded streaming and the same source validators as cloud paths.

Use [Ollama's local-only configuration](https://docs.ollama.com/faq) together with blocked external egress. A loopback address alone does not establish private inference. No automatic model pulls. Give a clear explanation of a missing model, local capacity or pin mismatch.

**Pass when** source-only and local modes run without a public route, an explicitly granted reader can Explain, the second reader cannot trigger the model, model swaps stop work, and cancellation releases capacity.

## ChatGPT

**First personal target.** Use [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source) for eligible deployments, separately from WordPerch sign-in. The [Sign in with ChatGPT terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) apply to this path. Confirm project and account eligibility, required privacy notices, age rules and the actual distribution. Reassess a paid or hosted offering through the provider's supported process. Preserve free access to this connection in WordPerch.

1. **Register on the personal host.** Start with the [official registration flow](https://developers.openai.com/siwc/token-sharing-open-source/sign-in). Create a stable opaque `ext_agent_host_id` for that host. Follow the [documented host formats](https://developers.openai.com/siwc/token-sharing-open-source). For a random UUIDv4, include the `urn:uuid:` prefix. Open the browser under WordPerch's own name. For the documented open-source flow, bind the callback to `127.0.0.1`, keep its path stable, and use the exact same URI during the exchange. Keep the issued client ID scoped to its account and workspace.
2. **Check plan permission.** Validate issuer, signature, audience, expiry, nonce, returned identity and granted scopes. Require `chatgpt.tokens.use.direct` before inference. Treat identity-only success as a separate state. Do not retry consent automatically or mistake the user's email for a workspace identity.
3. **Discover models.** Follow [models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference). Request `GET /v1/models` with the user's active grant. Use visible entries, provider ordering and display names, and preserve the exact selected slug. Refresh on account change or loss of availability. Filter further by WordPerch task tests.
4. **Generate on the reader's runtime.** Call the public `POST /v1/responses` endpoint directly with `stream: true` and `store: false`. Apply the documented [preview limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations). Do not assume generic API parameters, background mode, audio, imagery or arbitrary tool support. Send the smallest authorized packet. Keep request tools empty. Validate the terminal stream event, draft and actual model before publication.
5. **Make usage legible.** Follow [OpenAI's UI guidance](https://developers.openai.com/siwc/ui-ux-guidelines). Use **Continue with ChatGPT**, then the one-time plan explanation. Show **Using ChatGPT plan** beside the active model and **Manage usage** at a limit. Never silently switch to an OpenAI API key or another registration.
6. **Manage sessions.** Persist tokens only locally under reader control. Keep independent accounts separate, serialize refresh and replace rotating credentials atomically. Follow [session revocation](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions) and [error recovery](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery). On disconnect, clear local authorization and tell the user if remote revocation could not be confirmed.

**Deployment decision.** See the [personal route decision](personal-routes.md) of December 13, 2026 for every surface. Start on a personal desktop runtime. A shared server, a browser tab or a TV never holds the persistent subscription tokens. A paired display may request an action only with proof from the same reader and only after the runtime and display path qualify. Keep personal background work off in this release. Future background work would require explicit consent and a separately reviewed execution route.

**Pass when** identity-only, wrong workspace, rejected callback, revoked access, changed catalog, interrupted refresh, quota and two-user isolation tests pass, plus a real synthetic Explain on an eligible setup. No other reader or scheduled job can start a plan request.

### Live voice through Codex App Server

**Live on one private Linux test account. Disabled in normal builds.** The [App Server guide](https://learn.chatgpt.com/docs/app-server) documents embedded clients, managed ChatGPT sign-in and how clients opt in to experimental methods. An [OpenAI contributor diagnosed a ChatGPT-authenticated WebRTC failure](https://github.com/openai/codex/issues/40140) through `thread/realtime/start`. This is evidence of the transport. It does not establish availability on a particular plan. The [protocol source](https://github.com/openai/codex/blob/main/codex-rs/app-server-protocol/src/protocol/common.rs) marks realtime calls experimental. A model mentioned in a past workaround is insufficient evidence for choosing a model today.

WordPerch's text trial uses [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source). The [app-server setup for that grant](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server) routes requests to Responses. Its [preview limits](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) exclude audio input and transcription. Never replay this token against a private voice endpoint. For the distinct managed login, the [App Server authentication guide](https://learn.chatgpt.com/docs/app-server#auth-endpoints) says existing local or open-source integrations may continue using that authentication. OpenAI recommends migrating to Sign in with ChatGPT and excludes commercial and hosted services from App Server authentication. WordPerch already had a local App Server client at revision `79b117e` in `server/live_voice.py`. The later qualification build continued that local experiment. This evidence does not certify a new distribution. Keep this investigation on a reader-controlled computer. Do not place a personal login on the household server. [ChatGPT Voice availability and limits](https://help.openai.com/en/articles/20001274-chatgpt-voice) vary by experience. WordPerch cannot infer an eligible account, allowance or billing from access to ChatGPT text or from a list of voices.

[OpenAI’s desktop pricing](https://learn.chatgpt.com/docs/pricing#how-much-does-voice-cost) lists $0.05 per minute against the Codex usage budget for Voice in Desktop and separate usage for the task model. The published rate for additional Plus or Pro credits and credit-based Business, Edu and Enterprise workspaces is 1.25 credits per minute. Those figures describe the first-party desktop experience. Keep WordPerch pricing unknown until OpenAI confirms the integration and its billing. No automatic fallback, separate API credentials or task handoffs during the voice experiment.

[Section 8 of OpenAI’s Service Terms](https://openai.com/policies/service-terms/) limits ChatGPT Voice Output to noncommercial use and restricts redistribution as audio files. Confirm which terms apply to the Codex voice transport before distribution. Keep audio recording, export, narration caching and redistribution out of this experiment.

The [private voice preview](provider-lab.md#live-voice-preview) uses a pinned local binary, fresh in-memory home and managed browser sign-in. The only thread is ephemeral with startup context off, client-managed handoffs and no transcript-tail forwarding. The voice role prompt contains no reader content. The media peer sends a synthesized request. Only an exact match can submit the one allowed operation. The shared client independently writes a bookmark in a disposable book and checks the saved record before requesting a spoken acknowledgment. No model response selects the operation, book, reader, network endpoint or tool. The preview separates sign-in from the audio request. The host checks for cancellation before opening the system browser, while waiting for the account and before requesting audio. A pending login requires an acknowledged cancellation. Sign-out requires an acknowledged logout and a subsequent empty App Server account. An uncertain result leaves a warning. The latest live check used the reader's sign-in control, started a synthetic command separately and confirmed local logout. Cancellation, sign-out before audio and uncertain logout have simulated coverage. The launcher now requests the [hosted completion page](https://learn.chatgpt.com/docs/app-server#auth-endpoints) to avoid a local success URL containing identity claims when supported. Two live sign-ins succeeded with this option enabled. The callback page was deliberately left uninspected. Avoid collecting callback addresses or including them in screenshots.

Open questions include attribution on a usage statement, provider retention, broader account and deployment eligibility, remote revocation scope, repeated turns, interruption, quota failures and physical audio routing. A successful trial cannot establish those properties. Keep personal credentials away from the shared server and use a separate qualification for every new action. A managed logout acknowledgment and an empty local account do not establish a provider-wide revocation.

### ChatGPT and Codex on the household server

**Decision · December 14, 2026 · [#170](https://github.com/StevenBuglione/wordperch/issues/170), part of [#96](https://github.com/StevenBuglione/wordperch/issues/96).** The parent session set the architecture under the owner's delegation. Codex is an agent program, so it runs as a harness recipe in the [agent runtime](../platform/agent-runtime.md) ([#154](https://github.com/StevenBuglione/wordperch/issues/154)). It uses the reader's own ChatGPT sign-in through Codex's device sign-in, and the server keeps the tokens in that reader's [vault](../platform/credential-vault.md) ([#91](https://github.com/StevenBuglione/wordperch/issues/91)). The plain OpenAI API with the reader's own key is an in-process provider for tool-free tasks only, like [#172](https://github.com/StevenBuglione/wordperch/issues/172). This record reads OpenAI's terms for each route. It does not repeat the [desktop decision](personal-routes.md), which still governs Sign in with ChatGPT.

**Pages read on December 14, 2026.** All quotes are verbatim.

| Page | What bears on a household server |
| --- | --- |
| [Terms of Use](https://openai.com/policies/terms-of-use/) (effective January 1, 2026) | A user may not “share your account credentials” or “make your account available to anyone else”. A user also may not “automatically or programmatically extract data or Output”. |
| [Sign in with ChatGPT terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) (effective November 4, 2026) | Persistent token storage “must be local and under the user's control, not in a remote or managed environment.” Plan requests “must originate from the user's local runtime or a remote runtime only that user controls.” Using one user's plan for another user's requests is prohibited, and so is pooling, reselling or sharing plan usage. |
| [Sign in with ChatGPT for open source](https://developers.openai.com/siwc/token-sharing-open-source) (no date) | The flow is for “open-source and locally hosted apps”. A paid or remotely hosted app must use the interest form. The [self-hosted VM page](https://developers.openai.com/siwc/token-sharing-open-source/self-hosted-vms) covers a user moving their own session to their own VM. |
| [Codex authentication](https://learn.chatgpt.com/docs/auth) (no date) | Device code is preferred when “running the CLI in a remote or headless environment”. It must be enabled in the account's or workspace's ChatGPT security settings. As a fallback, “you can copy your cached credentials to the headless machine.” “Treat `~/.codex/auth.json` like a password: it contains access tokens.” “Use API key authentication for programmatic Codex CLI workflows, such as CI/CD jobs.” “API keys are still the recommended default for automation.” |
| [Codex account auth in CI/CD](https://learn.chatgpt.com/docs/auth/ci-cd-auth) (no date) | “The right way to authenticate automation is with an API key.” The account workflow is for “enterprise and other trusted private automation”, where “the runner is trusted private infrastructure”. Codex writes refreshed tokens back to `auth.json`. The guide says to “Keep the refreshed `auth.json` for the next run” and not to share one file across concurrent jobs or machines. |
| [App Server](https://learn.chatgpt.com/docs/app-server#auth-endpoints) (no date) | “App-server authentication has never been permitted for commercial or hosted services.” Local or open-source applications may keep using it. |
| [Usage policies](https://openai.com/policies/usage-policies/) (effective November 20, 2026) | A model-access intermediary needs prior approval. That “does not apply solely because an application integrates OpenAI models.” |
| [Service terms](https://openai.com/policies/service-terms/) (updated November 13, 2026), section 8 | “ChatGPT Voice Output is for non-commercial use only.” |
| [Using Codex with your ChatGPT plan](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan) (no date) | Codex is included in ChatGPT plans. Signing in to Codex brings in the ChatGPT Terms of Use. Nothing says where the CLI may run. |

**Decision for each route.** Each row is tracked in [qualification](qualification.md#chatgpt-and-codex-on-the-household-server).

| Route | Reading | Status |
| --- | --- | --- |
| Text through Sign in with ChatGPT, with tokens held on the household server | The terms require local storage under the user's control, “not in a remote or managed environment”. A server the reader does not operate is not that. | **Deferred.** It stays on the reader's own desktop ([#47](https://github.com/StevenBuglione/wordperch/issues/47)). A hosted or remotely run WordPerch would need OpenAI's interest form first. |
| Text through the Codex CLI, with the reader's own ChatGPT sign-in, in the sandbox | For the person who operates the server, this matches the documented case of their own headless machine, although OpenAI still recommends API keys for automation. For any other reader, their token sits on a server someone else controls. The Terms of Use forbid sharing account credentials, and OpenAI has not addressed this case. | **Operator only, behind the owner's switch.** The owner asked for ChatGPT on their iPhone through their own server. `InferencePath.CODEX_PLAN` serves only the reader the owner's switch names, and only Explain. Every other reader sees "Not available for your account yet", and every step refuses them, because their case still needs OpenAI's answer. The route is off until the owner turns it on, and it is not qualified until the operator's first live run (see below). |
| Live voice through Codex App Server, on the household server | App Server authentication “has never been permitted for commercial or hosted services”. Local or open-source applications may keep using it. Voice output is non-commercial only. | **Owner decision, December 14, 2026: operator only. Built. No live call is on record yet** ([operator voice](#the-operators-voice)). In the owner's words, “we need the solution that allows us to use the codex live voice agent”. WordPerch is open source (MIT), runs on the owner's own machine and serves their own household without charge. The restriction is aimed at “commercial or hosted services”, and voice output is used non-commercially here. An iPhone has no local runtime, so the server the owner runs is their local runtime. Its own separate switch, “Allow the operator's ChatGPT voice through Codex”, is off by default. Other readers stay deferred: their tokens would sit on a server they don't control. The [local preview](#live-voice-through-codex-app-server) stays the developer's lab for it. |
| OpenAI API with the reader's own API key, in process | Ordinary API use. The reader's own key and billing serve only that reader's requests, and WordPerch is not a model-access intermediary. | **Not built and off.** The current server has no such provider. One would need a live synthetic run with an approved spend ceiling. |

**OpenAI API key provider.** The current server has no OpenAI key provider. One would run in the server process with no container engine and serve only tool-free tasks, starting with Explain.

- **Linking a key.** The reader opens OpenAI's own key page (`platform.openai.com/api-keys`) and pastes a key. The key must be one line starting with `sk-`, with no spaces. It is checked with `GET /v1/models`, which generates nothing and costs nothing. Only then is it sealed into the reader's `intelligence/openai` vault slot. A refused key is never stored or repeated.
- **Requests.** Each request is one `POST /v1/responses` with `store: false`, no tools, the qualified model, a strict JSON schema for `meaning` and `evidence`, and an output cap. The answer must pass the same grounding check as every Explain route.
- **Failures.** A refused key marks the slot `needs_relink` and returns `signed_out`. Exhausted credit returns `account`. A rate limit or server error returns `unavailable`. Nothing retries, reroutes or falls back to another account.
- **Receipts.** The receipt records the response ID, input and output tokens and the actual model. The cost stays unknown, because the response does not report one.
- **Cancelling** closes the HTTP exchange.
- **Disconnecting** removes the key from the vault. Revoking it is a separate step on OpenAI's key page.

**Codex provider.** [`providers/codex.rs`](../../../crates/providers/src/codex.rs) runs OpenAI's unmodified Codex CLI only in the sandbox.

- **Recipe.** Codex 0.180.0, from `codex-x86_64-unknown-linux-musl.tar.gz` on its [GitHub release](https://github.com/openai/codex/releases/tag/rust-v0.180.0). The recipe carries the archive's SHA-256 as GitHub reports it (`5e71d014…a008`). That pinned digest is the only check: this asset has no sigstore bundle beside it (only the `codex-package-…` archives have one), and `gh attestation verify` finds no attestation for it. The program is statically linked, so its image needs only the program, a trust store and a user entry.
- **Image.** By default the server downloads nothing. The owner can approve OpenAI's download ([recipes](../platform/agent-recipes.md#downloads)), or as before the owner downloads the release archive once and names it with `tools/release/household ai --providers …,codex --codex-archive PATH`, which refuses any file that doesn't match the pinned SHA-256. Each household update copies it into the install by checksum and sets `WORDPERCH_CODEX_ARCHIVE` to that copy; a dry run says "Would copy Codex 0.180.0 …". [#177](https://github.com/StevenBuglione/wordperch/issues/177)'s image updates check the archive against the recipe's SHA-256 before anything is unpacked. The archive must hold exactly one Codex program, which goes into the image unmodified. The new image must report the recipe's version in an empty scratch volume before it replaces the working one. Until the archive is there, Admin shows the image as waiting, with that reason. `WORDPERCH_CODEX_TRUST_STORE` overrides the system trust store.
- **Owner's switch.** Admin › AI and X-Ray › “Allow the operator's ChatGPT plan through Codex” is off by default, with the terms points beside it. Installing ChatGPT from the [marketplace](../platform/plugin-marketplace.md#installing-an-ai) turns it on for the admin who installs it, with no `WORDPERCH_AI_PROVIDERS`. Turning it on from a browser that is also signed in to the reader app records that reader as the operator. Without a reader session it is refused with `codex_operator_reader_required`. While it is off, nobody sees ChatGPT. Turning it off refuses new requests at once, ends an answer or a call that is running within about a second, and keeps the operator's sign-in until they disconnect ([what happens](support.md#turn-an-account-or-a-task-off)).
- **Egress** is limited to `openai.com`, `chatgpt.com` and their subdomains, on port 443.
- **Sign-in.** Settings › Personal accounts › ChatGPT › Connect. `codex login --device-auth` runs in a new sandbox container for that reader. The reader's own device (never the TV) opens OpenAI's page and types the one-time code WordPerch shows, or scans its QR code on another device. The reader never pastes anything back: the phone polls, and the sign-in finishes when Codex exits. If the account has not turned on device code sign-in, the sheet says where to turn it on: ChatGPT's security settings for a personal account, or the workspace's permissions, set by its admin. The plugin contract gains `SignIn.userCode` for this, and #101 and #155 carry it to the screens. When Codex reports success, the server reads Codex's `auth.json` out of the run's volume and seals it into the reader's `intelligence/codex` vault slot. Then it removes the volume.
- **Runs.** Each run gets a new volume. The reader's `auth.json` is unpacked into it inside the sandbox by the agent's own user, with mode `0600`. Rootless Podman's archive upload hands the volume's root folder to root, so the archive API is used only to read files back. It then runs `codex exec` with:
  - `--json` and `--ephemeral`;
  - the read-only sandbox, with user config and rules ignored;
  - web search and the shell tool off;
  - a fixed output schema built into the image;
  - the passage on standard input.

  The answer is refused if any item other than reasoning or an agent message appears, such as a command, a file change, a tool call or a web search. Afterwards, the server reads `auth.json` back and applies [#175](https://github.com/StevenBuglione/wordperch/issues/175)'s rules. The file must still be a ChatGPT sign-in for the same account as the copy the run started from. It replaces the vault copy only if that copy is unchanged since the run started, in one transaction. A sign-in, a disconnect or a newer refresh wins, and the losing copy is dropped. Only the outcome (`refreshed`, `discarded`, `rejected` or `failed`) and its time go to the owner's run log, never the file. Then the server removes the volume.
- **Explain from the reader.** The study page asks for Explain as a study set. Codex and Claude make one grounded explanation, so the account route asks for that explanation of the same passages and returns it as a one-item set, which is grounded again. Lenses other than the plain meaning are refused.
- **One reader at a time.** Each reader's runs and sign-ins are serialized, as the CI guide asks.
- **Failures.** A refused sign-in marks the slot `needs_relink`.
- **Receipts** record Codex's reported tokens and thread ID.
- **Disconnecting** removes the vault copy and asks OpenAI to end the sign-in. If OpenAI doesn't confirm it, the reader is told to check it in their ChatGPT security settings. See [ending access at the provider](provider-sign-in.md#ending-access-at-the-provider).

**Verified live in part.** On December 22, 2026 a chat ran on the server with a real ChatGPT plan ([#170](https://github.com/StevenBuglione/wordperch/issues/170)), so the device sign-in works and a real `auth.json` fits the vault. On December 23 two more test chats ([#227](https://github.com/StevenBuglione/wordperch/issues/227)) reached Codex, and WordPerch ended both too early. The automated tests use stand-ins only. Still to confirm with a real plan:

- `auth.json` refresh inside the sandbox;
- how Codex reports a refused or expired token;
- the effect of the configuration keys that turn off web search and the shell;
- egress limited to OpenAI's hosts;
- cancellation;
- the wording Codex prints when device code sign-in is off, and ChatGPT's exact menu path for turning it on;
- that `auth.json` names the account at `tokens.account_id`, which the write-back compares.

The developer lab for it is a separate `src/lab` run.

#### The operator's voice

The [Codex plugin](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-codex) drives Codex App Server's experimental realtime voice, as one of WordPerch's [voice agents](../platform/voice-agents.md). The [voice routes](../../../crates/http/src/api/voice) serve it to the operator's own device. The protocol follows Codex 0.180.0's `app-server-protocol` (`v2/realtime.rs`), checked against its source.

- **Owner's switch.** Admin › AI and X-Ray › “Allow the operator's ChatGPT voice through Codex” is off by default. It needs the plan's switch on, and turning the plan off turns the voice off too. Its points cover non-commercial use, the microphone opening only after Talk, no audio kept, and the plan's allowance.
- **Where it runs.** `codex app-server --listen stdio://` runs in the same sandbox as Explain, with the same image, egress and volume rules. It holds the reader's single Codex step for the whole session, so Explain and sign-in wait for it and a refreshed sign-in is never lost. On close the sign-in is written back by #175's rules and the volume is removed.
- **Voice.** The plugin lists the 26 voices that `thread/realtime/listVoices` returned for the pinned build. The picked one, or the first in the list, is set for every launch with `-c realtime.voice="…"`, because Codex's own list names no default for the v3 voices WordPerch uses. An offline check confirmed that Codex reads this setting. No signed-in account has confirmed how each voice sounds.
- **Transport.** `thread/realtime/start` uses WebRTC. The [server's own peer](../../../crates/providers/src/codex/webrtc) carries the audio and reads the transcript from the data channel, so the device never talks to OpenAI. The device sends and receives 24 kHz 16-bit mono PCM. Tests can carry the audio through App Server instead.
- **Model and turn-taking.** WordPerch sets neither. Codex 0.177.4 picks `gpt-live-1.1-codex` for this kind of session by default. The request can name another model, but whether a ChatGPT sign-in may use `gpt-live-1.2` isn't known, so WordPerch doesn't ask for it. The request has no field for turn detection, speech eagerness or interruption, and Codex passes on no event for the start of speech or a cut answer. `speech_eagerness` exists only in OpenAI's public Live API. A newer pinned Codex needs this checked again, in `v2/realtime.rs` and `protocol_frameless_bidi.rs`.
- **Talking over an answer.** The model listens while it speaks. WordPerch takes the first words of a new turn as the sign, drops what is left of the old answer, and gives what follows a new number. If the model goes on after a short pause, that is heard as a new answer.
- **The thread.** It is ephemeral and read-only, with approvals `never`, no search and no model fallback. When the reader talks in a chat, [the agent behind the voice](live-show.md) is this thread. It has the chat's model, WordPerch's own tools and nothing else, and the chat so far as messages marked as the past. Its context is the passage, which the server takes from its own copy of the book, within what the reader has read, never from the device. A book the reader keeps private from AI is refused. An older app that shows and saves nothing gets a thread without tools.
- **The device's session.** `GET /api/v2/me/voice/agents` lists the voices this reader may use. The session is the WebSocket `/api/v2/me/voice/live`, from a trusted origin only. Speech is passed on only after the reader chooses Speak, until Mute or End. [A live conversation](../platform/voice-agents.md#a-live-conversation) describes it, and the windows an older app still gets. Text-only replies drop the audio on the server. A session ends after 3 idle minutes or 15 minutes in all.
- **The words are kept, the audio isn't.** What both sides say is [saved in the reader's chat](../platform/voice-agents.md#the-words-are-saved-in-the-chat), after they agree to it. Audio passes through in memory. The receipt is task `voice`, charge `allowance`, with its start and end times and what the agent's turns used: no reference or words.

**Not yet verified live, in addition to the list above:**

- OpenAI's acceptance of App Server's realtime session for a ChatGPT sign-in, and its use of the plan's allowance;
- the voice's turn detection, transcript events and audio pacing over this path;
- latency from the phone through the server;
- each device's microphone and speaker on real hardware.

**On the devices.** The reader's own Talk panel ([#55](https://github.com/StevenBuglione/wordperch/issues/55)) shows Talk only while an agent is ready, and never on a TV. It names the agent and says that audio goes to OpenAI before listening starts. The [Talk panel](../../../apps/flutter/lib/reader/voice/talk.dart) turns its Speak, Stop, text-only and End into the session's frames. The microphone opens on Speak and closes on Mute, End, leaving, the background or a lost connection. The panel shows a red dot while it is open. Each device supplies 24 kHz 16-bit mono audio:

- iPhone and iPad: one AVAudioEngine with voice processing in the voice-chat mode, with iOS's microphone permission and its explanation;
- Android phones and tablets: `AudioRecord` at 48 kHz, halved to 24 kHz, and `AudioTrack`, with the microphone permission asked for on the first Speak;
- the browser: Web Audio at the browser's own rate, averaged down to 24 kHz, asking for the microphone on the first Speak.

**Recheck** on any change to the pages above, the Codex version or its sign-in, and before any distribution beyond the owner's household. Every [common rule](#common-rules) still applies.

### Live voice services the owner connects

**[#311](https://github.com/StevenBuglione/wordperch/issues/311).** The owner can connect a service that speaks the
common realtime events. WordPerch ships no address and recommends no vendor, so nobody has reviewed a service's terms
until its owner does. Review each one before real use:

| Service | Terms to check | State |
| --- | --- | --- |
| Codex Talk, with the operator's ChatGPT plan | [Service terms](https://openai.com/policies/service-terms/), section 8: ChatGPT Voice Output is for noncommercial use only | Owner decision above: operator only, at home. A real session hasn't been run. |
| A server at home | The model's and voice's licences, including whether generated speech may be used | Up to the owner |
| A vendor's realtime API, with the owner's key | Use by other people in the household, minimum age, retention of audio and text, use for training, voice output limits and price by the minute | None reviewed. The ChatGPT rule above isn't evidence for an API key, which has its own agreement. |

Each reader agrees to the destination first. The owner pays, and WordPerch doesn't limit the cost beyond the length of a talk.

## OpenRouter

**Second personal target.** Review [the service terms](https://openrouter.ai/terms), including its adult-user requirement, and every enabled upstream destination and model. Offer this route only where the deployment and reader qualify. The payer is the reader's OpenRouter account.

1. Follow the [OAuth PKCE guide](https://openrouter.ai/docs/guides/overview/auth/oauth) on the personal runtime. Use a fresh verifier, state and S256 challenge. Use the documented local callback for a local app. Exchange the single-use code through `/api/v1/auth/keys`. This yields a user-controlled API key. Keep it in the personal credential store.
2. Offer a user-chosen credit limit during setup. Read back the [actual key information](https://openrouter.ai/docs/api/api-reference/api-keys/get-current-api-key). Treat a suggested limit and an enforced limit separately. Handle unknown or changed balances without fabricating costs.
3. Intersect the [model catalog](https://openrouter.ai/docs/guides/overview/models) with tested endpoints, context requirements and privacy policy. Display OpenRouter **and** the chosen inference provider before consent. Avoid dynamic routing aliases for pinned operations.
4. Apply documented [routing controls](https://openrouter.ai/docs/guides/routing/provider-selection). Restrict `only` to the approved upstream, set `allow_fallbacks` false and `require_parameters` true. Where required, enforce data-collection restrictions and zero retention. Reject a route if it cannot meet them. Never imply the aggregator itself is absent.
5. On disconnect erase the locally stored key and show where to revoke it at the provider. Verify revocation before describing it as complete. Do not request account-management privileges to simplify setup.

**Offline route checks, December 12, 2026.** The connector fixture, removed in #260, binds one fixed sentence to the same reader, connection revision, selected model, upstream endpoint, price and one-cent test key. It refuses a base provider slug that could also select another endpoint. It verifies the [endpoint listing](https://openrouter.ai/docs/api/api-reference/endpoints/list-all-endpoints-for-a-model) before approval and again before use. The [routing limits](https://openrouter.ai/docs/guides/routing/provider-selection) use USD per million tokens, while endpoint rates use USD per token. The fixture checks the reported provider, terminal message, token counts, cost and payer against [usage accounting](https://openrouter.ai/docs/cookbook/administration/usage-accounting). Its estimate assumes a bounded synthetic prompt. It does not prove a provider-enforced per-request total.

**Offline reconciliation, December 13, 2026.** The route tests, removed in #260, distinguish the key limit from spendable account credit. Both must cover the estimate. Require independent confirmation that connected provider keys are excluded. A cancellation before dispatch leaves the attempt unsent. Once dispatched, a timeout, cancellation, lost receipt, expired session or billing mismatch leaves the cost unconfirmed. No second request is made.

The synthetic receipt must match the [generation record](https://openrouter.ai/docs/api/api-reference/generations/get-generation) on generation ID, provider, model, token counts, finish status, billing source and total cost. Separately bind the actual endpoint to the reviewed account revision. A provider name alone cannot prove the region or service tier. This is in-memory fixture accounting only. The live gate still requires trusted evidence and durable reconciliation.

**Live routing remains disabled.** A [zero-retention request can admit safety retention](https://openrouter.ai/docs/guides/features/zdr) under the account’s settings. The fixture requires separate, current evidence for strict retention and billing solely against personal OpenRouter credits. There is no production issuer for that evidence or live completion transport. An ordinary sign-in and a successful API key inspection do not establish either condition. Verify the actual upstream endpoint and the final charge independently before qualifying any route. The server-side provider for tool-free tasks ([#172](provider-plugins.md#openrouter-in-process-provider)) enforces the named endpoint, the price check and reconciliation with the generation record, and runs on the study routes only when the operator lists it ([#191](implementation.md#reader-accounts-on-the-study-routes)). It stays off by default.

**Live free route, December 13, 2026.** The free route lab, removed in #260, ran `meta/muse-ember-1.1:free` through the `meta` endpoint only, with a kept USD 0.01 key. It sent only the fixed fictional sentence. The [recorded checks](qualification.md#openrouter-free-route) cover:

- price and account privacy policy checked before dispatch;
- one non-streamed Explain whose response matched its generation record at cost USD 0;
- a stream disconnected at its first event, which stopped after 9 tokens at cost USD 0, though the record kept `cancelled: false`.

Connected-key behavior is visible only after a request. The free endpoint may log prompts or train on them.

**Readers through OpenCode, December 14, 2026 ([#157](https://github.com/StevenBuglione/wordperch/issues/157)).** The owner decided that readers' OpenRouter keys run only through OpenCode, for every task. Two modes follow from that decision ([how it runs](implementation.md#openrouter-through-opencode)):

- **Free models only, the default.** A free endpoint may carry a reader's book text only after that reader accepts this disclosure: "OpenRouter's free models may keep and use the text you send, including book passages. Turn off Free models only to use zero-retention models, billed to your own key." The acceptance is kept with the reader and its time, and asked again when the wording changes. A busy free model is never replaced by a paid one.
- **Off, by the reader's choice.** Zero-retention endpoints only (`data_collection: deny`, `zdr: true`), billed to the reader's own key within their limits. This mode is never automatic and never a fallback.

In both modes a task sends only what it needs. The server enforces the price, the retention and the acceptance. The disclosure sheet, the switch and their wording are Settings' ([#207](https://github.com/StevenBuglione/wordperch/issues/207)).

The owner placed OpenCode 2.5.1's release archive, `opencode-linux-x64.tar.gz`, on the workstation with their approval. Its SHA-256 matches the pin in `OpenCodeRelease`. It holds one entry, `opencode`. `gh attestation verify --repo anomalyco/opencode` passes, signed by `anomalyco/opencode/.github/workflows/release.yml` from the `dev` branch ref.

**Pass when** the synthetic run shows the actual provider and payer, route unavailability cannot trigger a replacement, denied or expired authorization leaves no key, and key removal, exhausted credit and privacy incompatibility block dispatch.

## Additional adapters

Evaluate these after the common execution path is proven. Each entry is a separate decision. The provider's supported login method and permission to offer the intended reading workload must both be clear.

| Order and path | Implementation and decision to resolve | Required proof before enabling |
| --- | --- | --- |
| 1 · Anthropic API | Use the official [Messages API](https://platform.claude.com/docs/en/api/messages) or an approved cloud integration with the correct billing agreement. Support a personal credential on a trusted runtime where permitted. Keep service credentials separate. | Verify model access, structured drafts, limits, cancellation and billing. Do not offer a Claude.ai OAuth button for this API. |
| 2 · LM Studio | Inspect the [native catalog](https://lmstudio.ai/docs/developer/rest/list) on an explicitly approved host. Verify the active model, context and license, network isolation and actual inference destination. | A model identifier alone cannot qualify local privacy. Prove no forwarding, external tools or implicit model downloads. |
| 3 · OpenAI API | Evaluate a separate developer-funded integration using the [Responses API](https://developers.openai.com/api/docs/guides/text) under the [applicable agreement](https://openai.com/policies/services-agreement/). Keep the API billing account visibly distinct. | Use properly provisioned credentials in the approved environment. No consumer session reuse, client-embedded shared key or automatic plan-to-API switch. |
| 4 · Codex | Reuse [the prior CLI probe](https://github.com/StevenBuglione/wordperch/blob/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/v2.0/WP-06-PROVIDERS.md) as evidence about process behavior. Evaluate [official non-interactive mode](https://developers.openai.com/codex/noninteractive/) and the [documented app-server integration](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server) separately. Prefer direct ChatGPT authorization for simple reading. | Confirm the exact auth method, host, task and automation permission. Keep the CLI disabled for personal multi-reader use unless individually qualified. No reliance on a developer's ambient login. |
| 5 · Claude Code | [Each reader's own plan, hosted per reader](#claude-subscription). The household server runs Anthropic's unmodified Claude binary with a separate profile for each reader, signed in through Claude's own `claude auth login`, with every tool off. **Open Claude** stays available as an external link. | One text Explain for the reader who signed in, from any of their devices. No pooling, borrowing or fallback between readers. Keep Console and linked billing separate. |
| 6 · GitHub Copilot | Evaluate the official [SDK and GitHub OAuth setup](https://docs.github.com/en/copilot/how-tos/copilot-sdk/setup/github-oauth) with a per-reader client. Do not request repository access for reading tasks. | Verify permitted non-coding use, minimum scopes, subscription, tenant policy, secret handling and logout for the proposed deployment. |
| 7 · Gemini | Hold direct consumer integration pending review of [Google's API terms](https://aistudio.google.com/docs/terms), especially purpose, likely audience under 18, regional availability and paid-service requirements. | Establish a supported route for the exact audience. Never assume an API key, a consumer Google login or an aggregator resolves these questions. |
| 8 · Other agents and endpoints | [Antigravity is eligible per reader](#antigravity) through #156. OpenCode is the additional harness for API keys, OpenRouter and subscriptions without a dedicated harness ([#157](https://github.com/StevenBuglione/wordperch/issues/157)); see its [sandbox trial](provider-lab.md#opencode-sandbox-trial--december-13-2026). Evaluate Pi, other agents using the [Agent Client Protocol](https://agentclientprotocol.com/protocol/v1/initialization), and compatible HTTP endpoints individually. A third-party adapter must have an authorized underlying access method. | Verify publisher, license, package integrity, supported authentication, actual provider, scopes and retention. Operator-approved hosts only. Avoid arbitrary local command or URL fields. Defer any path that depends on unofficial login emulation. |

### Claude subscription

**Decision · December 13, 2026 · AI-12 · [#69](https://github.com/StevenBuglione/wordperch/issues/69), revisiting [#18](https://github.com/StevenBuglione/wordperch/issues/18).** Each reader may connect **their own Claude plan**. The household server hosts **Anthropic's unmodified Claude binary** with a **separate Claude profile for each reader**. A reader signs in only through **Claude's own `claude auth login`**. After that, that reader's Explain requests from their web reader, phone, tablet, desktop or TV run in their own profile and nowhere else. No reader, administrator or household default can use another reader's connection. There is no pooling, borrowing or fallback. The route is off unless the operator enables it ([#155](https://github.com/StevenBuglione/wordperch/issues/155)). **Open Claude** stays available as an external link that sends no prompt or content.

**What changed since #18.** The earlier record read Anthropic's rules as reserving subscription sign-in for Anthropic's own products. It treated any subprocess as routing reader requests through those credentials. [Anthropic's legal and compliance page](https://code.claude.com/docs/en/legal-and-compliance) (no date shown, read December 13, 2026) still says, under *Authentication and credential use*:

> “Anthropic does not permit third-party developers to offer Claude.ai login into their own applications, or to route requests through Free, Pro, Max, or Ultra plan credentials on behalf of their users.”
>
> “Moreover, developers may not collect, store, or intermediate Claude.ai credentials or session tokens — sign-in to a Claude account must complete through Anthropic's own flow.”

The same section then says the restriction does not

> “prevent an end user from signing in to the unmodified Claude Code binary with their own Claude subscription, including where a platform hosts Claude Code as described under *Can customers offer Claude Code in their products?* above.”

That question, on the same page, opens with:

> “Unless we've mutually agreed otherwise, preinstalling or running Claude Code in your products or services (e.g. in hosted sandboxes or other agent infrastructure) requires agreeing to our Commercial Terms of Service and complying with the conditions below”

Its conditions:

- “The Claude Code binary must not be modified”. Customers may not “remove, disable, or restrict any authentication method built into it”.
- Customers “may not pay for, resell, or intermediate Claude usage on their end users' behalf”. “Each end user must authenticate with their own” credentials.
- The Claude Code or Anthropic names may not be part of a product or feature name.

Separately, the [Agent SDK overview](https://code.claude.com/docs/en/agent-sdk/overview) says that, “unless previously approved,” third parties may not offer claude.ai login “including agents built on the Claude Agent SDK”. WordPerch therefore drives the `claude` binary itself and never uses the Agent SDK with a subscription.

[T3 Code](https://t3.codes/docs/providers-claude) drives the user's own Claude installation, installs it with Anthropic's installer when missing and starts Claude's own sign-in. Its [FAQ](https://t3.codes/docs/faq) says it “stays within the TOS of Claude Code”. That is T3's claim, not Anthropic's, and it is not evidence for WordPerch.

**WordPerch's reading.** Each WordPerch reader connects their own providers. A household server hosting Claude for a reader is a platform hosting Claude Code where *that end user* signs in to the unmodified binary with *their own* subscription. That is the case the carve-out names. WordPerch adds no login of its own, pays for nothing, resells nothing and never lets one reader's plan serve another reader. Each reader's usage is billed to that reader's own plan.

**Uncertainty.** The page does not name this case, and Anthropic has not reviewed this reading. Each point below could disable the route. Ask Anthropic before any distribution beyond the owner's household.

1. **Commercial Terms.** Running Claude Code “in your products or services (e.g. in hosted sandboxes …)” requires the Commercial Terms. A free, self-hosted, open-source household server may still count. Whoever operates the server would be the party accepting them. WordPerch cannot accept them for an operator. The operator enables the route only after reviewing this.
2. **Relaying the one-time code.** Claude prints its own `https://claude.ai/oauth/authorize` address and then waits for the code that Claude's page shows. When the binary runs on a server, the reader's device must deliver that code to it. WordPerch passes it once, unmodified, to that reader's own login process on standard input. WordPerch never stores, logs, parses or returns it, and never sees the tokens Claude obtains. This resembles the terminal a hosting platform gives its users, but the code still passes through WordPerch's server. Anthropic could read that as *intermediating* a credential, which the second quoted sentence forbids. Sign-in still completes through Anthropic's own flow on claude.ai.
3. **Refused sign-in methods.** WordPerch refuses API-key, Console and cloud-provider sign-ins for this route, because only plan sign-in is reviewed. Nothing is removed from the binary, but Anthropic could read the refusal as *restricting* a built-in authentication method.
4. **Ordinary use.** A server process with tools, settings, memory and skills off, answering one structured request, may not be the “ordinary use” the page has in mind for subscription sign-in.
5. **Operator trust.** On Linux, Claude keeps its sign-in in a file inside the reader's profile (`.credentials.json`, mode `0600`), owned by the server's account. WordPerch never opens it. Anyone who controls the server account or its backups could still read it. Each reader trusts the household operator with their Claude sign-in, as they would with any program on someone else's computer. Keep Claude profiles out of shared backups and exports.

**Managed containers ([#154](https://github.com/StevenBuglione/wordperch/issues/154)).** The owner decided on December 13, 2026 that agent programs will run in WordPerch-managed containers on the server. Since [#307](https://github.com/StevenBuglione/wordperch/issues/307) those are always Podman containers. The server builds each image from a [recipe](../platform/agent-recipes.md): Anthropic's download address and published checksum. Each reader gets one volume per provider for that program's own sign-in files. #154 asks whether this satisfies the condition on “preinstalling or running Claude Code in your products or services”. WordPerch's reading, which Anthropic has not reviewed:

- **Preinstalling.** It does not apply to what WordPerch ships. The recipe contains no Anthropic code. The operator's own machine downloads the binary from Anthropic, or the operator supplies it, when the image is built there. WordPerch never redistributes a Claude binary or image. A published image with Claude inside would be preinstalling, and it stays out of scope.
- **Unmodified binary.** Copying the binary into an image layer does not change it. The image build and every start must check that the file still matches Anthropic's published digest, as `ClaudeInstall` ([`claude/image.rs`](../../../crates/providers/src/claude/image.rs)) does today. The base image must match a platform Anthropic publishes, such as glibc or musl x64 or arm64, so nothing has to be patched to run. Turning off the auto-updater with Anthropic's own `DISABLE_AUTOUPDATER` setting and using a read-only root filesystem leave the binary unchanged. Updates come from rebuilding the image.
- **Running.** Building the image locally does not settle this part. A container on the household server still runs Claude Code as part of a service for readers, exactly as a host process does. Point 1 above is unchanged: whoever operates the server may still need the Commercial Terms, or an agreement with Anthropic (“unless we've mutually agreed otherwise”). The container changes where Claude runs, not who runs it.
- **Authentication methods.** The egress allowlist must keep every host that Claude's own plan sign-in uses reachable. Blocking Console, Bedrock, Vertex or Foundry endpoints adds to point 3 above. Anthropic could read it as restricting a built-in method, so record that allowlist in the recipe and in this record.

So building on the owner's server satisfies the unmodified-binary and no-redistribution conditions. It does not resolve the Commercial Terms question for hosted use. Ask Anthropic before any distribution beyond the owner's household.

| Field | Record |
| --- | --- |
| Distribution | The household server, off by default. The HTTP routes, Settings rows and QR screen are [#155](https://github.com/StevenBuglione/wordperch/issues/155), under the any-device sign-in work in [#101](https://github.com/StevenBuglione/wordperch/issues/101). Today the flow runs in [`providers/claude.rs`](../../../crates/providers/src/claude.rs). |
| Binary | One seam, in [`claude/image.rs`](../../../crates/providers/src/claude/image.rs), holds a managed install path for the planned harness manager and an optional existing install the reader or operator chooses. The resolved file's SHA-256 must equal Anthropic's published digest for a qualified version (`2.1.337`, from `downloads.claude.ai/claude-code-releases/2.1.337/manifest.json`). A refused choice never falls back silently. Package builds get a plain reason. The nixpkgs `claude` wrapper reads “a launcher script that wraps Claude”. Its patched binary, whose ELF loader Nix rewrote, reads “changed after Anthropic published it”. A new version requires requalification. WordPerch never redistributes the binary. |
| Runtime | **Always a sandbox.** The owner's rule, December 14, 2026: any AI agent process runs in a sandbox. Since [#175](https://github.com/StevenBuglione/wordperch/issues/175), Claude runs only through WordPerch's [agent runtime](../platform/agent-runtime.md#claude-on-the-runtime). [`claude/containers.rs`](../../../crates/providers/src/claude/containers.rs) is the only way to start Claude. Each run is a new container on rootless Podman, started through the engine's API. It runs as user `1000` with a read-only root filesystem, every capability dropped, `no-new-privileges`, process and memory limits, tmpfs for `/tmp` and `/work`, and no host folder. Only the reader's own volume is mounted, at `/profile`. Its only network is Claude's internal one, and the only way out is the egress proxy container, which admits only Anthropic's domains on port 443 and logs each destination. The engine's inspection must confirm every setting, or the container is removed unstarted. A rootful engine is refused. These are always refused before anything starts: a non-container program, an image name instead of a local image ID, and an image whose label does not match the verified binary's digest. `ClaudeRun` has no public constructor, so nothing else can start a Claude process. The server keeps one volume per reader. The image is built locally from scratch: the verified binary, the glibc loader and libraries, the trust store and a user entry. It is never pulled. |
| Sign-in | Only `claude auth login --claudeai`, started on the server for one reader. The reader's device opens Claude's own address (checked: `https`, host `claude.ai`, path `/oauth/authorize`) and sends back the code Claude shows. Claude 2.1.337 prints a short address with one opaque parameter, and exchanges the code at `platform.claude.com`. The code must be one line of 8–2048 printable ASCII characters with no spaces, such as `code#state`. Surrounding whitespace and bracketed-paste markers are removed. A paste in any other shape never reaches Claude and keeps the flow open, so the reader can paste again. A valid code goes once to that reader's process, and the flow is single use and expires after 10 minutes. A failed sign-in keeps a reason for the operator: the exit code, a timeout, or Claude's last lines with escape codes, addresses and every run of 16 or more token-like characters removed. `claude auth status --json` is read in memory for `loggedIn`, `authMethod` and `apiProvider` only. Only `claude.ai` with `firstParty` qualifies. An API key, Console, Bedrock, Vertex or Foundry sign-in is refused, with no fallback. |
| Whose plan pays | Before an answer, `claude auth status` must name the reader's own plan. A result that did is kept in memory for five minutes from the start of the check, for that reader, program and plugin only, so the next questions start sooner. Signing out, a sign-in that starts or ends, any error from Claude, an update of the program or the plugin and a restart of the server all drop it, and a check that began before such a change is never kept. Only “this plan” is kept: signed out or another account is asked again each time, and Settings always looks afresh ([`claude/checks.rs`](../../../crates/providers/src/claude/checks.rs)). When an answer that began on a kept result fails, one new look finds out whether the sign-in was the reason, and the question isn't sent again. |
| Devices | Any reader device may open Claude's page and pass the code, except the TV. The TV shows a single-use QR reference (5 minutes) bound to the reader, carrying no token, code or personal data. Only the same reader's other device can redeem it, once. Once connected, the TV uses the connection like the reader's other devices. |
| Profiles | One `0700` directory per reader under the server's state, named by a digest so no reader identifier becomes a path, with `CLAUDE_CONFIG_DIR` set to it. WordPerch never opens its files, and never uses the host's `~/.claude` or home directory. **Disconnect** runs `claude auth logout` in that reader's profile and deletes the profile only after Claude reports signed out. Otherwise it keeps the profile and tells the reader to sign out at claude.ai. |
| Isolation | Inside the [sandbox](#claude-subscription) each container gets fixed variables only: the profile at `/profile`, tmpfs `HOME` and `TMPDIR`, an empty `PATH`, the proxy, `DISABLE_AUTOUPDATER` and `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC`. Nothing is inherited: no API key, token, endpoint or browser. The image has no shell or other program, so a hook or tool has nothing to run. Each run starts in an empty `/work`. Flags for 2.1.337: `--tools ""`, `--strict-mcp-config` with an empty `--mcp-config`, `--setting-sources ""`, `--settings {"disableAllHooks":true}`, `--safe-mode`, `--disable-slash-commands`, `--no-session-persistence`, `--no-chrome`, `--permission-mode dontAsk`, `--permission-prompts none` and WordPerch's fixed system prompt. `--bare` is not used because it disables subscription sign-in. The answer is refused unless the session reported only the `StructuredOutput` tool, no MCP server, skill or command, only Anthropic's built-in plugins, no API key, the qualified version, the sandbox's `/work` folder and the selected model family. Any other tool call, hook frame or permission denial is refused. The [canary check](qualification.md#claude-per-reader-explain) plants files and instructions where Claude could look. |
| Request | One approved passage, sent on standard input and never on the command line. Structured output (`meaning`, `evidence`) is validated against the passage with the ChatGPT route's checks. One request per reader at a time, a 90-second deadline, and **Cancel** stops the whole process tree. |
| Payer and usage | Each reader's own Claude plan limits. WordPerch and the household pay nothing and never fall back to Console, an API key, OpenRouter, ChatGPT or a household model. |
| Copy | “Explain with Claude”, “Uses your Claude plan”, “Sign in to Claude”, “Sign out of Claude”. Never “Claude Code” or Anthropic as WordPerch's feature name. |
| Evidence | [`providers_claude.rs`](../../../crates/server/tests/intelligence_providers_claude.rs) and the [provider contract](../../../crates/server/tests/contract/claude.rs) with a stand-in engine and binary. The sandboxed live run of December 14, 2026 is in [qualification](qualification.md#claude-per-reader-explain). |

* Console billing still uses a [separate account balance](https://support.claude.com/en/articles/9876003-why-is-claude-api-usage-billed-separately-from-my-paid-claude-plan), and [linked billing](https://support.claude.com/en/articles/18467148-use-your-claude-platform-account-in-a-third-party-app) still links a Console organization. Never select either automatically.
* The pieces are shaped to become a provider plugin under [#96](https://github.com/StevenBuglione/wordperch/issues/96). `ClaudeRoute` declares the typed task (Explain), the structured output (`meaning`, plus `evidence` quoted from the passage), and the cost, data-handling, licensing and sign-in text consent screens must show. The plugin framework, the shared sign-in and QR screens, and the harness manager belong to #96, [#101](https://github.com/StevenBuglione/wordperch/issues/101) and [#154](https://github.com/StevenBuglione/wordperch/issues/154).
* Claude in the catalog grants nothing on its own. The route is the household's Claude path, text Explain only, through a reader connection that serves only its owner ([`providers/routes.rs`](../../../crates/providers/src/routes.rs)). The server's Claude and account tests reject another reader, another grant, another task and a TV sign-in.

**Recheck** on any change to Anthropic's legal page, the Agent SDK note, Claude's sign-in flow or the binary version, and before any installer, store or commercial hosting. Every [common rule](#common-rules) still applies.

### Ready before the first question

When a chat comes on screen, the app names its chosen account with `POST /api/v2/me/ai/ready`, at most once a minute for the same account. The server then does what doesn't depend on the question. The reply is always 204 and says nothing about the account.

| Account | What is made ready | What isn't |
| --- | --- | --- |
| Claude | The bridge to WordPerch's tools, and [whose plan pays](#claude-subscription) if no kept result says so. This early check runs in a container without a network, so it can't contact Anthropic. It ends after 3 seconds. | An answer's container, a question |
| ChatGPT | The bridge and the empty home that [a call also uses](../platform/voice-agents.md#ready-before-the-call). It goes after two minutes. | The sign-in in that home, the program, a question |
| OpenRouter, Antigravity | Nothing | |

- **No request by itself.** Nothing is sent to a provider and none of the reader's allowance is used.
- **One for each reader.** A second screen, or asking again, never starts a second one.
- **A question never waits for Claude's check.** If it comes while the check still runs, the check's result is dropped and the question makes its own, as it does without a check. The real check took [0.7 to 2 seconds](implementation.md#claudes-check-without-a-network), which is too long to wait for.
- **Only for a reader who could ask now.** Nothing starts if the reader hasn't agreed, isn't allowed to use the account, is signed out as far as WordPerch knows, or is already getting an answer. A paired TV can't ask for it.
- **A failure changes nothing.** The early check never says "signed out" to the reader. The question then does its own check.

### Antigravity

**December 13, 2026 · AI-12 · [#70](https://github.com/StevenBuglione/wordperch/issues/70).** **Eligible: each adult reader's own Google account, Explain first, hosted per reader on the server.** This is an owner decision with disclosure. Google's retention terms and the CLI's local-only sign-out don't block the route. Instead, the reader must see and acknowledge them. [#320](https://github.com/StevenBuglione/wordperch/issues/320) builds the route as the [Antigravity plugin](#antigravity-plugin), and widens it from Explain to chat and the other reading tasks. It is off until a server's owner installs the plugin, approves it and accepts Google's terms. **It is built, not qualified:** see [what is and isn't qualified](qualification.md#antigravity-plugin). This decision replaces the deferral recorded under [#19](https://github.com/StevenBuglione/wordperch/issues/19). The owner authorized one sign-in with their personal Google account and synthetic requests for the evidence. The [lab record](provider-lab.md#antigravity-reassessment--december-13-2026) has the commands and observations.

| Requirement | Evidence · CLI 1.5.21 over ACP, personal account, Linux workstation | Outcome |
| --- | --- | --- |
| Isolation | Bubblewrap with no host network and a host relay for HTTPS to Google domains only. A probe in the same sandbox found none of the planted canaries, home, repository, Codex profile, household install, desktop sockets or other processes. Deny rules failed four of five tool calls. A fifth, a read outside the workspace, still reached the client as a permission request, which the client refused. | Passes with the hard requirements below. Permission rules alone are not enough. |
| Payer and overages | A personal paid plan with 0 AI credits, `useG1Credits` off and no Cloud project or Gemini API key. Two synthetic turns used about 2% of the weekly Gemini allowance. That allowance is shared with the account's other Antigravity use. | Passes. Quota use is disclosed. |
| Retention | The terms store prompts and responses, allow human review and use them to improve products unless a setting is changed. They state no retention period, and deletion requires contacting Google. `--disable-telemetry` stopped the telemetry endpoint over ACP. Print mode still contacted it. | Disclosed and acknowledged before use. |
| Revocation | ACP `logout` removed the local credential, and the profile then required a new browser sign-in. A transient pre-logout copy, used only by the official CLI and then deleted, still received quota. Logout made no request to Google's OAuth endpoint. On 1.5.21, sign-out was local only. CLI 1.5.28 and later add `agy login` and `agy logout` subcommands, documented as clearing saved credentials. Whether they revoke the grant at Google is untested. Full revocation happens in [Google Account connections](https://myaccount.google.com/connections). | Disclosed. On 1.5.21, sign-out was local only. Requalify on the version #156 ships. |
| Live Explain | One synthetic passage through Gemini 4 Neon returned a correct sentence with no tool activity. | Passes. |

The owner chose to keep the Antigravity connection in their Google Account after the test.

**Hard requirements.** A build missing any of these keeps the route off. The CLI runs in a WordPerch-managed Podman container on the server ([#154](https://github.com/StevenBuglione/wordperch/issues/154)). The container replaces the lab's Bubblewrap sandbox and relay. It must pass the same probe, canary and tool-refusal checks before each image goes live.

* **Unmodified official CLI.** The server builds the image from Google's own download, verified against Google's published checksum, and never redistributes it. No credential extraction: WordPerch never reads, copies or moves the CLI's stored sign-in. The lab used the digest-pinned Nix package. A repackaged build may count as modified under the [Google Terms of Service](https://policies.google.com/terms).
* **ACP only**, never print mode.
* **Container sandbox.** Non-root, read-only root filesystem, all capabilities dropped, `no-new-privileges`, default seccomp and resource limits. The only writable paths are an empty tmpfs workspace and that reader's own Antigravity volume. No host mounts, no engine socket and no other reader's volume. At most one live container per reader.
* **Google-only egress.** The container sits on an internal network with no route out. WordPerch's egress proxy allows HTTPS only to the Google hosts in the recipe and logs only destination hostnames.
* **Tools refused, except WordPerch's own.** #320 allows exactly WordPerch's read-only tools for the turn. The client refuses every other tool call and every permission request, and either one ends the request unpublished. The container is the second layer, not the only one.
* **Settings.** Telemetry off (`--disable-telemetry`), `--include-default-customizations=false`, `useG1Credits: false` and deny rules for every tool family.
* **Sign-in.** Use only the CLI's own flow, without inbound connections, `agy login --no-browser` (CLI 1.5.28 or later, not yet tried with an account). WordPerch relays only the one-time code to that reader's container.

**Disclosure.** Show this before connecting, on the connect sheet. The server requires an explicit acknowledgement, records it for the reader and asks again when the text changes ([how](../platform/harness-contract.md#agreements)). The wording is in the plugin's manifest.

> * Google stores your prompts and the answers. People at Google may review them, and Google states no retention period. To delete them, contact Google.
> * Signing out in WordPerch removes only the sign-in on your server. To revoke access fully, remove Antigravity at [Google Account → Connections](https://myaccount.google.com/connections).
> * Requests use your Antigravity (Gemini) quota, which you share with your own Antigravity use. One Explain used about 1% of a weekly allowance in testing.
> * WordPerch sends your conversation, the passages it needs and what WordPerch's own tools look up in your books. It never sends a whole book.

**Terms.** Google's [terms, section 6](https://antigravity.google/terms/) expressly permit running the unmodified harness through its supported interfaces. They include a third-party interface over ACP, calling it from another harness and headless use. They prohibit using its credentials outside the official runtime, modifying or bypassing the runtime, using it as a "raw model proxy for an external agent loop or inference backend", and sharing or pooling entitlements across users. A per-reader server route fits the permitted pattern: each reader's own account and profile, their own requests, no pooling and the official runtime intact. The terms say nothing about where the CLI runs. They also don't define "raw model proxy". Fixed, single-turn Explain prompts with every tool refused could be read either way. Antigravity is also unavailable under 18. **This question remains unclear.** The first implementation is therefore limited to what is clearly allowed: reader-initiated, interactive Explain on the reader's own account through ACP, adults only, with a new session in that reader's profile for each request. It excludes scheduled or background jobs, batch fan-out, other tasks, system-prompt replacement, custom models and any exposed endpoint. Widen it only after Google clarifies the term, for example through its [Antigravity forum](https://discuss.ai.google.dev/c/antigravity/64).

#320 asks for more than that first limit: chat, WordPerch's tools and every task a reader starts. Google hasn't clarified the term, so the wider use rests on the owner's request alone. Chapter summaries, the only task WordPerch starts by itself, are not offered. Sessions stay single-turn, WordPerch's instructions go in the prompt and never replace the system prompt, and no endpoint is exposed.

#### Antigravity plugin

[`wordperch-plugins/plugins/wordperch-antigravity`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-antigravity) holds everything WordPerch knows about the program. The server has no Antigravity code, so there is no signed recipe in `crates/agents/recipes`: the pinned download is in the plugin's [`supply`](../platform/harness-contract.md).

| Part | Choice |
| --- | --- |
| Program | Antigravity CLI 1.5.29 for x86-64 and ARM, from Google's own address with the SHA-512 in Google's [release manifest](https://storage.googleapis.com/antigravity-public/antigravity-cli/1.5.29/manifest.json). Google publishes no SHA-256. |
| Libraries | Seven files from Debian's `libc6` package, pinned by SHA-256. |
| Start | `agy acp --disable-telemetry --include-default-customizations=false --sandbox` for an answer or a model list. `agy login --no-browser`, `agy login --status` and `agy logout` for the account. |
| Settings | Written before every start: `toolPermission` strict, `useG1Credits` off, only `mcp(wordperch/*)` allowed, and deny rules for files, web, commands and unsandboxed work. |
| Tools | WordPerch asks for its tools to be loaded at once: `eagerMcpServers` in ACP's `session/new` for typed chat, and `eager` per tool in `mcp_config.json` for voice. A plain file stands where the program would write tool schemas, because Google documents that tools then load at once too. A tool still reached late, through the program's own `call_mcp_tool`, counts as WordPerch's only if the call names our server and a tool we offered. See [how a tool call is checked](#how-antigravitys-tool-calls-are-checked). |
| Model | Set through ACP and confirmed before the prompt. A session in any mode but `default` is refused. |
| Hosts | `daily-cloudcode-pa`, `aicode`, `oauth2` and `www`, all on `googleapis.com`. The telemetry host is left out. |
| Voice | Off, and [only for the server's owner](#antigravitys-live-voice). |

##### How Antigravity's tool calls are checked

Over ACP the program names each call in `name`, with its input in `rawInput`. Its `title` is display text that a command can imitate, so WordPerch never reads it.

- The program asks before it runs each of WordPerch's tools. WordPerch allows that one call, once, and only if it names a tool offered for this answer. The server checks the same thing again before the reply leaves, through [`$allowance`](../platform/harness-contract.md#allowing-one-of-wordperchs-tools).
- Every other tool is denied when the program asks. The answer goes on without it.
- A tool that isn't WordPerch's and completed anyway ends the answer. The program runs a few of its own without asking, such as `search_web`.
- The log and the diagnostics name the tool only if it is in the fixed list of the program's own tools. Anything else is `other`.
- The reader is told that the model tried something WordPerch doesn't allow, and can ask again.

Tools that load up front share a limit, and the program drops what doesn't fit without saying so. Others measured about 58 KB in 1.5.25, and 16 KB in 1.5.12. A chat's tools take about 13 KB, and the picture tools a spoken conversation adds take 11 KB. Two tests keep them under 14 KB and 12 KB.

CLI 1.5.29 ignores the permission rules in `settings.json` over ACP; [1.5.30 fixes that](https://antigravity.google/changelog). Until the pinned program is updated, the answer to each request and the container are what keep its own tools out of a typed chat.

These forms come from public recordings of CLI 1.5.27 and 1.6.1, replayed with made-up words in `crates/plugins/tests/antigravity_forms.rs`. Plugin 1.1.1 ended every one of those answers and 1.1.2 completes them. They haven't been recorded from 1.5.29 on a WordPerch server.

#### Antigravity's live voice

On December 22, 2026 the owner decided that WordPerch may start Antigravity's voice by typing its command into the program's own terminal, for the owner's account only. That day the owner signed in to the real program with `agy login --no-browser`, which worked. Voice didn't start, because the program first showed two pages that WordPerch didn't know. It now answers both. Real calls followed on December 24. They showed [what the reader saw, how long answers took and which questions weren't heard](#antigravity-in-real-calls).

**What Google offers.** Checked with CLI 1.5.29, in Bubblewrap with no network and no account, and against Google's documentation and release notes up to 1.6.2.

* `/voice live` exists only inside the program's own terminal screen, with the microphone and speaker of the machine it runs on. Google documents it as unavailable in print mode, in remote sessions and with an API key.
* `agy acp` and Google's SDK have no live audio. ACP takes a recorded question as an attachment and answers in text.
* `agy mic-serve` lends one computer's microphone to a terminal on another. It carries no replies and still needs that terminal.

**How WordPerch does it.** The unmodified program runs in the reader's container under a small [helper](../../../tools/dev/opencode/terminal), which gives it a terminal and a sound device. The helper stands on the program's `PATH` as `parec` and `paplay`, the standard Linux sound tools the program starts by itself. The program talks to Google itself, with its own sign-in. WordPerch never reads that sign-in or calls Google's voice service. The server and the helper hold no Antigravity code: the command, the program's words, the file names and the version are in the plugin's [`terminal`](../platform/harness-contract.md#a-program-that-talks-only-in-its-terminal) section.

**Choosing the voice.** Google names nine voices: Fola, Arlo, Cleo, Finn, Gero, Lora, Neno, Olin and Tari. Fola is the default and the only one [Google describes](https://antigravity.google/docs/voice-mode/). WordPerch writes the picked one as `voice.voice` in the program's settings file before each conversation, the key in Google's [documentation](https://antigravity.google/docs/settings/) and [settings schema](https://antigravity.google/schemas/v1/settings.json). Without a pick that is Fola. Changing the voice in a call reopens the call with the same conversation, as it does for ChatGPT. The program can't read a sample aloud, so its voices have no play button. That the pinned version speaks in the picked voice is unproven until the owner makes a call.

**Who may use it.** The server enforces this, not the screen.

* It is off by default and separate from Antigravity chat. Once the owner has connected Antigravity, **Settings › AI & voice › Voice** and the **Voice** page of a call list it as off, with **Turn on**. That shows the four points from the manifest and asks for agreement. If the owner's administrator session has ended, the phone asks for Face ID or the password, as **Your server** does. Then the voice choices open. The switch under **AI programs and services › Live voice** does the same and is where it's turned off. The first says that their voice goes to Google and that the words are saved in their chat. That is the only agreement: picking Antigravity afterwards in **Settings › AI & voice › Voice** selects it at once, with no second question.
* The reader account that turned it on is the only one that can talk. Every other reader and administrator is refused, and isn't shown it. While it's off, it's listed only for an administrator whose own Antigravity account is connected. Turning it off, or signing out, ends a conversation that is running.
* WordPerch has no stronger record of who owns the server than its administrator sessions. The first administrator to turn it on therefore holds it until it's turned off. If the ChatGPT operator is set, only that reader can turn it on.
* One account has one conversation at a time, and chat waits until it ends.

**Google's first pages.** A new profile shows a color page and then "Terms of Service & Data Use". Neither can be skipped with a documented setting: Google's [settings schema](https://antigravity.google/schemas/v1/settings.json) says `enableTelemetry` is no longer read, because the choice is saved with the Google account.

* WordPerch keeps the program's default color.
* The second page has "help improve Antigravity" **ticked** in advance. WordPerch asks the owner in the app instead, with the switch off, and links to Google's terms and privacy policy. It then makes the page match that answer. See [how it checks the page](../platform/harness-contract.md#a-question-the-vendor-asks).
* The choice applies everywhere the owner uses Antigravity, and the app says so beside the switch. If the page doesn't appear, the account already has an answer, and the app says it's managed in their Google Antigravity settings.
* Both pages were recorded on December 24, 2026 from the real 1.5.29 in a sandbox, with no network and an invented sign-in. An empty box is `[ ]`. A selected button loses its brackets, turns to reverse colors and gets a `>` in front. After **Done** the program goes straight to its prompt and reports `idle`. A second start shows neither page.
* Live mode also depends on settings Google sends after the sign-in. Without a network the program always answers "Live mode isn't available in this session." In the real calls on December 24, 2026 they had arrived when WordPerch typed the command, three seconds after the program was ready. If they come later, the server [starts the program once more](../platform/harness-contract.md#the-contract). Only a stand-in has shown that second start.
* Without a network the program couldn't pass the choice on to Google, and still didn't ask again. Whether Google's side has the choice after a call that ends early is unproven.
* Google documents no separate voice consent for the CLI. If one appears, it's an unknown screen and voice stops there.

**Where this goes beyond the interfaces Google's terms name.** The terms permit "supported interfaces" and name ACP, headless mode, MCP servers, rules and hooks as examples. They don't mention any of these except the hooks:

| What WordPerch does | Why it's needed |
| --- | --- |
| Types `/voice live` into the terminal, and Escape to stop. No other text can be typed. | No other interface starts voice. |
| Answers the color page and the terms page with Enter and arrow keys, as the owner chose in the app | No setting answers them, and nobody can reach the terminal. |
| Reads the terminal's progress signal and three exact phrases from the screen | The documented status line doesn't say whether voice is on. |
| Stands in for `parec` and `paplay`, so the sound comes from the reader's phone | The container has no sound card. |
| Stands in for `sh`, only to answer the documented status line command and WordPerch's three hooks | The container has no shell. |
| Marks the container's empty `/work` folder as trusted in the settings | The program would otherwise ask, and nobody can answer. |
| Reads new lines from the program's own transcript file | It is the only text of the conversation. The status line names the file, but its fields aren't documented. In 1.5.29 it names a folder that doesn't exist, `.gemini/antigravity`, while the file is in `.gemini/antigravity-cli`. The helper looks in both. |
| Reads one line of the program's own log, `cli.log`, before it starts voice | Nothing else says before the first question whether the hooks were loaded. |

These parts use documented interfaces: the settings file, the status line, `AGY_CLI_OSC94`, MCP servers, hooks, permission rules and `GEMINI.md`. In its interactive mode the program has no switch to turn off telemetry for one run, as it has for ACP. The container's egress list leaves out the telemetry host.

**Why nothing is typed once voice is on.** So Antigravity can't speak first, and a [call that starts with a recap](../platform/voice-agents.md#a-conversation-with-a-purpose) waits until the reader says "catch me up".

* The owner's decision covers typing the voice command, and no more. Google's terms don't name typing into the terminal as a supported interface, so WordPerch keeps to the least that starts voice.
* The code allows nothing else. The manifest's `terminal.keys` has `start` and `stop`, the helper can press only those (`press` in [`serve.go`](../../../tools/dev/opencode/terminal/serve.go)), and the plugin ignores text (`only_the_voice_command_is_typed_and_only_once` in [`tests/voice.rs`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-antigravity/src/tests/voice.rs)). A manifest with a terminal can't declare `opens`.
* Whether the program would answer a typed line aloud while voice is on is unproven. Google documents no other way to make the voice begin.

Look again when Google documents typed input during voice, a first line for `/voice live`, or live audio in ACP or its SDK. The plugin could then declare `opens`, and nothing in the app would have to change.

**Tools.** The interactive session gets the same WordPerch address, token, permission rules and book as a chat turn. `read_passage` gives it the passage on the reader's screen, so no book text is typed into the terminal.

**Only WordPerch's tools run.** Typed chat answers each request to use a tool. A talk has nobody to answer, and in `strict` mode the program asks even for a tool that a rule allows. So a talk uses `request-review`, where the rule `mcp(wordperch/*)` is enough, and typed chat stays on `strict`. That mode would let some of the program's own tools run without asking, so the plugin adds three [hooks](https://antigravity.google/docs/hooks/):

| Hook | What the helper does |
| --- | --- |
| Before each request to the model | Proves that hooks run, and logs `tools are guarded` once |
| Before each tool | Allows the 29 WordPerch tools by their full names. Any other name is refused, including one nobody has heard of. The model is told to go on without it. |
| After each tool | If a tool ran that isn't on the list, empties its result and ends the program |

The program goes on with a tool when a hook fails, so WordPerch checks more than the answer:

* The program's log must say that exactly one hook file was loaded in this run. Otherwise WordPerch doesn't press start.
* If the helper can't be reached or takes over 3 seconds, the command that stands in for `sh` says no itself. The program waits 10.
* If the transcript shows a tool call before any hook ran, the program is ended. That tool may already have run.
* The plugin needs plugin API 2.5, so an older server, whose helper doesn't know the hooks, refuses it.
* The rules that deny commands, files and web addresses are unchanged. They hold without a hook.
* A prompt that appears anyway is refused with Escape, up to three times, until it's gone. Then the talk goes on. If it stays, the program is ended.

When WordPerch can't hold the program to its tools, the app says so instead of "The connection dropped".

On December 24, 2026 the real 1.5.29 was tried with these files in a sandbox, with no network, an invented sign-in and an invented model that asked for each tool:

| Tool | Hook | Also held by |
| --- | --- | --- |
| WordPerch's 27 `mcp_wordperch_…` tools | Allowed. `read_passage` ran without a prompt. | Allow rule `mcp(wordperch/*)` |
| `run_command`, in and outside its sandbox | Refused | Deny rules `command(*)`, `unsandboxed(*)` |
| `read_file`, `write_file`, `edit_file` | Refused | The deny rules for files |
| `search_web`, `schedule`, `manage_task`, `update_steps`, `send_message`, `invoke_subagent`, `define_subagent`, `manage_subagents`, `run_workflow`, `swarm`, `ask_question`, `list_resources`, `read_resource` | Refused | Nothing else. Some run without a prompt when the hook is missing. |
| A tool of another MCP server | Refused | It would ask, which is refused |
| `generate_image` | Not offered there, so not tried. Any unlisted name is refused. | Nothing else |

With the hook file missing or broken, voice wasn't started and nothing was sent to the model. The model's requests came from typed questions, because voice needs Google. Whether the same holds in a spoken turn has to be seen in a call: the log then shows `tools are guarded` and `allowed mcp_wordperch_read_passage`.

##### Antigravity in real calls

**What the chat shows.** In live mode the transcript doesn't hold the reader's words alone. For each question handed to the model, 1.5.29 writes its own instructions (with the first one), the conversation so far as `[time] user: "…"` and `[time] talker: "…"` lines, and settings. In a real call on December 24, 2026 plugin 1.1.4 showed all of that to the reader. Since 1.1.5 the plugin takes only the last `user:` line. Text in a wrapper it doesn't know, or with anything left that looks like a tag, isn't shown at all, and the same goes for the program's answers. Small talk that the voice answers by itself isn't in the chat, because the SDK takes one speaker from each line. If the program hands the same question over again before it has answered, it shows once.

**How long an answer takes.** In a real call on plugin 1.1.4 the reader waited about 100 seconds: 41 before the first tool, 13 for writing a picture and 39 for the last reply. WordPerch's own tools took milliseconds. Since 1.1.6:

- **Less thinking.** A conversation starts with `--effort low`. Offline, the real 1.5.29 kept the chosen model and changed only its level, for this run alone. It changed nothing for a model without a low level. Typed chats don't get the flag. The log's `model …` step names the model that really answered.
- **Whole chapters.** 1.5.29 passes on at most 10,240 bytes of a tool result and cuts the middle out of a longer one. All text blocks of one result count together, but several calls in one step each have their own 10,240. The plugin names 10,100 as its limit, which leaves room for the two time lines the program adds. A chapter of 22,700 characters comes in three pieces and two steps: the first piece says where the others start. A recap can't replace it, because it holds only how each chapter opens and ends.
- **Pictures only on request.** The program's voice speaks an answer when the agent's whole turn is over, so words can't come before a picture in the same turn. The agent is told to answer in words at once and to draw only when the reader asks to see something.
- **What it's doing.** The voice says that it will look before the tools run. The SDK took the end of that sentence for the end of the answer, so the app dropped every later step. An answer now ends when the program has written it and finished speaking it, or when it rests without one.

**When a question isn't heard.** In real calls on December 24, 2026 the program took some spoken questions for no turn at all. It has no setting for how long a silence ends a live turn. The only such length in 1.5.29 belongs to dictation. If the reader speaks and nothing comes of it for 8 seconds, the server logs `heard but no turn` and the app says "I didn't catch that. Say it again." The helper also left holes of up to 37 ms in a sentence that arrived unevenly. It now holds 80 ms of sound instead of 40, which left none with pieces up to 80 ms late. That was a real flaw, but nothing shows that it caused the missed turns.

**Stopping never approves anything.** The program's permission prompts start on "Yes", so Enter allows whatever is asked for. On December 24, 2026 the real 1.5.29 was given a prompt for a shell command in a sandbox, with no network and an invented sign-in. Typing `/voice stop` and Enter approved it. Escape cancelled it, and the program then ended when it was told to quit. So the server replaces the plugin's `stop` key with Escape before the helper reads it, and drops every key but `start` that holds Enter. This also protects a program image built before the change. Two tests hold it: `no_key_after_the_start_can_confirm_what_the_program_asks` for the keys, and `TestAStopNeverApprovesAShellCommandTheProgramAsksFor` for a prompt that is open while the call ends.

**What a new version could break.** The command, the two first pages, the three phrases, the status line's field names, the transcript's fields and the sound tools' names. The plugin accepts only the pinned version. If the program doesn't answer within 10 seconds, the conversation ends with a plain message.

**The alternative.** Google's [Live API](https://aistudio.google.com/docs/live-api/capabilities) is a supported interface for the same kind of voice, with the owner's own API key and no terminal. On December 22, 2026 `gemini-live-1` [cost](https://aistudio.google.com/docs/pricing) about $0.005 a minute for sound in and $0.018 for sound out. It has a free tier whose data Google uses to improve its products; the paid tier's isn't. It supports function calling, interruption and transcripts of both sides, over a WebSocket, for up to 15 minutes. It would be a [voice agent plugin](../platform/voice-agents.md) with its own translator, because its messages differ from the realtime format WordPerch already speaks. It doesn't use the Antigravity plan or agent.

**Removal.** Disconnect each reader, then turn off or remove the plugin. That runs the CLI's own logout in their container and deletes their volume. Readers revoke at Google themselves. Recheck on a new CLI version, a terms change or any change to retention or sign-out behavior. Rerun the revocation check on the pinned version before anyone relies on it. Keep the disclosure unless that check shows that sign-out revokes the grant at Google.

### Harness evaluation

Run a short comparison of the published T3 Code interface, official direct harness and an allowlisted ACP binding using the same synthetic excerpt, account class and expected schema. Only run routes already cleared for that trial. Score setup friction, active services, network destinations, telemetry controls, credential isolation, tool denial, cleanup, cancellation, migration burden and evidence quality. Record why the chosen path helps readers.

Run an approved binary in an isolated, temporary workspace under an appropriate OS identity, with a minimal environment and no inherited project, plugins, web access, MCP servers, terminal authority or library filesystem access. Keep passages off command lines. Use a fixed request protocol, deadlines, bounded output and process-tree cleanup. Check transcript and cache behavior. Deny unwanted capabilities at the runtime boundary as well as in configuration. Defer a harness if required isolation conflicts with its official use conditions.

A successful harness returns typed content only. The reader's device and model output cannot select executables, flags, hosts, authentication methods or tools. The server continues to own access checks, spoilers, result validation and publication.
