# WordPerch Intelligence · Implementation plan

See the [current implementation, verification commands and rollback](intelligence/implementation.md) before using this plan. The browser reader is the Flutter web build in `apps/flutter`.

**What was built instead · December 26, 2026.** This page is the plan of December 12, kept as history. Four of its choices were not built as written:

| The plan says | The product does |
| --- | --- |
| The reader's personal runtime holds their secrets and sends their requests | The server does both. Each sign-in or key is in that reader's [credential vault](platform/credential-vault.md), and the provider's own program runs [in a sandbox](platform/agent-runtime.md) |
| A connector on a personal computer, paired with the server | [Retired](intelligence/implementation.md#device-side-runtime-retired-2026-12-17). An admin installs an AI from the [marketplace](platform/plugin-marketplace.md), and each reader signs in from their own device |
| **Allow once**, **Allow for this book** and **Stay local** before a first external use | None of the three. The reader connects an account, picks a model and accepts the provider's terms where it has some. **Keep this book private** keeps every model away from a book |
| Local models as the first path | [Not supported](intelligence/implementation.md#local-models-retired) |

**Proposal for WordPerch 2.0 · December 12, 2026**
The baseline is the working tree on `codex/premium-reader` at `c117cdd`, including the pending reading and study changes. This is a delivery plan. Account controls have a private preview. No external reading provider is certified for release.

**Current focus.** The [Notes model preview](intelligence/provider-lab.md#retired-device-side-previews) passed on Linux with a fictional highlight and the reader’s ChatGPT plan. The device-side runtime behind it, including the personal computer connector below, was [retired in #260](intelligence/implementation.md#device-side-runtime-retired-2026-12-17) on December 17, 2026. Real reading tasks and distribution remain unqualified. [Live voice via Codex App Server](intelligence/providers.md#live-voice-through-codex-app-server) had a [separate private build](intelligence/provider-lab.md#live-voice-preview) with a verified subscription audio path on one Linux account. The current text grant does not establish voice entitlement.

**Outcome.** A reader connects an account once on a device they control, chooses a model, opens a highlight and gets a useful explanation grounded in what they have read. Another reader in the same household can never spend that allowance. A reader without an AI account can still enjoy the book, study from the source and keep their progress.

| Start here | What it specifies |
| --- | --- |
| [Reader experience](#reader-experience) | Setup, defaults, personalization, cards and device behavior |
| [Implementation sequence](#implementation-sequence) | Work packets, prerequisites, ownership and completion checks |
| [Integration contracts](intelligence/contracts.md) | Code map, execution boundaries, request flow, routes, migrations and failures |
| [Provider integrations](intelligence/providers.md) | Official account flows, actual restrictions, model discovery and provider-specific acceptance |
| [The agent behind the voice](intelligence/live-show.md) and [the live stage](intelligence/live-stage.md) | What a live conversation can look up, draw, do and remember, and what the server checks |
| [Qualification and rollout](intelligence/qualification.md) | Tests, safety and quality thresholds, Playground captures, staged deployment and rollback |
| [Prompts for A2UI card data](intelligence/card-prompts.md) | The prototype prompt for scenes, models and book cards |

Use the [provider rules](intelligence/providers.md) for account connections and the [qualification plan](intelligence/qualification.md) for each task and distribution.

## Decisions

1. **Keep the reader account independent.** Kavita-backed access establishes who can read the book. A provider connection supplies a specific AI capability. Linking, unlinking or changing models never changes the reader, book rights, place or notebook.
2. **Use official connections.** Prioritize eligible Sign in with ChatGPT installations, OpenRouter and the other personal harnesses. Further local model evaluation is deferred. Keep the source-only experience available independently. Qualify each independently. Use T3 Code as a reference for account management and model selection. Keep its runtime optional. A CLI login alone never qualifies a subscription for WordPerch.
3. **Separate the household from the person.** The server owns reading scope, private results and grading. The reader's personal runtime owns personal secrets and issues those provider requests. Start with a small desktop connector for browser-based login. Add native execution on eligible phones and tablets after callback and lifecycle tests. A household server can run approved local models and separately permitted service accounts.
4. **Make model choice predictable.** One default per reader with optional per-feature overrides. Show who processes a request and who pays. Never silently cross accounts, payment methods, privacy boundaries or destinations.
5. **Keep the first release narrow.** Personal AI starts with an explicit Explain action, one permitted passage and one provider request. Keep personal background processing off. No AI on book open, auto-play, model downloads, web research or whole-library uploads.
6. **Qualify each combination separately.** A working answer on one platform proves only that path. Personal, shared, scheduled, remote-display and commercial use each need a recorded decision. Unknown combinations stay unavailable. Do not hold local reading or an independently qualified provider for a blocked vendor.

## Reader experience

### Connect and read

1. In **Settings → Intelligence**, show the current default, connection health and **Add a service**. From a highlight, **Explain** also offers setup when useful. Always show the available source-based answer first. Keep the reader's place and return there after setup or cancellation.
2. Group choices under **On this server**, **Personal accounts** and **Advanced**. Show prerequisites, processing location and billing before sign-in. Present only reviewed options for this installation. Keep the full vendor roadmap out of the reader UI.
3. Use the provider's own browser or official client. Show the verified account label privately, which device must stay online and available models. A successful sign-in without inference permission stays connected with a specific explanation. Test the connection through account or catalog APIs. A billable sample requires a separate explicit action.
4. Suggest a compatible default. Never overwrite an existing choice just because another service connected. On first external use, show the actual provider, model, account type, text categories and reading boundary. Offer **Allow once**, **Allow for this book** and **Stay local**. Approval continues the pending action once. A canceled action sends nothing.
5. Return a source preview immediately when available. Render checked answer sections as they arrive. **Show passage** jumps to the citation and Back returns to the same explanation. **Try another model** preserves the question and evidence selection, rechecks access, and explains the second charge or new disclosure before dispatch.
6. In **Usage & privacy**, separate provider-reported usage, estimates and unknown values. Show connection-level limits, recent tasks, controls to revoke a book or device, clear history, and disconnect. Explain the difference between removing a device, disconnecting a provider and deleting saved work.

### Model selection and customization

Use a quiet, accessible model button inside the active task. The picker groups favorites, eligible models grouped by account, and unavailable selections with a remedy. Offer **Just this time**, **Always for Explain** or **Default for all**. Keep reasoning effort, output language, answer depth, cost warnings and model comparison under advanced controls. Show only supported settings. Keep the same connection on follow-ups unless the reader changes it.

| Preference | Behavior |
| --- | --- |
| Automatic | Rank tested models inside the authorized connection and destination. Show the resolved selection before sending. Never select a replacement after a failed dispatch. |
| Balanced, Fast or Best quality | Use measured task quality and latency from the qualification suite. Omit recommendations without evidence. A reader can pin a particular model. |
| Private | Use source-based results only. No model sees the book, wherever it runs. **Keep this book private** overrides all preferences, notifications, comparisons and schedules. |
| Compare | Opt in to an additional model for the same bounded source. Give each answer its own provenance, cost and citations. Do not forward one provider's answer to the other. |
| Personalization | Sync safe preferences and favorites by reader. Keep credentials, biometric decisions, device trust and view state on the relevant device. Restore a missing favorite as unavailable. |

### Reading and study

| Surface | Reader action and result | Invariant |
| --- | --- | --- |
| Explain and Ask | Select a passage, ask a question, simplify, go deeper or contrast ideas. Return a concise explanation, expandable evidence and related actions. | Explain starts from the selected source. Editable note text is excluded by default. A broader context is an explicit choice. |
| Recap and catch-up | Choose a chapter or the verified reading prefix, depth and lens. Show turning points, an ordered timeline and people. Offer Play, pause, resume and return to location. | Missing history offers a safe way to establish scope. No inferred skipped chapters. Narrate approved text only after Play. Keep device speech and cloud voice permissions separate. |
| Quiz and flashcards | Start, reveal, answer, inspect evidence, retry weak skills, save a card and continue elsewhere. Adapt the next session to demonstrated weak areas. | Existing server grading remains authoritative. Typed recall stays on device. Resume an active quiz without generation. Save the cited card and review progress privately. |
| X-Ray, definitions and translation | Look up a word, person or relationship. Add a sourced explanation only on request. | Preserve dictionary and index paths. Use only source-backed edges, order and time ranges. Hide an unsupported relationship. |
| Notes and Home | Show unanswered questions, an unfinished quiz, review due and saved explanations. Suggest links between selected notes and preview changes. | Read existing records on open. No model call on scroll or refresh. Keep suggestions separate until accepted, with undo and edit conflict handling. |
| Library enrichment | An authorized curator previews the exact books, stages, destination, cost and audience before running or scheduling. | Separate authorized service credentials and job policy. Never use the last reader's connection. Keep shared fields subject to downstream spoiler review. |

Cards are native, approved views. A2UI is their only format ([#312](https://github.com/StevenBuglione/wordperch/issues/312)). Add one small component family at a time with a source contract, action allowlist, focus order, spoken equivalent, loading state, reduced-motion behavior and plain-text fallback. The model may propose a bounded layout. WordPerch owns the evidence, controls, writes and navigation. See [validation and study continuity](intelligence/contracts.md#results-and-study-continuity).

### Device behavior

| Surface | Design and interaction |
| --- | --- |
| Portrait phone | Bottom sheet with the model and primary action within reach. Drag down at the top of the scroll area, Back or close to dismiss. Preserve the highlight, keyboard state and underlying reader position. |
| Landscape phone | Compact side panel or full-height sheet. Keep the primary action visible with the keyboard, system insets and large text. Do not stack a picker over a second sheet. |
| Tablet and foldables | Adaptive reading and study panes. Keep selection and scroll position through resize, split view and rotation. Collapse into one surface at narrow widths. |
| Desktop web | Keyboard-accessible picker, comparison columns and detailed usage. Restore focus on dismissal and provide a clear way to connect a personal runtime. No credentials in browser storage. |
| TV and paired displays | Large focus targets and one model list. Use QR or short-code handoff for setup. Show a generic personal connection label. Require verified reader approval for personal spending. Back closes the current layer and restores focus. Keep local tasks usable without a phone. |
| Personal computer | A separate, minimal connector shows the paired installation, approved devices, active provider, current request and disconnect. It can be quit at any time. The development Playground remains separate. |

Use the existing Flutter surfaces, typography and motion tokens. Animate the selected control into its sheet, preserve content anchors during streaming and announce only meaningful status changes. Reduced motion uses an immediate transition or gentle fade. Reading never starts playing because a sheet closes, a provider returns or a device reconnects.

## Implementation sequence

Each packet should be a reviewable change with tests. The lead column identifies the responsible discipline. Mark a packet complete only with linked evidence. Run the applicable qualification checks at each step.

| ID · lead | After | Deliverable | Done when |
| --- | --- | --- | --- |
| AI-00 · release | Start | Inventory all model calls and supported distributions. Create the [provider review records](intelligence/providers.md#decision-record) and freeze a synthetic two-reader baseline. | Each path has an owner, destination and expected request count. Unknown personal routes start disabled. No credentials in fixtures. |
| AI-01 · server | 00 | Enforce grants on all interactive paths, centralize permission checks and split model work from source-only operations. Isolate the Kavita preview. | Denied calls cause zero dispatches, including display routes. Existing local users with a valid grant still get answers. |
| AI-02 · data | 01 | Add connections, grants, consent revisions, installation policy, usage reservations and private preferences. Migrate existing grants conservatively. | Upgrade, revoke, restore and cross-reader tests pass. No grant widens and the server stores no personal tokens. |
| AI-03 · server and client | 02 | Implement capability discovery, model choice, execution receipts, cancellation, result validation and the Ollama adapter. Add typed client support. | A fixture and pinned Ollama complete Explain through the new path. A repeated action makes at most one dispatch. Old clients remain safe. |
| AI-04 · design and clients | 03 | Build Settings, model picker, first disclosure, usage, account state and return-to-reader behavior with controlled fixtures. | All five display profiles pass navigation and screenshot review, including cancel and revoked states. |
| AI-05 · runtime | 02 | Build a personal runtime, secure storage, outbound pairing, one-use task approvals, disconnect and the connector installer. Use a fake provider. | A second reader, stale session or replay cannot initiate a request. A sleeping connector has a useful recovery path. |
| AI-06 · provider | 03, 04, 05 | Implement the [ChatGPT path](intelligence/providers.md#chatgpt) for eligible installations. Deliver the first real personal Explain experience. | One eligible reader completes sign-in, model choice, explanation and revocation with synthetic text. Identity-only and quota cases send no extra inference. |
| AI-07 · provider | 03, 04, 05 | Implement [OpenRouter](intelligence/providers.md#openrouter) separately with explicit downstream routing, key limits and usage. | Only the consented route runs. Denied routing, unknown pricing, insufficient credit and revoked keys are handled visibly. |
| AI-08 · displays | 04, 05, one qualified personal provider | Add companion approval for web and TV. Qualify native mobile runtimes individually. | Profile switch, disconnect, rejected approval and late replies never spend another user's allowance or expose their response. |
| AI-09 · study | 03, 04 | Extend the same execution path to Ask, recap, quizzes, X-Ray descriptions, definitions and translation. Land separate tests per task and provider. | Evidence, stream cancellation, narration, grading and quiz resume pass. New tasks remain disabled for adapters that fail. |
| AI-10 · notebook | 09 | Add approved OpenUI components, explanations saved with evidence, card scheduling, review queue, Home and Notes actions, model comparison and ranking. | Offline progress reconciles, duplicate saves are idempotent, rejecting a suggestion preserves edits, Home makes zero new inference requests. |
| AI-11 · operations | 02, 03 | Reuse policy and accounting for study jobs and metadata. Isolate curator permissions and eligible service profiles. | Revoking a schedule during execution prevents publication. A personal interactive grant cannot create an unattended job. |
| AI-12 · adapters | 03, 05 | Evaluate Anthropic API, LM Studio, Codex, Claude Code, Copilot and other reviewed paths in [provider order](intelligence/providers.md#additional-adapters). One adapter per change. | Each has a dated decision, isolation and quality evidence, a feature switch and a removal path. A documented deferral is a valid outcome. |
| AI-13 · release | Applicable packets | Run [qualification](intelligence/qualification.md), publish a support matrix, operational instructions and redacted evidence, and rehearse rollback. | Advertise only the combinations that passed. Document hardware gaps and provider restrictions. |

### Delivery milestones

- **Local preview** covers AI-00 through AI-04. Prove the whole interaction with zero internet access before linking an account.
- **Personal preview** adds AI-05 and the first eligible AI-06 or AI-07 integration. Start with an explicit synthetic demo, then a single consenting reader. Keep the other adapter on its own schedule.
- **Cross-device study** adds AI-08 through AI-10, first on local inference and then per qualified connection. A personal provider may remain single-device until the companion flow is proven.
- **Expanded release** adds individually qualified AI-11 and AI-12 capabilities. Run AI-13 for each promoted milestone. No date or provider approval is assumed.

### First implementation change

Start in the server tests with a counting fake, a granted reader, an ungranted reader and a display paired to each. Exercise Ask, study, describe and word lookup plus cached results, grade and progress. Correct the grant boundary before adding another credential type. Then exercise the original local-only Playground against a sanitized environment. This change can ship independently and reduces the risk of the subsequent provider work.
