# Intelligence integration contracts

[Implementation plan](../11-intelligence.md) · [Provider decisions](providers.md) · [Acceptance checks](qualification.md)

**Proposed contracts.** Names below describe future changes. Keep the [live OpenAPI file](../../../contracts/v2/setup.openapi.json) aligned with implemented routes only. Add contract, code, clients and tests together per packet.

## Where the changes belong

Paths in the first five rows are relative to [the JVM server](../../../services/server/src/main/kotlin/wordperch/server). Use the existing Kotlin serialization, Ktor, SQLite migrations and Compose clients.

| Current seam | Observed behavior | Planned change |
| --- | --- | --- |
| `Main.kt`, `providers/Providers.kt`, `plugins/PluginProviders.kt` | The server registers configured local Ollama models and discovers assistants through plugins. The [private voice preview](provider-lab.md#live-kotlin-voice-preview) uses Codex App Server separately. `ReadingProvider` handles probing, a study prompt and chapter summary. | Separate provider capability from a configured account. Keep the existing interface for local models and plugins. Add task-specific execution interfaces and one policy service. Do not extend the plugin ABI to pass personal credentials. |
| `library/Library.kt`, `assistant/AssistantRoutes.kt`, `display/DisplayRoutes.kt` | Interactive Ask, study, X-Ray descriptions and words accept a concrete local provider. Discovery and job paths have explicit grant checks. | Route each inference call through the same authorization step for both reader and display sessions. Keep evidence selection and deterministic work in the domain layer. |
| `providers/LocalReadingProvider.kt`, `assistant/{Ask,StudyGuide,ReadingUi,Challenges,StudyHistory}.kt` | Ollama maps prompts to model drafts. Source selection, validation, OpenUI composition and grading already exist. | Extract bounded request recipes and wire schemas. Reuse validators for every adapter, including results returned by a personal device. Keep local pinning and streaming. |
| `study/LocalProviderGrants.kt`, `study/StudyRoutes.kt`, `metadata/MetadataRoutes.kt`, `library/Library.kt` | Existing study jobs, metadata batches and schedules use profile grants and different worker paths. | Link eligible jobs to an immutable choice and policy version. Preserve curator and schedule checks. Keep personal providers outside these workers by default. |
| `library/ReaderAccount.kt`, `library/ReaderNotes.kt`, `library/NoteSuggestions.kt` | Reader history, export, deletion, note revisions and suggestions have existing owners. | Integrate usage receipts, settings, saved citations and card review state into account deletion, history clearing, export and conflict handling. |
| [Shared study DTOs](../../../shared/core/src/commonMain/kotlin/wordperch/study/ReadingStudy.kt), [Kotlin client](../../../shared/client/src/commonMain/kotlin/wordperch/client/WordPerchClient.kt) | Server and client both compile the shared study source directory. Study reads checked NDJSON snapshots. | Keep the current wire model readable. Add versioned intelligence types through a dedicated shared module when the connector becomes the third consumer. Avoid duplicate serialization definitions. |
| [Compose screens](https://github.com/StevenBuglione/wordperch/tree/db864662113a2885e69f3836181da25b6b8e7a00/ui/screens/src/commonMain/kotlin/wordperch/ui/screens), [catalog](https://github.com/StevenBuglione/wordperch/tree/db864662113a2885e69f3836181da25b6b8e7a00/ui/catalog/src/desktopMain/kotlin/wordperch/ui/catalog) | Settings, Admin, AskPane, StudySurface, StudyQuiz, NoteStudy, NotebookScreen, Xray, WordSheet and HomeScreens own the entry points. | Add one account-scoped state holder, selection sheet and task controller. Extend FakeServer, StudyFixture, Render and Playground. Use the same actions and accessibility descriptions across hosts. |
| [Applications](../../../apps), [Gradle modules](../../../settings.gradle.kts) | Android includes TV. Wasm runs the web app. The Swift host embeds the Compose framework. Desktop catalog is a development tool. | Propose `:shared:intelligence` for wire types and validation, `:apps:connector` for the first packaged desktop runtime. Native hosts expose secure storage, browser sign-in and approval where supported. Keep platform secrets out of common UI state. |

### Adapter interface

The server-side form of this interface is `IntelligenceProvider` in `plugins/api`, described in [server-side provider plugins](provider-plugins.md).

Keep the server and personal runtime on the same versioned data contract. Use these responsibilities when extracting the Ollama implementation.

| Type | Responsibility |
| --- | --- |
| `ConnectionDescriptor` | Opaque handle, revision, provider, execution location, payer class, state, task grants, last successful check and permitted display label. No authentication material. |
| `ModelCapability` | Provider model ID, optional revision, display name, supported tasks, schema version, streaming, cancellation, usable input bound, allowed reasoning settings, price basis and freshness. Omit unsupported controls. |
| `TaskRecipe` | Versioned input and output types, evidence policy, maximum item count, permitted categories and validation rules. Keep provider formatting separate from the recipe. |
| `ExecutionPlan` | Immutable reader, grant and device binding, recipe, model, approved destination, packet digest, consent, usage reservation and expiry. Reject an altered plan. |
| `ReadingAdapter` | Describe capabilities, list models, execute a bounded task, cancel and optionally reconcile a receipt. Support task-specific drafts. No access to the general library, account database or UI controller. |
| `CheckedResult` | Evidence-linked native content, effective scope, safe provenance and usage status. Only validated results reach the UI. |

The personal runtime uses the same task definitions with a private authentication adapter. Cache model catalogs by connection revision and recheck the selected model before dispatch. Treat stale or incomplete catalogs as unavailable for new work. Discovering models must never download weights, trigger inference or transmit book data.

## Trust and execution

```mermaid
sequenceDiagram
    actor Reader
    participant UI as WordPerch client
    participant Server as Household server
    participant Host as Personal runtime
    participant AI as Approved provider
    Reader->>UI: Explain selection
    UI->>Server: Prepare with trusted book and note references
    Server->>Server: Resolve reader, scope, grant, price and model
    Server-->>UI: Safe preview, exact choice and required consent
    UI->>Reader: Ask only for missing permission
    UI->>Server: Submit disclosure decision for this operation
    alt Household local
        Server->>Server: Run the approved local model
    else Personal
        Host->>Server: Fetch one pending task over outbound TLS
        Server-->>Host: Request digest and bounded evidence packet
        Host->>Host: Verify device, reader action, limits and destination
        Host->>Server: Present bound approval and claim once
        Server-->>Host: Confirm current grant and reservation
        Host->>AI: Send the approved text using local credentials
        AI-->>Host: Stream response
        Host->>Server: Submit bounded draft and usage receipt
    end
    Server->>Server: Recheck scope, evidence and active authorization
    Server-->>UI: Verified snapshots and final result
```

The server is trusted to hold the library and enforce Kavita access. It selects evidence and sees the request and result. It never gets authority to spend a personal subscription on its own. A personal runtime runs on a device the reader controls and has its own provider client and credential store. The same-device implementation can fetch the task directly. No WordPerch-operated cloud relay is required.

**Connection lifecycle.** Track `unlinked → linking → connected → ready`. Derive actionable statuses for missing plan scope, offline, forbidden task, quota reached, expired authorization, policy block and local setup required. A connection can be ready for one task and unavailable for another. Do not run a sample generation to refresh its status. On logout, deny outstanding tasks, clear private UI state and end device access. On disconnect, invalidate the connection revision, stop refresh, revoke the provider session where supported and erase secrets at the owning runtime. Report any unconfirmed remote revocation. Profile deletion must also invalidate any disconnected device's grant.

### Pair a personal runtime

1. The reader signs in to WordPerch. A connector generates its own device key in the OS credential store. Bind an expiring, single-use QR or short code to the intended server origin, reader, runtime key and challenge. Keep the code separate from OAuth credentials. Expire after two minutes, limit attempts and reject replays. Verify the origin and display the same short confirmation on both ends before linking.
2. The connector establishes an outbound authenticated HTTPS channel to that server. Use the household's private HTTPS origin in production. No inbound public listener, shell, filesystem browser or arbitrary network forwarding. A temporary loopback OAuth listener is scoped to the relevant provider flow. Require a fresh challenge signed by the enrolled key on reconnect. Invalidate device grants on server restore until the reader reauthorizes.
3. The reader completes the provider's documented sign-in on the runtime. It reports an opaque connection handle, permitted task and model list, revision, health and coarse usage. Keep the provider identity, tokens and refresh logic local. A local nickname can be shown to the named reader. Never expose a personal email, account ID or balance on a shared screen.
4. Bind every request to a reader action. Include installation, reader, originating device, connection and model revision, task, evidence and template digests, billing source, expiry and nonce. Use maintained platform signing libraries and a canonical encoding. A trusted personal app signs only after a deliberate action. Browser and shared TV use a specific approval on the paired personal device until an equivalent proof is validated. A login cookie, household administrator or pairing code alone never authorizes personal spend.
5. Show the approving reader which display, task, excerpt scope and destination they are approving. Verify the payload digest on the executing runtime and rebuild the prompt from its approved recipe. Reject changed content or unsupported settings. Enforce a local cancellation and usage limit independently of the server. Late, duplicate and unsolicited work is discarded. No pending task resumes automatically after sleep or a reader switch.

**Device friction.** First support same-device requests and explicit companion confirmation. A verified personal phone initiating a TV action can supply that single approval. Remembering a book disclosure removes the repeated disclosure, never the requirement for a verified reader action. If an eligible runtime cannot prove it, offer the source view and a way to reconnect.

### Current loopback trial

The [developer trial](provider-lab.md#paired-reader-trial) exercises a limited subset of the proposed runtime protocol. Both server switches and a plain numeric IPv4 loopback origin with the same local port are required. The [OpenAPI contract](../../../contracts/v2/setup.openapi.json) is the wire reference.

* The pairing signature and confirmation code include the enrollment type. `demo` preserves the original provider-free protocol. `chatgpt-fixture` and `chatgpt-lab` have distinct destination and billing rules. A client cannot upgrade an existing demo link.
* A signed `catalog` event supplies one per-pairing revision and temporary model handles mapped to display names. `GET me/intelligence/devices` reveals these only to the originating reader session. The display client has no plan route.
* `POST intelligence/plan-trial` accepts only device, operation UUID, handle and kind. The server constructs a fixed task and the desktop independently checks its fingerprint, expiry, account revision, model, passage, destination and billing. Approval is local. After refreshing the catalog, a separate single-use `dispatch` event checks the request is still active before provider submission.
* `GET intelligence/operations/{id}` reads the current result and `POST intelligence/operations/{id}/cancel` cancels publication. A sent request may consume usage. The device list carries the same short-lived result to recover from a lost reply. Disconnect deletes the link and result, and a server restart invalidates every link. No account token, provider slug, arbitrary user text or book identifier belongs in a trial request.

### Notes highlight practice

The [disposable Notes preview](provider-lab.md#notes-highlight-practice) has its own enrollment, `highlight-practice`. The server requires `WORDPERCH_CONNECTOR_DEMO=1` and `WORDPERCH_HIGHLIGHT_PRACTICE=1` together, a numeric IPv4 loopback binding, matching local port, no external origin and no base path. The plan trial flag alone cannot enable it. No provider or account is involved.

* A signed catalog has exactly one practice model. The reader's book-scoped settings may include one opaque `highlightChoices` entry for the same session and an online, unused link. A TV, another session, a private book or ambiguous pairing receives no choice. The handle cannot become a default.
* The explicit reader action sends the note ID, operation UUID and choice in a Meaning request to the normal Prepare route. The server resolves the placed highlight from confirmed reading. The client compares the preview to the displayed quote, chapter, offsets, model and billing before Run. The request contains no book text or note body. The client rejects route changes and missing endpoints.
* The connector receives the exact passage and execution metadata in a signed exchange after authorization. The recipe is `highlight-meaning-v1`, the destination is `companion-practice` and billing is `none`. No title, file name, note ID, note body, reader cookie or prior chapter goes to the connector. The practice launcher independently requires the seeded passage. The preview proves the flow using one deterministic sample. It cannot run a user's subscription.
* The session, placement, edition, note revision, confirmed position and privacy settings are bound to the request. The server checks access before handing off the text, authorizing dispatch and publishing. Only dispatch creates a usage receipt. The explanation returns on the study stream. The device list exposes status without an answer. Saving uses the completed study's block index and original citation.
* Decline, cancellation, disconnect, a stale grant or a 70-second expiry prevent a late result. A new request requires another pairing. Restart with the practice flag removed to discard all outstanding links and approvals. Saved notes and prior receipts follow their usual retention rules.

### Model selection from a sample note

The [Notes model preview](provider-lab.md#choose-a-model-in-notes) uses the same validation of the placed highlight and reader as practice. It additionally requires the exact fictional sentence in `Qualification.fixtureText`. The server accepts this pairing only with `WORDPERCH_CONNECTOR_DEMO=1` and `WORDPERCH_NOTES_TRIAL=1`, an IPv4 loopback address, a matching port and no public origin or base path. It is excluded from normal installs and the Kavita Playground.

* The signed pairing distinguishes `notes-fixture` from `notes-chatgpt-lab`. Both require the `notes-explain-v1` recipe. Neither accepts a Settings trial, ordinary practice, a different recipient or a replacement passage. The simulated pairing carries no provider credential.
* Only the original session gets the book-scoped choices. Each opaque handle binds the pairing, signed catalog revision, model and pairing type. The Kotlin picker checks the desktop session, plan state, sample type and displayed quote before offering the models. It never saves the choice as a default.
* Prepare checks the choice and placement. Run contains only the operation and preparation IDs. The independent local approval displays the selected model, passage and billing. The runtime verifies the signed job and current model again before dispatch. A changed, expired or missing grant ends the request.
* One dispatch can create one receipt. A decline or cancellation before dispatch creates none. The connection status carries no answer. The reader can explicitly save a checked answer beside the original note. Sign-out ends the device link and requests session revocation. Removing the Notes flag and restarting invalidates old handles while retaining saved work and usage history.

### Task lifecycle

1. Resolve the real reader or paired display session. Check installation and library identity, edition, current access, confirmed contiguous progress, note ownership and source ranges. Derive scope on the server using existing `confirmedReach`, `askScope` and study source selection. Treat supplied text, page numbers and model output as untrusted. Never expand scope using an isolated bookmark or a model's knowledge.
2. Take deterministic branches first. Grade, progress, resumed questions, locally available definitions and index lookups need no inference grant. No valid evidence means a helpful source view or a missing-history message. Do not spend a request to discover this.
3. Filter by installation policy, adapter approval, book privacy, grant, task, permitted data, device, account status and compatible model. Resolve **one-use selection → feature preference → personal default → approved household default → source view**. An explicit or saved choice that is blocked stops at a remedy. Advance through the list only for absent choices. An unconfigured reader never defaults to a cloud destination.
4. Show a prepared source preview, recipient, account type, scope, cost basis and consent state. Hash the canonical input, options, privacy revision and actual upstream route with a server-held key. Do not put text or an unsalted passage hash in operational logs. Keep the preview short-lived and in memory. Recompute on approval and reject stale evidence or changed pricing.
5. Acquire an idempotent operation and usage reservation in a short transaction before dispatch. Check grants again including scheduled rights when applicable. No database transaction spans an external call. Pin the selected tuple. A concurrent double-tap or reconnect joins the same operation. One operation cannot silently generate a second billable request.
6. Send the smallest packet. Treat book text as data and disable tools, browsing, external retrieval, code and inherited instructions. Include the question only for tasks that need it. Never include raw books, library credentials, other readers' annotations, private drafts, raw quiz answers or unrelated chat history. Bound input size and output according to the recipe and provider limits.
7. Recheck live access, grant revision, reader and display session, edition, evidence, progress, consent and cancellation fence before each published snapshot and final commit. Commit the usage receipt and result once. On revoke, deny future work immediately, cancel what can be canceled and discard late drafts. A request already dispatched can still incur usage.

### Which data travels

Construct a fresh outbound payload for each task. Never serialize an internal request, complete study page or reader profile directly to a provider.

| Task | Maximum permitted input after authorization | Checked return |
| --- | --- | --- |
| Explain | The verified highlighted text. For explicit context, add up to four eligible earlier excerpts. Renumber the selected subset and keep its locator map on the server. | Explanation or exact detail, with references to the chosen passage. |
| Ask | The question and retrieved snippets within the permitted scope. Include a prior question only when needed and disclosed. | Supported answer, citation IDs and optional approved layout. |
| Recap | Selected excerpts from the requested chapter or confirmed reading prefix. | Ordered evidence-linked points. Keep synthesis and narration separate. |
| Quiz | A bounded subset of permitted evidence, requested question count and optional weak skill names. | Candidate questions with source indices. Build answer keys from verified evidence and keep scoring in WordPerch. |
| X-Ray or word | Selected term, language and an eligible sentence or evidence window resolved from a book locator. | Supported definition, translation or grounded facts. |
| Notebook | First release uses selected source anchors. Explicit note-body processing needs its own disclosure and permission, with only the selected revisions included. | Draft suggestion with references and a preview. No automatic write. |
| Enrichment | One approved chapter slice per permitted worker stage under a service grant. | Validated field candidate and dependencies for existing editorial review. |

## HTTP and client contract

Use `/api/v2` as the prefix. Treat all responses as private and non-cacheable at the HTTP layer. Retain the existing owner/reader/display distinction, origin and mutation checks, request size limits and rate controls. Authenticate the connector with separate short-lived, device-bound credentials. Never exchange an owner session for a personal grant. Reject arbitrary command names, endpoints or model settings at public routes.

| Proposed methods and paths | Audience and responsibilities |
| --- | --- |
| `GET /me/intelligence`, `PATCH /me/intelligence` | Reader sees sanitized availability, capabilities, defaults and privacy choices. Revision checks prevent lost edits. Use a separate reader-scoped book override on `PUT /me/books/{id}/intelligence`. |
| `GET /me/intelligence/connections/{id}/models`, `DELETE /me/intelligence/connections/{id}` | Scope the catalog by reader and task. Disconnect revokes all dependent approvals. Addition occurs through a paired runtime, never a POST containing personal secrets. |
| `GET /me/intelligence/usage`, `DELETE /me/intelligence/consents/{id}` | Show only this reader's receipts and pending reservations. Revoking a book or task cancels pending dispatch. |
| `GET /admin/intelligence`, `PUT /admin/intelligence/grants/{id}` | Installation policy and household grants only. Show aggregate household usage, exclude personal credentials, provider identity and reading content. |
| `POST /intelligence/pairings`, `POST /intelligence/pairings/{id}/confirm`, `DELETE /me/intelligence/devices/{id}` | Reader initiates, verifies a matching runtime key and can remove a link. Use a distinct namespace from existing TV pairing. |
| `POST /intelligence/runtime/enroll`, `POST /intelligence/runtime/poll`, `POST /intelligence/runtime/events` | Prove possession of the device key during enrollment. Long poll for challenges, dispatch or cancellation. Send signed status, catalog, approval, claim, ordered draft and completion events. A successful claim returns the single-use dispatch grant. Limit event size, sequence and lease duration. Never serialize provider credentials. |
| `POST /books/{id}/word` | Reader only. New clients send the selected word, edition, resource and UTF-16 range with one operation ID. The server derives context from confirmed text. A legacy sentence can only match an existing sentence. Dictionary lookup and the mention count remain available when evidence is missing. |
| `GET /books/{id}/xray/person`, `POST /books/{id}/xray/person` and their display variants | GET returns mentions and an optional model offer. The legacy `describe` parameter no longer dispatches work. POST requires the trusted origin, reader or paired display, exact name, unchanged offer and operation ID. A changed book, reading boundary, session or grant invalidates the offer. |
| `POST /books/{id}/intelligence/prepare`, `POST /books/{id}/intelligence/run` | Prepare, then approve one task. Return an answer or stream checked study snapshots. The UI completes both calls automatically when no new user choice is needed. |
| `POST /books/{id}/intelligence/restore` | Submit the two IDs from the original run to read a completed Explain or Recap result or revisit a graded quiz. For quizzes, verify the same round and return current grades. Completed grades expire with the original in-memory operation. Recheck the session, book, sources, authorization and any companion binding. Return one private JSON page. Never join, start or extend an operation. |
| `POST /books/{id}/intelligence/save` | Submit an operation ID, paragraph index and format (`note` or `card`). The same session can keep an approved Explain or Recap paragraph before the retained result expires. The server resolves both the answer and the source, checks the exact range in the current edition and returns the private note ID. |
| `GET /notebook`, `POST /notebook/review` | Placed flashcards expose a revision-specific review handle, current schedule revision, streak, due time and server-calculated due flag. A grade carries only the handle, revision, recall boolean and unique operation ID. The same endpoints are available under `/display` for the paired reader. |
| Queued note mutations and review grades | Send `X-WordPerch-Reader` with the expected reader ID when adding, editing or deleting a personal note or grading a card. A display grade uses `X-WordPerch-Display` with its pairing ID. These optional headers provide an additional identity check after authentication. A mismatch returns HTTP 403 before mutation. Preserve the original owner’s queue for a later authenticated retry. |
| `GET /intelligence/operations/{id}`, `POST /intelligence/operations/{id}/cancel` | Rejoin an authorized request, recover a terminal receipt or cancel idempotently without retrying the model. |
| `GET /display/intelligence` and `/display` variants of prepare, run, operation read and cancel | Redacted capability summary and the paired reader's own tasks only. No account setup, consent management, settings writes or personal model details before verification. |

Keep existing `/providers`, `/reader/local-provider`, `/admin/local-provider/grants`, book Ask and study routes compatible. Older clients get only their authorized local behavior or an explicit source-only state. Keep old GET X-Ray requests free of remote or billable work. Move generated descriptions to an explicit POST. Check the client's capabilities before serving a new wire type. New clients on older servers hide unsupported controls. A network error must never replay a failed cloud call via a legacy endpoint.

The following proposed request prepares Explain for a synthetic highlight.

```json
{
  "operationId": "7285e4b9-a3bf-4ff5-a2e7-193c5a80a670",
  "task": "explain",
  "selection": { "noteId": "sample-highlight", "lens": "meaning" },
  "choice": { "connectionId": "sample-personal", "model": "fixture-text" },
  "options": { "depth": "standard", "language": "en" }
}
```

The corresponding response identifies the missing permissions before the first external use.

```json
{
  "operationId": "7285e4b9-a3bf-4ff5-a2e7-193c5a80a670",
  "preparationId": "sample-once",
  "expiresInSeconds": 120,
  "task": "explain",
  "choice": { "connectionId": "sample-personal", "model": "fixture-text" },
  "recipient": "Example provider",
  "billing": "personal_plan",
  "scope": { "throughChapter": 3, "excerpts": 1, "includesNoteBody": false },
  "needs": ["book_disclosure", "reader_approval"]
}
```

Run submits the operation and preparation IDs and the user's disclosure decision. The server retrieves the pinned packet and any signed approval separately. The client cannot override its evidence or payer. Validate a discriminated request schema for each task. Use a unique operation key scoped by reader and a canonical request digest. Reuse with another body returns conflict. Keep credentials, authorization codes, callback queries and request payloads out of diagnostics.

### Results and study continuity

- Keep `StudyPage` NDJSON and `StudyPage.valid()` for existing clients. For the new run route, negotiate a versioned envelope with operation ID, sequence, type and typed payload. Emit `preview`, optional `section`, then exactly one terminal `complete`, `cancelled` or `error`. Distinguish source-only, generated and cached results. Detect gaps, excess length and premature close. Respect the existing client's 256 KiB line bound. Send complete checked snapshots only.
- Validate the provider draft against a closed schema, task count, language, allowed source indices and exact source offsets. Apply semantic support checks as well as quote matching. Reject ungrounded names, relationships or events. An uncertain answer shows evidence with an honest status. Preserve a pending assessment across a dropped stream. Do not expose a provisional answer key.
- Reuse `ReadingUi.answer` and `ReadingUi.compose`. Accept bounded component choices, never free-form executable UI. Server-owned source slots and component IDs bind to native actions. A proposed causal link needs citations at both ends and evidence of the relation. Give diagrams an equivalent ordered text list. Fall back to text and citations on an unknown component.
- Keep `StudyHistory.answer` authoritative. Validate session and question index, count a duplicated answer once and never regenerate from a new default while resuming. Only explicit restart replaces an active quiz. A saved flashcard remains a note using the current `#flashcard` representation. Key its optional review record by principal and note revision. An edit invalidates derived answers. A deleted card leaves no orphaned review. Apply review actions by unique operation ID and reject conflicting stale revisions.
- Narration consumes the final approved text. Stop on dismiss, profile switch or a new narration. Do not resume main playback unexpectedly. Keep cloud voice and transcription outside a text provider's grant.

### Voice bookmark in the private preview

The [Kotlin voice trial](provider-lab.md#live-kotlin-voice-preview) uses five reader-only POST operations under `books/{id}/intelligence/bookmark`. They require the WordPerch session and a trusted origin. They return 404 on a normal installation. There is no display route. The private launcher sets `WORDPERCH_VOICE_TRIAL=1` on a disposable loopback server without an external origin. Leave the flag unset everywhere else.

| Operation | Input | Effect |
| --- | --- | --- |
| `prepare` | Expected WordPerch reader ID | Check the active session, access, policy, verified reading range, current edition and exact fictional resource. Reserve a server-generated operation ID for 90 seconds. This replaces any pending grant in that session. |
| `commit` | Operation ID | Recheck authority, policy revision, edition, server lifetime and expected empty state. Save the first position in the sample EPUB and its receipt in one transaction. A duplicate with a matching live receipt returns the original bookmark. |
| `receipt` | Operation ID | Read an existing result for the original reader session for up to two minutes. An interrupted client can recover a save even after a process restart. A pending grant can never cause a write through this operation. |
| `cancel` | Operation ID | Remove a pending permission. A completed bookmark survives cancellation. |
| `undo` | Operation ID | Recheck the completed receipt in the original reader session and remove only its exact bookmark. Both checks and removal share one transaction. A late commit cannot recreate the bookmark. |

After voice closes, **Check bookmark** reads the same receipt on demand. Only an exact match can unlock **Undo bookmark**. A recovered receipt cannot authorize audio. The UI stops offering these actions two minutes after the original save attempt at the latest. The server independently enforces receipt expiry, book access, edition, position, privacy revision and session. An unconfirmed removal stays unconfirmed. The client never repeats it automatically.

The authenticated client keeps the grant out of the audio channel. It requests a read-only receipt even after an uncertain commit response and checks its ID, book, position and excerpt before asking for speech. The media transport has no bookmark endpoint or credentials. These checks establish the recorded action independently of any spoken claim. This narrow operation grants no general tool access.

## Storage and migration

Use the next unused Flyway versions after [the existing migrations](../../../services/server/src/main/resources/db/migration). V48 introduced reading study, V49 added Intelligence preferences and V50 added card schedules. V51 binds temporary voice bookmark permissions to a reader session and references the saved bookmark without copying speech or book text. Keep applied migrations immutable. Add constraints and indexes for principal, source generation, connection revision, active state and due work. All new identifiers are opaque. Use the existing reader identity and cascade policy for deletion.

| Proposed record | Key data and invariant |
| --- | --- |
| `ai_runtime`, `ai_connection` | Server installation, owning principal or approved household scope, runtime public key, adapter, opaque binding, allowed tasks, policy revision, status and revoked time. Personal secret material lives only in the runtime key store. Service credentials use a separately provisioned operator secret reference. |
| `ai_grant`, `ai_consent` | Distinct owner permission and reader disclosure. Bind to connection revision, principal, destination including upstream, data categories, task family, book/edition scope, interactive or scheduled permission and expiry. Consume single-use consent atomically. |
| `ai_preference`, `ai_book_policy` | Per-reader default, feature mapping, favorites, local-only override, optional cost limits and optimistic revision. A preference cannot create a grant. |
| `ai_operation`, `ai_usage` | Unique principal and operation ID, keyed request digest, selected account reference, exact model and reported revision if available, task/recipe version, attempt fence, reservation, provider receipt if safe, outcome, expiry and reported or estimated usage. No raw evidence. |
| `ai_job_binding`, `ai_card_review` | Associate existing job/occurrence IDs with a pinned choice and grant revision. Keep next review time, review revision and last operation distinct from quiz session state. |

1. **Expand first.** Import V21/V25 `local_provider_grant` records only for exact known profiles and matching reader identities. Preserve `can_schedule` separately. Keep unresolved or remote profiles disabled for review. Never infer cloud consent from `remoteConsent`, a CLI installation, a previous successful job or an environment variable.
2. **Cut over safely.** During migration use a single grant writer, project revocations to both views in one transaction and use the more restrictive decision on mismatch. Preserve V26 metadata provenance, V36 history and V48 quiz state. Pause unresolved queued work, preserve terminal receipts and fence old workers. Do not independently dispatch through old and new registries.
3. **Bound retention.** Keep drafts and prepared passages in short-lived memory. Cache only checked results per principal, library incarnation, edition/text version, exact evidence and reach, connection and grant revisions, model revision, recipe, language, options and task. Do not share across readers or persist raw drafts. Reauthorize cache hits. Invalidate on changed scope, grant, edition, provider, reader or privacy setting. If the vendor cannot identify a revision, use a short session cache.
4. **Make removal real.** Integrate with clear-history, forget-book, delete-profile and library replacement. Recorded questions already belong to private Ask history. Keep operational receipts content-free and bounded by a documented retention policy. Preserve deliberate saves unless the reader requests deletion. Exclude secrets from export, backup, crash reports, logs, Playground sessions and screenshots. After restore, suspend paid work, revoke device bindings and require fresh checks. Describe the limits of remote deletion on an offline device.

## Accounting and recovery

The optional local comparison binds `StudyRequest.compareTo` to the first completed operation. The new preparation must name a different, explicitly chosen local model and a new operation ID. It echoes the binding and supplies the same scope for approval. The legacy endpoint rejects comparison requests. The client never sends the first answer. `PreparedStudy.cachedModel` preserves the model label and opaque ID on a cache hit even when no dispatch is required.

Reserve before dispatch using a transaction and unique operation ID. Bound output, input, concurrent calls and attempts. Treat a plan allowance, a monetary budget and a cost estimate as different values. Enforce hard monetary caps only when an upper bound or provider gate is available. If a hard cap is requested and cannot be enforced, decline that path. Compare requires separate approval and accounting per run. A cache hit has zero new inference cost. Record known usage once, including failed or canceled attempts where reported.

| Condition | Response and recovery |
| --- | --- |
| No scope, no evidence, disabled model or missing permission | Show the permitted source view and one precise remedy. Do not invoke a different provider. |
| Account expired, plan declined or revoked | Stop the request, invalidate stale grants and offer the appropriate authorization flow. Serialize refresh per account and runtime. |
| Runtime unavailable or lost display | Cancel pending approval and release undispatched reservations. Allow the reader to start again when ready. |
| Rate or usage limit | Explain which limit applies and offer provider management. Respect reset or retry guidance. Never cycle accounts. |
| Bad output or unsupported layout | Reject the invalid content, retain checked evidence and offer an explicit retry. Keep the existing local-only rescue attempt bounded and authorized. Do not copy it to paid routes. |
| Timeout after dispatch, application crash or lost receipt | Mark outcome unknown, retain the reservation for reconciliation, and check status if the provider supports it. No automatic billable retry. |
| Progress reset, grant change, cancellation or stale result | Fence the operation, stop streaming, discard unpublished content, settle known usage and give the reader a fresh source view. |
