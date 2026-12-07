# WordPerch 2.0 implementation plan

Start with one household, one unmodified Kavita instance and two readers who can see different books. From a clean Docker host, an operator must be able to start WordPerch, connect Kavita, open the reader over their own tailnet, and resume a verified EPUB on a second device. The same release must work when Compose also supplies Kavita. No WordPerch-operated service participates in that journey.

This directory is the implementation brief on `v2.0`. Its baseline is [main at da09aca](https://github.com/StevenBuglione/wordperch/commit/da09aca9faae7f30a82599a149cb63c13997bbe0), inspected December 7, 2026. The contracts, tasks, commands labeled **target** and release gates describe work to build. A passing baseline test, an upstream feature or a proposed architecture does not certify a v2 capability. Record tested releases and actual results alongside the implementation.

For implemented work, verification results and the next packet, see the [implementation status](IMPLEMENTATION_STATUS.md).

## How to use this plan

| Read | What the engineer should take away |
| --- | --- |
| [Architecture and adoption](01-architecture-adoption.md) | Ownership of upstream and WordPerch data, component boundaries, new code locations, build-versus-adopt decisions and research gates. |
| [Server, Kavita and data](02-server-library-data.md) | Upstream calls to prove, identity, access, locator and session semantics, persistence, conflicts and historical records. |
| [Metadata and official harnesses](03-metadata-harness.md) | Web selection, schedules, edition preparation, spoiler-safe publishing, correction/import contracts, provider isolation and the T3 Code evaluation. |
| [Clients and devices](04-clients-devices.md) | TypeScript UI and native responsibilities, device onboarding, offline migration, supported transports and physical acceptance. |
| [Installation and operations](05-install-operations.md) | Compose combinations, Tailscale setup, maintenance, backups, pinned release manifests, optional updates and rollback. |
| [Delivery and verification](06-delivery-verification.md) | Ordered work packets, fixture lab, v1 cutover, CI commands, measurable release criteria and evidence a reviewer can reproduce. |
| [Assistant and notebook](07-assistant-notebook.md) | The end-to-end voice, TV, note and audio journey, permitted actions, receipts, retention and recovery. |

For the **first implementation PR**, start at WP-00 and the high-risk probes in WP-01 in the [delivery plan](06-delivery-verification.md). Generate a fictional edition, a changed edition and two Kavita users. Save the clean-install transcript, upstream contract responses with credentials removed, read-location vectors and a failing cross-user fixture before converting a production feature. Then deliver the web reading slice through a real stock Kavita. Keep the existing reader runnable throughout the migration.

## Product commitments and where to prove them

| Commitment | Acceptance evidence |
| --- | --- |
| Adopt open-source services with supported install and update paths. Kavita is the reference library. | Identical browsing, permission and download tests pass for existing and Compose-managed Kavita. An externally managed service is updated by its owner. G1, G2, G8. |
| One self-hosted WordPerch server coordinates clients and determines available features. | Changing a provider, device grant or source permission changes both discovery and execution. A fresh server operates without contacting a WordPerch cloud. G2, G4, G7. |
| Keep canonical catalog data in Kavita and preserve WordPerch's exact reading experience. | Exact word resume, separate confirmed read scope and edition-change behavior agree across runtimes. Two readers retain separate positions, notes and credentials. G2, G3. |
| Kotlin/JVM server, shared Kotlin Multiplatform logic, reusable TypeScript UI and design tokens, native platform integrations. | Golden vectors agree across JVM, JavaScript and claimed native targets. One server URL connects production web, iPhone and TV. Glasses distribution has a separately documented gate. G3, G5. |
| Web users explicitly select one or multiple books and run now or on a schedule. | One logical job per selected edition and recipe, restart-safe scheduling, scope-filtered results, protected edits, portable export and import. G4. |
| Adopt a provider's official harness where it fits. Shared or personal credentials stay with their owner. | A local-only profile works, every advertised adapter passes isolation and authorization tests, and requests record their selected provider. G4, G7. |
| Pin builds and optionally apply verified releases from GitHub. | Defaults stay pinned across restarts. An opted-in host verifies a manifest, performs a restorable upgrade and recovers from failure. G8. |
| Preserve existing owners' data and useful device experiences. | V1 runs against its original data until cutover. A dry run accounts for each asset. Notes, progress and preserved conflicts survive restore. Hardware evidence identifies exact builds and transport. G5, G6, G8. |

G1–G8 are defined in [Delivery and verification](06-delivery-verification.md). The default server product is installable independently of buying glasses, setting up AI, configuring a voice model or owning a TV. Release material must state which optional capabilities passed on which devices. Any failure in tenant isolation, spoiler disclosure, migration reconciliation or recoverable upgrades blocks the affected release as specified there.
