# WordPerch server

[Main.kt](src/main/kotlin/wordperch/server/Main.kt) is the entry point for the Ktor server, maintenance commands and optional notification relay. The application serves the production Kotlin/Wasm reader at `/reader/` and the [v2 API](../../contracts/v2/setup.openapi.json) under `/api/v2/`. Both can be mounted beneath a configured base path.

| Concern | Source |
| --- | --- |
| Installation, owner and HTTP behavior | [install](src/main/kotlin/wordperch/server/install), [admin](src/main/kotlin/wordperch/server/admin), [http](src/main/kotlin/wordperch/server/http) |
| OpenID Connect sign-in and per-reader permissions | [auth](src/main/kotlin/wordperch/server/auth) |
| Reader sessions, Kavita permissions, catalog, and EPUB, [PDF](../../docs/v2.0/platform/pdf-reading.md) and [comic](../../docs/v2.0/platform/comic-reading.md) import | [library](src/main/kotlin/wordperch/server/library), [content](src/main/kotlin/wordperch/server/content), [metadata](src/main/kotlin/wordperch/server/metadata) |
| Positions, notes, study and paired TV sessions | [reading](src/main/kotlin/wordperch/server/reading), [study](src/main/kotlin/wordperch/server/study), [display](src/main/kotlin/wordperch/server/display) |
| Ask, Intelligence and provider calls | [assistant](src/main/kotlin/wordperch/server/assistant), [intelligence](src/main/kotlin/wordperch/server/intelligence), [providers](src/main/kotlin/wordperch/server/providers) |
| Integration points | [plugins](src/main/kotlin/wordperch/server/plugins), [push](src/main/kotlin/wordperch/server/push) |
| Library providers | [contract](../../docs/v2.0/platform/library-provider.md), [Kavita provider](../../plugins/kavita), [native protocol](../../docs/v2.0/platform/library-protocol.md) and its [client](../../plugins/library-protocol) |
| Other reading apps over OPDS, with per-reader app passwords | [opds](src/main/kotlin/wordperch/server/opds), [passwords](src/main/kotlin/wordperch/server/library/ReadingApps.kt), [decision record](../../docs/v2.0/platform/opds.md) |
| Readers' own AI agents over MCP, with per-reader agent tokens | [mcp](src/main/kotlin/wordperch/server/mcp/Mcp.kt), [tokens](src/main/kotlin/wordperch/server/library/AgentTokens.kt), [decision record](../../docs/v2.0/platform/mcp.md), [connecting an app](../../docs/v2.0/platform/mcp-clients.md) |
| Readers' automations: typed events, the outbox, and the Markdown, webhook, Readwise and plugin hook targets | [automation](src/main/kotlin/wordperch/server/automation), [decision record](../../docs/v2.0/platform/automations.md) |
| Home's curated rows: each reader's own, and the household edition's themed rows with the owner's controls | [reader rules](src/main/kotlin/wordperch/server/library/HomeShelves.kt), [calendar](src/main/kotlin/wordperch/server/library/HomeCalendar.kt), [editions](src/main/kotlin/wordperch/server/library/HomeEditions.kt), [decision record](../../docs/v2.0/platform/home-rows.md) |
| Plugin views: settings pages, book cards and reader entries drawn from data, with actions that run on the server | [PluginRoutes](src/main/kotlin/wordperch/server/plugins/PluginRoutes.kt), [catalog](../../plugins/api/src/main/kotlin/wordperch/plugin/api/ViewNode.kt), [decision record](../../docs/v2.0/platform/plugin-ui.md) |
| Plugins from signed registries, approved by the owner and turned on by each reader | [registries](src/main/kotlin/wordperch/server/plugins/PluginRegistries.kt), [decision record](../../docs/v2.0/platform/plugin-registry.md), [publisher guide](../../docs/v2.0/platform/plugin-publishing.md), [signing tool](../../tools/plugins/SignPluginPackage.java) |
| Lending a book to another reader: loans, renewals, recalls and the owner's switch | [Loans](src/main/kotlin/wordperch/server/library/Loans.kt), [Library](src/main/kotlin/wordperch/server/library/Library.kt), [decision record](../../docs/v2.0/platform/lending.md) |
| Reading while the library is down: offline access, prepared originals under the owner's cap | [OfflineCopies](src/main/kotlin/wordperch/server/library/OfflineCopies.kt), [Library](src/main/kotlin/wordperch/server/library/Library.kt), [decision record](../../docs/v2.0/platform/offline.md) |
| Reading statistics, goals and finish history, from confirmed reading | [ReadingStatsStore](src/main/kotlin/wordperch/server/reading/ReadingStatsStore.kt), [decision record](../../docs/v2.0/platform/reading-stats.md) |
| Readers' secrets: library accounts and AI keys | [vault](src/main/kotlin/wordperch/server/vault), [decision record](../../docs/v2.0/platform/credential-vault.md) |
| Database backup and restore | [ops](src/main/kotlin/wordperch/server/ops) |

Preserve reader and edition scope across routes and storage. The [shared core](../../shared/core) defines the reading anchors and study types used by both sides of the API. Add a migration to [the schema history](src/main/resources/db/migration) for a persistent change. Keep applied migrations unchanged. Older libraries can contain imported vault notes and receipts. The notebook still reads those notes and account deletion must clean up their records.

Run `./gradlew :services:server:test :services:server:installDist`. [Server tests](src/test/kotlin/wordperch/server) run on the JVM. The installed command is `services/server/build/install/wordperch/bin/wordperch`. Use the [sample stack](../../docs/contributing/README.md#run-a-sample-library) for a local browser and Kavita, or [Compose](../../deploy/README.md) for an isolated installation.
