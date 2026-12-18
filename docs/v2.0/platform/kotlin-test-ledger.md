# Kotlin server test ledger (M10)

This ledger lists every test class of the Kotlin server (`services/server/src/test/kotlin/wordperch/server/`) and says where its behaviour is tested once the Kotlin server is gone. It answers acceptance item 1 of [#270](https://github.com/StevenBuglione/wordperch/issues/270): tests ported from the Kotlin tests, listed in the tracking issue. It was written on 2026-12-18 from commit `188f1375`, with the vector test slice S0 added (`ZoneVectorsTest`) and the ports of `agents check` (slice S2d, `1ad95cdc`) and `relay` (slice S2c, `48e6411f`), the migrations (slice S1), the `admin` and `backup` commands (slice S2a), and `backup export-since`/`import-writes` (slice S2b). It is posted to #270 and updated as slices land: each slice changes its rows to **ported**.

Statuses:

- **ported**: Rust tests cover the class's behaviour. The cell names them. Where a Kotlin `*VectorsTest` writes fixtures under `tests/fixtures/`, the Rust test that reads them counts.
- **conformance**: the behaviour is checked mainly by the differential scenarios in `crates/wordperch-conformance/src/suite/`, which compare Kotlin's and Rust's replies byte for byte. That comparison ends when Kotlin is removed. S6 replaces it with golden files recorded from Kotlin and a Rust-against-Rust run, so these rows depend on S6.
- **partial**: some behaviour is covered (named), and the cell says what is not. The slice that owns the rest is listed under [Gaps by slice](#gaps-by-slice).
- **to port (S*n*)**: not covered yet. The named M10 slice ports it.
- **dropped**: not ported, for the reason given.

Test counts are the lines holding `@Test` in each file (`grep -c "@Test"`).

## Summary

| Status | Classes | `@Test` methods |
| --- | ---: | ---: |
| ported | 90 | 429 |
| conformance | 16 | 66 |
| partial | 27 | 155 |
| to port | 12 | 52 |
| dropped | 17 | 101 |
| **Total** | **162** | **803** |

No file under `services/server/src/test` that is not named `*Test.kt` holds an `@Test` method. The other Kotlin files there (`ChatQuality.kt`, `ClaudeFakeEngine.kt`, `EbookRuleVectors.kt`, `IntelligenceVectors.kt`, `JavaRuleVectors.kt`, `LargeLibrary.kt`, `OpenCodeStandIn.kt`, `OpenUiCorpus.kt`, `PluginViewTrees.kt`, `ReaderHistory.kt`, `StandInRouter.kt`, `TestBooks.kt`) are fixtures and helpers.

## Classes

Paths are under `services/server/src/test/kotlin/wordperch/server/`.

| Kotlin class | Tests | Status | Rust coverage or reason |
| --- | ---: | --- | --- |
| `AccountModelsTest` | 3 | ported | Codex's own order in `crates/wordperch-intelligence/tests/providers_codex.rs`, Claude's families in `providers_claude.rs`; the chat's menu also in `crates/wordperch-conformance/src/suite/ai_tasks.rs`. |
| `AccountRoutingTest` | 5 | ported | `crates/wordperch-intelligence/tests/models.rs` (accounts resolved, Explain-only route), `providers_opencode.rs`; private books and refusals also in `crates/wordperch-conformance/src/suite/ask_accounts.rs`, `crates/wordperch-conformance/src/suite/ai_settings.rs`. |
| `AgentCheckTest` | 4 | ported | `crates/wordperch-intelligence/tests/agents_check.rs` (slice S2d), with the fake engine only. |
| `AgentClaudeTest` | 6 | ported | `crates/wordperch-intelligence/tests/providers_claude.rs` names it. The live-engine case is a Kotlin live lab (D15) and is archived with Kotlin. |
| `AgentImagesTest` | 7 | partial | Build, verify, update and rollback in `crates/wordperch-agents/tests/runtime.rs`; the image plan in `providers_claude.rs`; `crates/wordperch-conformance/src/suite/agents.rs`. No Rust test for an update waiting while Claude runs, or for the owner's daily or manual choice beyond the view vector. |
| `AgentMcpTest` | 10 | ported | `crates/wordperch-mcp/tests/vectors.rs` (93 recorded exchanges), `crates/wordperch-mcp/src/turn.rs`, `crates/wordperch-testkit/tests/mcp.rs`; tokens and fences also in `crates/wordperch-conformance/src/suite/mcp.rs`, `crates/wordperch-conformance/src/suite/agent_tokens.rs`. |
| `AgentRuntimeStatusTest` | 9 | ported | `crates/wordperch-agents/tests/vectors.rs` (owner's view, recipes) and `tests/runtime.rs` (proxies, egress); `crates/wordperch-conformance/src/suite/agents.rs`. |
| `AgentRuntimeVectorsTest` | 1 | ported | `crates/wordperch-agents/tests/vectors.rs` reads `tests/fixtures/intelligence/runtime.json`. |
| `AiConsentRoutesTest` | 7 | conformance | `crates/wordperch-conformance/src/suite/ai_settings.rs` (consents, receipts checked again). The spend bound is also in `crates/wordperch-intelligence/tests/tasks.rs`. |
| `AiSignInRoutesTest` | 6 | ported | `crates/wordperch-intelligence/tests/providers_readers.rs` (one reader, single-use handoff); routes in `crates/wordperch-conformance/src/suite/ai_accounts.rs`. The `intelligence-runs` case is a Kotlin switch and goes with Kotlin. |
| `AiTaskTest` | 9 | conformance | `crates/wordperch-conformance/src/suite/ai_tasks.rs`, `crates/wordperch-conformance/src/suite/ask.rs`; the store and sweep in `crates/wordperch-intelligence/tests/tasks.rs`. |
| `AiThreadTest` | 3 | ported | `crates/wordperch-intelligence/tests/tasks.rs` (conversations), `tests/models.rs` (answer is the model's words); also `crates/wordperch-conformance/src/suite/ai_tasks.rs`. |
| `ApiKeysTest` | 6 | to port (S3a) | Rust forwards every request with an API key to Kotlin. Making and revoking keys is in `crates/wordperch-conformance/src/suite/keys.rs`; using them on routes is not ported. |
| `AskOpenUiTest` | 3 | ported | `crates/wordperch-openui/tests/vectors.rs` (`answer_layouts_match`) and `crates/wordperch-intelligence/tests/ask_vectors.rs` (`answer_layouts_are_shown`). |
| `AskPartsTest` | 5 | ported | Built views are in `tests/fixtures/assistant/ask.json`, checked by `crates/wordperch-intelligence/tests/ask_vectors.rs`. |
| `AskPositionTest` | 5 | ported | `crates/wordperch-intelligence/tests/ask_vectors.rs` replays positions and plans on the same `ask-position.json` book. |
| `AskTest` | 9 | ported | `crates/wordperch-intelligence/tests/ask_vectors.rs` (subjects, passages, drafts strict and not, the brief). |
| `AskVectorsTest` | 1 | ported | `crates/wordperch-intelligence/tests/ask_vectors.rs` reads `tests/fixtures/assistant/ask.json`. |
| `AssistantNotebookTest` | 5 | partial | Turns and spoiler-safe lookup in `crates/wordperch-domain/tests/assistant_vectors.rs` and `crates/wordperch-conformance/src/suite/assistant.rs`. The FTS5 notes search, operator words included (#272), is in `crates/wordperch-intelligence/src/assistant/search.rs` and the same suite. Dictation ingest and Markdown vault sync are Kotlin code no route calls, and the TV presentation case went with display presentation in slice S5f; its audio-ticket half stays as `a5ScopedTvAudioTicketIsolation`. |
| `AssistantVectorsTest` | 1 | ported | `crates/wordperch-domain/tests/assistant_vectors.rs` reads `tests/fixtures/assistant/vectors.json`. |
| `AutomationRoutesTest` | 1 | conformance | `crates/wordperch-conformance/src/suite/automations.rs` (readers add, change and test automations). |
| `AutomationsTest` | 12 | conformance | Round behaviour in `crates/wordperch-conformance/src/suite/automations.rs`. Units: backoff in `crates/wordperch-notify/src/automations.rs`, targets and Readwise in `src/targets.rs`, addresses in `src/guard.rs`, plugin hooks in `crates/wordperch-plugins/tests/hooks.rs`. The `automation-sends` case is a Kotlin switch. |
| `BackgroundIntelligenceTest` | 14 | dropped | Retired feature (#271): the local-model study worker and its scheduled grants. |
| `BackupRecoveryTest` | 3 | ported | Snapshots, restore and manifest vectors in `crates/wordperch-store/tests/snapshot.rs`; the `backup` and `admin` commands in `crates/wordperch-server/tests/commands.rs`; each server restoring the other's backups in `tests/integration/database_backup.py` (slice S2a). |
| `BookMatchingTest` | 3 | ported | `crates/wordperch-library/src/matching.rs` (ISBNs, spelling, ranked pairs). |
| `CardReviewTest` | 6 | to port (S1) | Data-migration test. Grading routes are compared in `crates/wordperch-conformance/src/suite/annotations.rs`; the upgrade and restore cases need the Rust migrations. |
| `CatalogTest` | 7 | partial | Title, summary and genre rules in `crates/wordperch-library/src/catalog/text.rs`; series storage in `crates/wordperch-library/tests/catalog_sync.rs`. Draining a refresh at shutdown and two syncs at once are not tested in Rust. |
| `CatalogVectorsTest` | 1 | ported | `crates/wordperch-intelligence/tests/vectors.rs` reads `tests/fixtures/intelligence/catalog.json`. |
| `ChapterCompletionTest` | 3 | ported | Word counts and completion rules in `crates/wordperch-domain/tests/reading_rules.rs` (`chapter_completion_matches_kotlin`); the upgrade case in `crates/wordperch-store/tests/data_migrations.rs` (`chapters_already_read_through_count_as_completed`, slice S1). |
| `ChatQualityTest` | 4 | partial | `crates/wordperch-intelligence/tests/ask_vectors.rs` replays the pack's book and 6 of its 9 questions, with no model and in prose. The pack itself (`tests/fixtures/chat-quality.json`) is not checked in Rust. |
| `CheckpointTest` | 1 | ported | `crates/wordperch-domain/tests/reading_rules.rs` (`checkpoint_saves_and_preconditions_match_kotlin`) and `crates/wordperch-reading/tests/position.rs`. |
| `ClaudeProcessTest` | 17 | ported | `crates/wordperch-intelligence/tests/providers_claude.rs` (process boundary, sandbox, sign-in relay, unmodified binary, image plan); engines in `crates/wordperch-agents/tests/runtime.rs`. |
| `ClaudeReadersTest` | 6 | ported | `crates/wordperch-intelligence/tests/providers_claude.rs` names it. |
| `ClaudeSignInRoutesTest` | 4 | ported | `crates/wordperch-intelligence/tests/providers_readers.rs` and `providers_claude.rs`; the TV handoff in `crates/wordperch-conformance/src/suite/ai_accounts.rs`. |
| `CodexProviderTest` | 15 | ported | `crates/wordperch-intelligence/tests/providers_codex.rs` and `tests/voice.rs` name it. |
| `CodexRouteTest` | 3 | ported | `crates/wordperch-intelligence/tests/providers_codex.rs` (`only_the_operator_reaches_codex_through_reader_providers`, the operator's plan through the gate). |
| `CodexVoiceTest` | 6 | ported | `crates/wordperch-intelligence/tests/voice.rs` names it; refusals also in `crates/wordperch-conformance/src/suite/voice.rs`. The `intelligence-runs` case is a Kotlin switch. |
| `ComicTest` | 12 | partial | Archives, order, ComicInfo and drawing in `crates/wordperch-content/tests/vectors/comic.rs` and `crates/wordperch-content-helper/tests/comic.rs`; page-by-page reading in `crates/wordperch-conformance/src/suite/prepare.rs`. Issue numbers and the next issue are not ported. |
| `ConnectionPoolTest` | 4 | ported | `crates/wordperch-store/src/store.rs` (a reader left in a transaction is closed, committed writes seen, the limit). Handle reuse and idle timeouts are JVM pool details. |
| `ContractCoverageTest` | 3 | dropped | Kotlin-side contract coverage, replaced by `cargo xtask contract --check`. |
| `CredentialVaultTest` | 4 | partial | Sealing in `crates/wordperch-crypto/tests/vectors.rs` (`kotlin_vault_opens`, `vault_round_trips`), `crates/wordperch-accounts/src/vault.rs`; routes in `crates/wordperch-conformance/src/suite/vault.rs`. Deleting a profile is Kotlin's. |
| `CryptoVectorsTest` | 3 | ported | `crates/wordperch-crypto/tests/vectors.rs`, `tests/webpush.rs`, `crates/wordperch-agents/tests/vectors.rs`. |
| `DebriefTest` | 2 | ported | `crates/wordperch-domain/tests/assistant_vectors.rs` (debriefs). |
| `DeviceSignInTest` | 2 | dropped | Device-code accounts (`DeviceCode.kt`) were not ported, as decided in M8 (S25). |
| `DeviceTokenRefreshTest` | 5 | dropped | Device-code accounts (`DeviceCode.kt`) were not ported, as decided in M8 (S25). |
| `DisplayCinemaTest` | 3 | to port (S5c) | TV book detail, reading position and the passage at a place are still Kotlin's. |
| `DisplayCommandTest` | 1 | ported | `crates/wordperch-domain/tests/reading_rules.rs` (`shared_reading_commands_match_kotlin`); `crates/wordperch-conformance/src/suite/leases.rs`. |
| `DisplayRemoteTest` | 5 | conformance | `crates/wordperch-conformance/src/suite/tv.rs`, `crates/wordperch-conformance/src/suite/owner.rs`; units in `crates/wordperch-reading/src/remote.rs` and `crates/wordperch-reading/tests/position.rs`. |
| `EbooksTest` | 7 | ported | `crates/wordperch-content/tests/vectors/ebooks.rs` (sniffing, KEPUB, FB2), `crates/wordperch-library/src/catalog/text.rs` (formats); preparing in `crates/wordperch-conformance/src/suite/prepare.rs`. |
| `EnrichmentWorkflowTest` | 10 | partial | Jobs, schedules, fields and bundles in `crates/wordperch-conformance/src/suite/metadata.rs`, `crates/wordperch-study/src/bundle.rs` and `src/metadata.rs`. Region time zones in `crates/wordperch-study/tests/schedule_zones.rs` (S5i). Batch and schedule creation without a provider are Kotlin's. The worker cases with a local model are retired (#271). |
| `EpubTest` | 2 | ported | `crates/wordperch-content/tests/vectors.rs` (`every_epub_reads_as_kotlin_reads_it`) and `tests/epub_fuzz.rs`. |
| `ExplainQualityTest` | 8 | partial | Explanations checked through `crates/wordperch-intelligence/tests/study_vectors.rs` and `src/providers/formats.rs`, but not the test's fixed examples. The pinned local-model sample is retired (#271). |
| `FontFilesTest` | 4 | ported | `crates/wordperch-content/tests/vectors.rs` (`fonts_are_checked_and_normalised_as_kotlin_does`), `src/fonts/woff.rs`, `src/fonts/woff2.rs`. |
| `FormatVectorsTest` | 11 | ported | `crates/wordperch-content/tests/vectors.rs` and `tests/vectors/*.rs` read `tests/fixtures/formats/`. |
| `FrontDoorTest` | 33 | dropped | Kotlin-only: the child's `WORDPERCH_KOTLIN_OFF` switches, boot ID and `/internal/invalidate`. Rust's half is in `crates/wordperch-server/src/main.rs`. |
| `HarnessImagesTest` | 3 | ported | `crates/wordperch-agents/tests/vectors.rs` (`recipes_match_kotlins_vectors`). |
| `HighlightsRouteTest` | 1 | conformance | `crates/wordperch-conformance/src/suite/annotations.rs` (highlights searched and exported). |
| `HighlightsTest` | 5 | conformance | `crates/wordperch-conformance/src/suite/annotations.rs`; tags, cells and filters in `crates/wordperch-library/src/highlights.rs`. |
| `HomeEditionsTest` | 11 | to port (S5a) | Home editions are Kotlin's. |
| `HomeRouteTest` | 1 | to port (S5a) | Home is Kotlin's. |
| `HomeShelvesTest` | 14 | to port (S5a) | Home rows are Kotlin's. |
| `HouseholdReadersTest` | 3 | conformance | `crates/wordperch-conformance/src/suite/admission.rs`, `crates/wordperch-conformance/src/suite/pairing.rs`; units in `crates/wordperch-accounts/tests/sessions.rs`. |
| `HouseholdSetupTest` | 1 | conformance | `crates/wordperch-conformance/src/suite/library.rs`, `crates/wordperch-conformance/src/suite/recovery.rs`; `crates/wordperch-accounts/tests/sessions.rs` (`setup_tracks_the_household`). |
| `InstallationTest` | 4 | partial | Claims, recovery and the attempt budget in `crates/wordperch-accounts/tests/sessions.rs`; writes in `crates/wordperch-store/src/store.rs`. `/health/ready` is the front door's (slice S3b), compared in `crates/wordperch-conformance/src/suite/fallback.rs`. A full database is not tested in Rust. |
| `IntelligenceAccessTest` | 20 | partial | Model settings, grants and dispatch in `crates/wordperch-conformance/src/suite/studying.rs`, `crates/wordperch-conformance/src/suite/ask.rs` and `crates/wordperch-intelligence/tests/study.rs`. Local-model access and cache cases are retired (#271). Both restore cases (local-model grants dropped from a version 48 snapshot, unfinished runs ended as `unknown`) in `crates/wordperch-store/tests/snapshot.rs` (slice S2a). The version 48 upgrade and erase cases are not ported. |
| `IntelligenceUsageTest` | 9 | ported | `crates/wordperch-intelligence/src/usage.rs`, `src/gate.rs` and `src/generation.rs` through `tests/tasks.rs` and `tests/providers_readers.rs`; views in `crates/wordperch-conformance/src/suite/ai_settings.rs`. The local-work limit is retired (#271). |
| `InterruptedJobTest` | 3 | partial | A stopped backup leaves nothing in `crates/wordperch-store/tests/snapshot.rs`. A sync or PDF page job killed midway and resumed is not tested in Rust. |
| `InterruptedMigrationTest` | 1 | ported | `crates/wordperch-store/tests/interrupted.rs` (slice S1): a process stopped at the end of every migration, and after the first statement and before the commit of each one outside a transaction, then started again. `tests/integration/kotlin_reopen.py` also kills the front door and the Kotlin server mid-upgrade and starts the other. |
| `JobsTest` | 10 | ported | `crates/wordperch-jobs/tests/queue.rs` names it. |
| `KavitaCatalogTest` | 7 | ported | `crates/wordperch-kavita/tests/library_contract.rs` (writer and collection filters), `crates/wordperch-kavita/src/catalog.rs` (reading order), `src/setup.rs` (titles). |
| `KavitaKeysInVaultTest` | 2 | partly ported (S8d) | The move at start (the first test): `crates/wordperch-accounts/tests/sessions.rs` (a key Kotlin sealed, one Rust sealed, one that doesn't open) and `api::served` tests (only once the library is served). |
| `KavitaLoginTest` | 3 | ported | `crates/wordperch-kavita/tests/library_contract.rs` (`passwords_are_exchanged_only_when_declared`); `crates/wordperch-conformance/src/suite/admission.rs`. |
| `KavitaPlaceTest` | 5 | ported | `crates/wordperch-domain/tests/reading_rules.rs` (`kavitas_place_matches_kotlin`) and `crates/wordperch-kavita/src/time.rs`. |
| `LargeLibraryBenchmarkTest` | 1 | to port (S4) | Rust has no large-library budget test. |
| `LargeLibraryShelfTest` | 5 | partial | Orders and search in `crates/wordperch-library/src/catalog/query.rs` and `crates/wordperch-conformance/src/suite/catalog.rs`. Paging while books change and reusing a reopened book's copy are not tested in Rust. |
| `LendingTest` | 4 | partial | Loans in `crates/wordperch-library/tests/loans.rs`; routes in `crates/wordperch-conformance/src/suite/books.rs`, `crates/wordperch-conformance/src/suite/annotations.rs`. Opening a lent copy through the lender's access is Kotlin's. |
| `LibrariesAdminTest` | 3 | conformance | `crates/wordperch-conformance/src/suite/owner.rs` (libraries, works and decisions, readers' accounts). |
| `LibraryMembersMigrationTest` | 2 | partial | `crates/wordperch-store/tests/data_migrations.rs` (slice S1): the V62 upgrade, and a library's key and place. Replacing the source past libraries without a generation (Kotlin's `installSource`) has no Rust code yet. |
| `LibraryProviderFlowTest` | 3 | ported | `crates/wordperch-kavita/tests/library_contract.rs` and `crates/wordperch-plugins/tests/library_contract.rs` (M9 mapped it to the kit's Kavita run). |
| `LibrarySecretsTest` | 1 | ported | `crates/wordperch-crypto/tests/vectors.rs` (`encryption_round_trips_and_refuses_tampering`, `key_files_are_written_and_read_as_kotlin_requires`). |
| `LibrarySourceTest` | 1 | partial | The V8 upgrade in `crates/wordperch-store/tests/data_migrations.rs` (slice S1). The source replacement review that follows (Kotlin's `recordReplacement`, `finishReplacement`) has no Rust code yet. |
| `LocalReadingProviderTest` | 2 | dropped | Retired feature (#271): the local model provider's study prompts. |
| `MarkupTest` | 3 | ported | `crates/wordperch-content/tests/vectors.rs` (EPUB markup); pictures served in `crates/wordperch-conformance/src/suite/stored.rs`, `crates/wordperch-conformance/src/suite/prepare.rs`. |
| `McpVectorsTest` | 1 | ported | `crates/wordperch-mcp/tests/vectors.rs` reads `tests/fixtures/intelligence/mcp.json`. |
| `ModelReviewTest` | 2 | dropped | Retired feature (#271): reviews rate local Ollama models. |
| `NoHostProcessTest` | 1 | ported | A lint in `cargo xtask deps-check` (`xtask/src/processes.rs`). |
| `NoteCarryOverTest` | 7 | ported | `crates/wordperch-domain/tests/reading_rules.rs` (anchors, edition map), `crates/wordperch-library/src/notes.rs`, `crates/wordperch-reading/tests/prepared.rs`; `crates/wordperch-conformance/src/suite/annotations.rs`. |
| `NoteDraftTest` | 2 | partial | Drafts in `crates/wordperch-conformance/src/suite/books.rs`, `crates/wordperch-conformance/src/suite/annotations.rs`. Forgetting a book (`DELETE /me/books/{id}`) is Kotlin's. |
| `NoteSuggestionsTest` | 5 | conformance | `crates/wordperch-conformance/src/suite/annotations.rs`; tags and mentions in `crates/wordperch-library/src/suggestions.rs`. |
| `OfflineCopiesTest` | 6 | partial | Offline reading, grace period and eviction in `crates/wordperch-reading/tests/position.rs`, `tests/prepared.rs`, `crates/wordperch-conformance/src/suite/reading.rs`, `crates/wordperch-conformance/src/suite/prepare.rs`. Refetching a changed original, preparing the next in a series and the owner's cap are not tested in Rust. |
| `OidcOwnerSetupTest` | 6 | partial | Provider settings, linking and groups in `crates/wordperch-conformance/src/suite/oidc.rs` and `crates/wordperch-accounts/src/oidc/tests.rs`. `GET /auth/methods` and the owner's `admin/readers/{id}` sign-in and permission routes are Kotlin's. |
| `OllamaProviderContractTest` | 8 | dropped | Retired feature (#271): the local Ollama provider. |
| `OpdsTest` | 6 | conformance | `crates/wordperch-conformance/src/suite/opds.rs`, `crates/wordperch-conformance/src/suite/study.rs` (reading-app passwords); feeds in `crates/wordperch-opds/tests/vectors.rs`. |
| `OpdsVectorsTest` | 1 | ported | `crates/wordperch-opds/tests/vectors.rs` reads `tests/fixtures/opds/vectors.json`. |
| `OpenAiKeyProviderTest` | 10 | dropped | OpenAI keys were not ported, as decided in M8. |
| `OpenCodeAllowlistLiveTest` | 1 | dropped | A Kotlin live lab (D15), and OpenCode's tools container was not ported (M8). |
| `OpenCodeAllowlistTest` | 5 | dropped | OpenCode's tools container was not ported, as decided in M8. |
| `OpenCodeLiveTest` | 1 | dropped | A Kotlin live lab (D15), archived with Kotlin. |
| `OpenCodeProviderTest` | 9 | ported | `crates/wordperch-intelligence/tests/providers_opencode.rs` names it; settings in `src/settings.rs`. |
| `OpenRouterModelsTest` | 3 | ported | `crates/wordperch-intelligence/src/openrouter.rs`, `src/catalog.rs` and `tests/vectors.rs` (`openrouter_list_reads_as_kotlin_reads_it`). |
| `OpenRouterProviderTest` | 19 | ported | `crates/wordperch-intelligence/tests/providers_router.rs` names it. The in-process run was not ported (M8); readers' tasks run through OpenCode in `providers_opencode.rs` and `provider_contract.rs`. |
| `OpenUiVectorsTest` | 2 | ported | `crates/wordperch-openui/tests/vectors.rs` reads `tests/fixtures/openui/vectors.json`. |
| `PaidComparisonTest` | 7 | ported | `crates/wordperch-intelligence/tests/study.rs` (`a_comparison_is_priced_confirmed_and_named_on_its_receipt`), `crates/wordperch-http/src/api/study_ops/mod.rs`; `crates/wordperch-conformance/src/suite/studying.rs`. |
| `PdfLibraryTest` | 3 | ported | `crates/wordperch-content/tests/vectors/pdf.rs`, `crates/wordperch-content-helper/tests/pdf.rs`; `crates/wordperch-conformance/src/suite/prepare.rs`. |
| `PdfRollbackTest` | 4 | ported | Rust's write-through to `-1` in `crates/wordperch-reading/tests/prepared.rs` and `crates/wordperch-content/tests/vectors/pdf.rs`. The Kotlin test checks the rollback build and stays with the archive. |
| `PdfTest` | 9 | ported | `crates/wordperch-content/src/pdf/mod.rs`, `src/pdf/strip.rs`, `tests/vectors/pdf.rs`, `crates/wordperch-content-helper/tests/pdf.rs`. |
| `PluginRegistryTest` | 8 | ported | `crates/wordperch-plugins/tests/registry.rs`, `tests/registry_host.rs`, `tests/hooks.rs`; `crates/wordperch-conformance/src/suite/plugins.rs`. |
| `PluginServerTest` | 1 | ported | `crates/wordperch-plugins/tests/host.rs` and `tests/fixtures.rs` (changes without a restart), on Wasm. |
| `PluginVectorsTest` | 3 | ported | `crates/wordperch-plugins/src/view.rs`, `src/state.rs`, `src/registry/wire.rs` and `tests/signing.rs` read its fixtures. |
| `PluginViewsTest` | 3 | ported | `crates/wordperch-plugins/tests/fixtures.rs` (`the_view_labs_views_answer_as_the_jars`); `crates/wordperch-conformance/src/suite/plugins.rs`. |
| `PreparedStudyTest` | 17 | ported | `crates/wordperch-intelligence/tests/study.rs` (tickets, rounds, saved paragraphs), `crates/wordperch-http/src/api/prepare/internal.rs` (forgetting study); `crates/wordperch-conformance/src/suite/studying.rs`. |
| `PreviewSwitchTest` | 3 | dropped | Retired feature: the voice-bookmark lab's preview switch (`WORDPERCH_VOICE_TRIAL`). |
| `ProviderBoundaryTest` | 2 | dropped | Retired feature (#271): the local-or-remote provider registry and local summaries. |
| `ProviderContractsTest` | 4 | ported | `crates/wordperch-intelligence/tests/provider_contract.rs` and `crates/wordperch-testkit/tests/provider_contract.rs`. |
| `ProviderReceiptTest` | 11 | ported | `crates/wordperch-intelligence/tests/tasks.rs` (the gate), `tests/providers_readers.rs` (`a_task_settles_its_receipt_as_it_ended`), `src/generation.rs`. |
| `ProviderSessionsTest` | 6 | ported | `crates/wordperch-accounts/tests/oidc_sessions.rs`; back-channel logout in `crates/wordperch-conformance/src/suite/oidc.rs`. |
| `PushDevicesTest` | 5 | ported | `crates/wordperch-notify/src/push.rs`, `crates/wordperch-crypto/tests/webpush.rs`; `crates/wordperch-conformance/src/suite/push.rs`. |
| `QualifiedIdRoutingTest` | 1 | to port (S3c) | Rust decodes `{id}` segments (`crates/wordperch-http/src/api/mod.rs`) but no test reads an encoded `@key/id`. |
| `ReaderAccountTest` | 11 | partial | Settings, export, Inbox and sessions in `crates/wordperch-reading/tests/account.rs`, `tests/export.rs`, `tests/inbox.rs`, `crates/wordperch-accounts/tests/sessions.rs`, `crates/wordperch-conformance/src/suite/settings.rs`, `crates/wordperch-conformance/src/suite/books.rs`. Forgetting a book and deleting a profile are Kotlin's. |
| `ReaderArchiveTest` | 2 | to port (S5e) | The export half is in `crates/wordperch-reading/tests/export.rs`; import (`POST /me/import`) is Kotlin's. |
| `ReaderBookmarksTest` | 2 | conformance | `crates/wordperch-conformance/src/suite/books.rs`, `crates/wordperch-conformance/src/suite/annotations.rs`; `crates/wordperch-library/src/bookmarks.rs`. |
| `ReaderFailureStatusTest` | 3 | to port (S3d) | `crates/wordperch-http/src/api/failure.rs` maps codes but has no test of every code. |
| `ReaderFontsTest` | 1 | conformance | `crates/wordperch-conformance/src/suite/settings.rs` (the reader's fonts). |
| `ReaderInvitationTest` | 1 | ported | `crates/wordperch-accounts/tests/sessions.rs` (`invitations_admit_one_account_each`); `crates/wordperch-conformance/src/suite/admission.rs`. |
| `ReaderNotesTest` | 4 | conformance | `crates/wordperch-conformance/src/suite/books.rs`, `crates/wordperch-conformance/src/suite/annotations.rs`; `crates/wordperch-library/src/notebook.rs`. |
| `ReaderOpenCodeTest` | 11 | ported | `crates/wordperch-intelligence/tests/providers_opencode.rs`, `tests/models.rs`, `src/settings.rs`; `crates/wordperch-conformance/src/suite/ai_settings.rs`, `crates/wordperch-conformance/src/suite/ai_accounts.rs`, `crates/wordperch-conformance/src/suite/ai_tasks.rs`. |
| `ReaderRateLimitTest` | 1 | conformance | `crates/wordperch-conformance/src/suite/limits.rs`; `crates/wordperch-http/src/api/limit.rs`. |
| `ReaderSignInTest` | 7 | partial | Provider sign-in in `crates/wordperch-accounts/src/oidc/tests.rs` and `crates/wordperch-conformance/src/suite/oidc.rs`. Per-reader permissions and deleting a profile are Kotlin's. |
| `ReadingBlocksTest` | 1 | ported | `crates/wordperch-content/tests/vectors.rs` (`every_books_blocks_are_cut_as_kotlin_cuts_them`), `crates/wordperch-reading/src/edition.rs`. |
| `ReadingEvidenceTest` | 4 | ported | `crates/wordperch-domain/tests/reading_rules.rs` (evidence writer, reach); `crates/wordperch-conformance/src/suite/leases.rs`. |
| `ReadingLoadTest` | 1 | dropped | A manual load run (`WORDPERCH_READING_LOAD_SECONDS`) of Kotlin's store with local study workers (#271). |
| `ReadingPlannerTest` | 3 | ported | `crates/wordperch-intelligence/tests/ask_vectors.rs` (plans) and `crates/wordperch-mcp/tests/vectors.rs` (chapter tools). |
| `ReadingRuleVectorsTest` | 6 | ported | `crates/wordperch-domain/tests/reading_rules.rs` reads `tests/fixtures/reading-rules/`. |
| `ReadingStatsTest` | 5 | partial | Batches, goals and zones in `crates/wordperch-reading/tests/account.rs` and `src/stats.rs`; `crates/wordperch-conformance/src/suite/settings.rs`. Region time zones in `crates/wordperch-domain/tests/zone_vectors.rs` and `account.rs` (S5i). Import and deletion are Kotlin's. |
| `ReadingStudyTest` | 8 | ported | `crates/wordperch-intelligence/tests/study.rs` names it; `tests/study_vectors.rs`. |
| `RecapTimelineTest` | 7 | ported | Sittings, scopes and chapter titles in `crates/wordperch-domain/tests/assistant_vectors.rs`; recap lines in `crates/wordperch-intelligence/tests/study_vectors.rs`. |
| `RelayTest` | 2 | ported | `crates/wordperch-server/tests/relay.rs` and `wordperch_notify::apns`'s tests (slice S2c). |
| `ReleaseNotesTest` | 3 | ported | `crates/wordperch-http/src/release.rs`; the build version in `crates/wordperch-conformance/src/suite/principals.rs`. |
| `RouteTreeVectorsTest` | 1 | ported | `crates/wordperch-http/src/api/fallback/tree/tests.rs` reads its `kotlin-routes.txt`, Ktor's routing tree (slice S3b). |
| `SandboxVectorsTest` | 1 | ported | `crates/wordperch-agents/tests/vectors.rs` and `tests/runtime.rs` read `tests/fixtures/intelligence/sandbox.json`. |
| `SearchSpellingTest` | 2 | to port (S5b) | Search is Kotlin's. |
| `SeriesVolumesTest` | 3 | partial | Missing volumes in `crates/wordperch-http/src/api/browse.rs` and `crates/wordperch-conformance/src/suite/catalog.rs`. Reading on to the next volume is Kotlin's. |
| `SeveralLibrariesFlowTest` | 4 | partial | Other libraries and accounts in `crates/wordperch-conformance/src/suite/owner.rs`; text IDs in `crates/wordperch-testkit/tests/library_contract.rs`. Reading every library's catalogue is Kotlin's. |
| `SharedReadingTest` | 1 | ported | `crates/wordperch-domain/tests/reading_rules.rs` (shared), `crates/wordperch-reading/tests/position.rs` (leases); `crates/wordperch-conformance/src/suite/leases.rs`. |
| `ShelvesTest` | 4 | partial | Collections and smart shelves in `crates/wordperch-library/src/shelves.rs` and `crates/wordperch-conformance/src/suite/settings.rs`. Import is Kotlin's. |
| `ShowcaseTest` | 4 | ported | `crates/wordperch-library/src/showcase.rs`; `crates/wordperch-conformance/src/suite/covers.rs`. |
| `StudyComparisonTest` | 7 | ported | `crates/wordperch-intelligence/tests/study.rs`, `crates/wordperch-http/src/api/study_ops/mod.rs`; `crates/wordperch-conformance/src/suite/studying.rs`. |
| `StudyJobTest` | 1 | dropped | Retired feature (#271): local study jobs. |
| `StudyQualityReplayTest` | 3 | partial | Kept and dropped lines in `crates/wordperch-intelligence/tests/study_vectors.rs`. The replay pack (`tests/fixtures/study-quality.json`) is not checked in Rust. |
| `StudyVectorsTest` | 1 | ported | `crates/wordperch-intelligence/tests/study_vectors.rs` reads `tests/fixtures/assistant/study.json`. |
| `TaskStreamVectorsTest` | 1 | ported | `crates/wordperch-intelligence/tests/vectors.rs` reads `tests/fixtures/intelligence/stream.json`. |
| `UpgradeContinuityTest` | 5 | ported | `crates/wordperch-store/tests/continuity.rs` (slice S1, the walk in `tests/common/readers.rs`): every table checked or explained, every migration keeps readers' data and makes the schema of `tests/fixtures/store/schema.json`, an older build refuses a newer database and changes nothing; an older build opening its own schema in `crates/wordperch-store/tests/migrate.rs`. Restoring at the newest schema in `continuity.rs` and an older build refusing a newer snapshot in `snapshot.rs` (slice S2a). |
| `VoiceBookmarksTest` | 8 | dropped | Retired feature: voice-bookmark lab operations. Deleted with them in slice S5h. |
| `WebAppServingTest` | 4 | ported | Types, caching and precompressed files in `crates/wordperch-http/src/reader.rs`; refusing legacy, incomplete or Playground bundles at start in its `startup_rejects_legacy_or_incomplete_web_bundles` and `rejects_playground_and_incomplete_flutter_builds` (slice S3b). |
| `WebPushTest` | 4 | ported | `crates/wordperch-crypto/src/webpush.rs` (same cases) and `tests/webpush.rs`. |
| `WordLookupTest` | 6 | ported | `crates/wordperch-intelligence/tests/ask_vectors.rs` (words with and without a model or dictionary); `crates/wordperch-conformance/src/suite/ask.rs`. |
| `WorkCopyMigrationTest` | 2 | partial | The V55 upgrade in `crates/wordperch-store/tests/data_migrations.rs` (slice S1). Provider IDs that are not numbers, through Kotlin's `Copies`, are not tested in Rust (`crates/wordperch-library/src/copies.rs`). |
| `WorkMatchingTest` | 6 | partial | Matching in `crates/wordperch-library/src/matching.rs`; splits in `crates/wordperch-conformance/src/suite/owner.rs`. Reading the second library's copy when the first is hidden is Kotlin's. |
| `WritesSinceTest` | 3 | ported | `crates/wordperch-store/tests/writes_since.rs` (slice S2b), on the walk in `tests/common/readers.rs`, with the refusals and a refused row added; `tests/integration/writes_since.py` imports each server's export with the other. The rollback restores with `snapshot::restore` (S2a). |
| `XrayTest` | 4 | ported | `crates/wordperch-domain/tests/assistant_vectors.rs` (index), `crates/wordperch-intelligence/tests/ask_vectors.rs` (person view); `crates/wordperch-conformance/src/suite/assistant.rs`. |
| `ZoneVectorsTest` | 1 | ported | Its vectors (`tests/fixtures/time/zones.json`) in `crates/wordperch-domain/tests/zone_vectors.rs` (names, instants, sweeps; `Africa/Casablanca` skipped, its rules changed after tzdb 2026b) and `crates/wordperch-study/tests/schedule_zones.rs` (all 371 schedules), slice S5i. |
| `install/FlywayHistoryFixtureTest` | 4 | ported | `crates/wordperch-store/tests/kotlin_fixtures.rs` reads `tests/fixtures/store/`: the history rows, Flyway's history table and rows (`flyway-table.json`), the schema after every migration (`schema.json`) and the connection settings. |

## Gaps by slice

Each slice must port these classes, or the named part of a **partial** row.

- **S1**: `CardReviewTest`, `IntelligenceAccessTest` (partial: the version 48 upgrade), `LibraryMembersMigrationTest` (partial), `LibrarySourceTest` (partial), `WorkCopyMigrationTest` (partial). The migrations themselves are ported; these need the library and Intelligence code they call.
- **S2d**: `AgentImagesTest` (partial).
- **S3a**: `ApiKeysTest`.
- **S3c**: `QualifiedIdRoutingTest`.
- **S3d**: `InstallationTest` (partial), `ReaderFailureStatusTest`.
- **S4**: `CatalogTest` (partial), `InterruptedJobTest` (partial), `LargeLibraryBenchmarkTest`, `LargeLibraryShelfTest` (partial), `LendingTest` (partial), `OfflineCopiesTest` (partial), `SeveralLibrariesFlowTest` (partial), `WorkMatchingTest` (partial).
- **S5a**: `HomeEditionsTest`, `HomeRouteTest`, `HomeShelvesTest`.
- **S5b**: `SearchSpellingTest`.
- **S5c**: `ComicTest` (partial), `DisplayCinemaTest`, `SeriesVolumesTest` (partial).
- **S5d**: `OidcOwnerSetupTest` (partial), `ReaderSignInTest` (partial).
- **S5e**: `CredentialVaultTest` (partial), `IntelligenceAccessTest` (partial), `NoteDraftTest` (partial), `ReaderAccountTest` (partial), `ReaderArchiveTest`, `ReaderSignInTest` (partial), `ReadingStatsTest` (partial), `ShelvesTest` (partial).
- **S5g**: `EnrichmentWorkflowTest` (partial).
- **S5i**: `AssistantNotebookTest` (partial): #272 fixed after the cutover, in Rust only.
- **S6**: `ChatQualityTest` (partial), `ExplainQualityTest` (partial), `StudyQualityReplayTest` (partial).

S1b has no Kotlin test class: the statement-prepare check is new. No Kotlin test class calls `read-to-place`, so S5c needs a new Rust test or an S6 recording for it.

S6 also takes over every **conformance** row. The quality packs (`ChatQualityTest`, `StudyQualityReplayTest`, `ExplainQualityTest`) have no route to record, so S6 should add their fixtures to the Rust vectors (`ask_vectors.rs`, `study_vectors.rs`) before Kotlin is archived.
