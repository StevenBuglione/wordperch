# Implementation sequence, migration and release evidence

## How to work a packet

Branch implementation work from the reviewed `v2.0` plan. Keep the current app buildable while replacing one user journey at a time. Each PR lists its packet ID, linked contracts/fixtures, state it reads and writes, compatibility impact, test commands and evidence. Contract changes update the Kotlin and TypeScript fixtures together. No production data, beta signing credentials, personal OPDS URLs, private books or captured user conversations belong in the test suite. Open follow-up work with a failed fixture, owner and reproduction when a dependency does not meet a research gate.

To close a packet, demonstrate through the normal product entry point the happy path, an unavailable dependency, permission denial, and an interrupted or repeated mutation where applicable. Include schema/upgrade behavior, operator-visible recovery, automated verification and a run log for anything that needs hardware. A mocked handler is adequate for logic coverage. The stock-image, fresh-host and physical claims have separate gates.

## Ordered work packets

IDs are stable work references, not time estimates. A packet can be several small PRs ending in its named acceptance demonstration. An agent should pick the earliest packet with satisfied dependencies. Independent packets can proceed against the same versioned fixtures and contracts.

| Packet | Depends on | Changes to land | Exit demonstration |
| --- | --- | --- | --- |
| WP-00 • Capture the baseline | — | Add synthetic fixture generator and expected hashes/positions, v1 tests, export inventory and parity ledger. Add branch CI for pushes to `v2.0` and PRs targeting it. Freeze Gradle/npm/tool versions and agree layout from [architecture](01-architecture-adoption.md). | Current TypeScript, Python, Android and iOS entry points run on their respective workers. Produce a baseline record with versions. Distinguish ledger history from fresh results. |
| WP-01 • Prove adoption boundaries | 00 | Parallel experiments for stock Kavita auth/catalog/acquisition/coarse sync, KMP locators across JVM and JS, Even provisionability, durable SQLite scheduling, provider/harness isolation and backup/rollback. Add one pass/fail decision record per candidate. | At least two different Kavita grants and a denied download exercised on the candidate image. Publish tag, immutable digest, architecture, schema hash and repro. Identify the exact fallback for failed optional probes. |
| WP-02 • Boot a self-hosted server | 00 and the image evidence from 01 | Add JVM/Ktor app, local volumes, versioned migrations/locking, bootstrap claim, static web shell, local probes, Compose base/managed Kavita and private network modes. Wire generated contracts. | A second tailnet client reaches the web entry on a freshly installed host. A missing upstream/provider leaves setup recoverable. Two concurrent first claims yield one owner. |
| WP-03 • Authenticated, permission-filtered shelf | 01 Kavita, 02 | Implement per-reader Kavita link, sessions, scopes, discovery, library/list/search/cover/pagination, conditional capability reasons, pin matching and source changes. Add first web connection, claim and shelf screens. | Two users see the expected books using both deployment modes. A known handle, cover, count or asset issued to one cannot reveal a forbidden resource to another. A revoked link stops retrieval. |
| WP-04 • Verified reading and portable positions | 01 KMP, 03 | Implement prepare of a never-opened item, exact file digest + transfer validation, text version, stable reading package, bounded blocks, shared locator API, exact checkpoints and confirmed ranges. Integrate PWA/import and offline outbox. Gate coarse sync. | Web opens an uncached stock EPUB with AI off. Restart and resume exactly. Change bytes and repeat, preserving the old anchor. A seek past an unread chapter cannot unlock it. |
| WP-05 • Pairing, sessions and production TV | 03, 04 | Implement device-code approval, grant revocation, writer leases, ordered session events/snapshots, offline conflict behavior, TV URL entry and production TS renderer/Android bridge. Remove runtime dependency on the Pen/export process as the corresponding route reaches parity. | From a release-like APK, resume the web checkpoint, switch controlling device, reconnect after disconnection, use the D-pad/Back and recover from an expired code. Another TV sees no private session. |
| WP-06 • Provider boundary and scheduler | 01 provider/DB, 03 | Implement provider registry, isolated profiles, consent, quotas, no-provider state, lease/fence, scheduler dispatch and consistent publication. Run the documented T3/ACP/direct comparison, select and lock a working official harness and local provider path. | Deterministic fake covers failure cases. A local model works with external inference blocked, and at least one separately enabled official harness passes with a bounded synthetic passage. Crash after dispatch produces a safe, explainable result. |
| WP-07 • Web metadata workflow | 04, 06 | Ship single/multi-book selection, frozen set, prepare for never-opened books, run-now/once/recurring controls, occurrence history, cancellation and selective retry. Add source-backed field schema, visibility, protected edits and portable import/export. | Select A and B, leave C unselected. Run/restart, preserve a protected human edit on regeneration, round trip to a fresh install and test two readers at different spoiler boundaries. |
| WP-08 • Notebook, assistant and native devices | 04, 05, 06 and 07 for generated features | Deliver note revisions/receipts, Markdown interoperability, provider-bounded assistant tools, explicit session controls, chosen speech modes, web/iPhone/Even shells, native device gateway and retryable dictation. Stage each transport independently. | Complete the [assistant and notebook walkthrough](07-assistant-notebook.md) and C5–C8 on claimed physical devices. Verify locked phone/audio, return-to-word and access revocation on the active TV. |
| WP-09 • V1 import and coexistence | Start inventory at 00. Complete after 04, 07, 08 | Build staged v1 server + client export/dry-run/import/reconcile commands and web review. Preserve legacy addresses/shortcuts, source identities and private state. Qualify legacy optional integrations or document their migration/continued access path. | Import both sparse and populated fixtures twice and after interruption. Compare every counted input to a disposition. Test fresh-v2 restore, per-origin pending data and reversion before/after new writes. |
| WP-10 • Operations and optional updates | Start packaging at 02. Complete after 06, 09 | Build digest-locked bundles for supported CPUs, provenance/verification, opt-in notify/apply, schema fences, snapshot and paired image/data rollback. Deliver operator docs, release status UI and support matrix. | Run manual and automatic upgrade drills with synthetic writes. Simulate bad signature, full disk, broken health and a migration requiring data restore. Show BYO dependencies are outside the updater. |
| WP-11 • Release candidate qualification | 00–10 | Tag an RC in the release process, install from the actual attested artifacts, execute all gates, update release notes, troubleshooting, privacy/egress and support matrix. Maintain the v1 recovery bundle until the migration window closes. | A second operator follows the public guide from a clean host without checkout or developer assistance. Reviewer can find the exact pass/fail matrix, build IDs, skipped optional combinations and rollback record. |

**First complete slice.** Implement WP-00 through WP-04 for one EPUB and authenticate a second user, then take the shortest WP-05 path to a separately installed TV. Record a successful run on managed and external Kavita before scaling the feature set. Provider research and v1 inventory can run in parallel. Delay a wholesale port of `src/app.ts` or `flowread.py` until the corresponding slice passes in production entry points.

## Fixture lab and required assertions

Use the fictional Harbor EPUB in [local reproduction](../contributing/local-reproduction.md) as a starting point. Generate deterministic archive bytes (fixed timestamps/order), a license/attribution statement, SHA-256 manifest and expected normalized resources. Keep fixture service responses authored or sanitized and small. Lock clocks, timezone, RNG and provider output where they affect expected behavior. Use the same fixture manifest in the Kotlin, JS, API, browser and native tests.

| Fixture | Construction and independent oracle |
| --- | --- |
| Libraries A/B in two installations | Alice sees a shared and a private item. Bob sees the shared item, lacks the private one. Add a browse-only account. A second independent installation reuses numeric upstream IDs. Seed a same-title collision and a source rescan. Publish permitted rows and expected denied requests for each principal. |
| Exact text and edition | Three spines with repeated quote, emoji, combining mark, right-to-left and curly punctuation, section boundaries and an empty resource. Keep one identical-byte duplicate plus a changed file under the same upstream item. Expected href, source hash and UTF-16 ranges come from a reviewed fixed vector rather than output regenerated by the code under test. |
| Coverage and leakage | Give one reader contiguous chapter-one coverage plus a later isolated seek. Put unique marker facts and asset IDs only in chapter three, including one late-derived image with an early citation. Check HTTP bodies, search counts, cache keys visible to users, thumbnails, export files, assistant inputs, events and old URLs. |
| Failure and time | Fake stock upstream edge responses, slow/partial acquisitions, revoked grants and model failure. Deterministic fake inference supports call counters and completion after cancellation. Test DST gaps/overlaps, prolonged outage, two workers leasing one job, server restart before/after commit and full disk. |
| Data migration | Early v1 DB missing lazy tables and a realistic synthetic populated v1 DB, vault with renamed/edited notes, pending recording, saved board and image, exact + rough bookmarks, structured revision, conflicted edit, legacy TV pack and two device-local outboxes. Record input counts and expected destinations, including quarantine/expired categories. |
| Updater | Offline fixture release service with valid/invalid attestations, a non-monotonic release, wrong arch and a deployment which fails only after schema migration. Add an upstream-only security-fix candidate. Match original vs recovered field values, digests and user-visible workflow. |

## Test entry points

**Baseline commands available now**, from the repository root on the pinned toolchains. The [current CI](../../.github/workflows/ci.yml) contains separate Linux, Android and macOS jobs. Its push filter at the inspected commit runs on `main`; WP-00 must add equivalent coverage for v2. Use the [client chapter](04-clients-devices.md) for both Xcode targets and package builds.

```sh
npm ci
npm run check
npx --no-install astryx doctor --built dist
python3 -m unittest discover -s server
gradle -p android-tv :app:assembleDebug
```

**Target v2 verification commands** below are interfaces the assigned packets must implement. These commands will not work on the planning commit. Keep them executable from a clean checkout and have CI call exactly the documented entry points. Commit the Gradle wrapper, lock versions, document prerequisites, use a unique Compose project and disposable local volumes for every test run, and preserve failure logs without secrets. Reject a test invocation that resolves to an existing non-test project.

```sh
# Fast PR checks (WP-00–04)
./gradlew check
npm run check
npm run test:contracts
./ops/verify fixture-parity
# Integration checks on Docker workers (WP-02–10)
./ops/verify install --library managed --ingress sidecar
./ops/verify install --library external --ingress host-serve
./ops/verify kavita-contract
./ops/verify household
./ops/verify enrichment
./ops/verify migration
./ops/verify upgrade-restore
# Real deployment/device evidence (WP-05, 08, 11)
./ops/verify release-matrix docs/v2.0/QUALIFICATION-2026-12-07.json
```

`fixture-parity` compares golden outputs from the KMP and UI consumers. `kavita-contract` runs the uncached stock image with actual auth and a real EPUB. Also exercise a different supported pin or an incompatible candidate. `household` runs the production web build, session transport, user isolation and spoiler tests. `enrichment` uses the deterministic harness by default with an explicit real-provider option. `release-matrix` consumes signed artifact identities and named manual/device records and reports **passed**, **failed**, **blocked** or **outside supported matrix** per combination. Missing required evidence must make the corresponding acceptance check fail. Direct release pushes and untrusted PRs do not get access to live private tailnets, vendor logins or signing secrets. Use disposable synthetic fixtures on trusted release runs.

## Release gates and acceptance budgets

| Gate | Required evidence |
| --- | --- |
| G1 • Installation | Fresh supported Linux amd64 and arm64 hosts using actual distributable digests. Four managed/external Kavita × sidecar/host Tailscale combinations, a private HTTPS path with Tailscale disabled, restart, empty library, and wrong credentials. Measure cold setup and list upstream prerequisites. Target under 15 minutes from downloadable artifacts and prepared Docker/tailnet/library to first readable EPUB for the BYO reference case. Report download and scan time separately. |
| G2 • Capability, auth and library correctness | All applicable SRV-01, 02, 04, 08 checks. Real stock API, distinct identities, download denied while browse succeeds, fresh/upgraded server, unsupported protocol handling, cache and session revocation. Pass = zero cross-user fields, assets or actions, and correct feature reasons in UI and API. |
| G3 • Reading, concurrency and continuity | SRV-03, 05, 07 and C1–C3. Verify exact anchors across runtimes, offline/online conflict, authority transfer, reconnect after event retention and crash after commit. Measure p95 write latency under the load and hardware stated in SRV-07, plus WAL/backlog recovery. No lost acknowledged change or unauthorized seek-generated read evidence. |
| G4 • Metadata and harness adoption | ENR-01–10 and web C4. Both private and shared profiles, optional local provider and qualified official harness. Run the web selection from never-opened books. A/B generate while C has zero calls. Simulate crash/DST, provider failure, cancellation, changed source, full edition and filtered exports, and protected edits. No unauthorized spoiler fact, derived asset or provider fallback. |
| G5 • Product surfaces | C1–C8 plus [assistant and notebook](07-assistant-notebook.md). Production web/TV/iPhone builds with configurable URL tested on two unrelated installations. Native capture and physical evidence per glasses/audio transport claimed. Compare 720p/1080p TV focus, iPhone accessibility and observed optical/audible results. Prepare a documented usable glasses route, label deployment-specific limits and keep unsupported combinations out of public promises. |
| G6 • Migration | SRV-06 plus the cutover below. Inventory sums reconcile. Rerun/restart causes zero duplicate accepted notes/jobs or lost edits. Open a known bookmark, note/revision, board and recorded dictation from a restored copy. Validate local import, changed origins and safe recovery for legacy calibre separately. |
| G7 • Privacy and service isolation | Observe outbound host/service traffic with all optional services disabled and local-only reading/inference enabled, with image pulls isolated from runtime. Record only addresses/classes needed for evidence. No WordPerch-controlled endpoint receives user data, no analytics by default, no public inference in local mode. Verify managed Kavita’s delayed statistics opt-out as specified in the installation plan. Test refused pairing, per-grant provider access, revoked library, bounded imports and verified releases with ordinary negative tests. |
| G8 • Maintenance and release | Valid signed bundle, rejected wrong signer/bytes, compatible upgrade, rollback on broken migration, independent BYO dependency, restored managed Kavita and fresh-client reading. Verify SBOM, digests, operations guide and backup key recovery. An opted-out install remains pinned. Demonstrate a restore on a second host, record elapsed time and data interval at risk. |

The proposed latency and onboarding numbers are engineering targets to measure on a published reference setup. If missed, record the timings, cause, revised supported envelope and reviewer decision. Authorization, tenant isolation, edition integrity, spoiler policy, issue of duplicate accepted writes and recovery of acknowledged data are correctness requirements, with no performance tradeoff. Where a vendor or physical feature fails qualification, mark the exact capability unavailable and document what a reader can still do. If the failed feature is a product commitment, resolve it or explicitly revise the release scope before labeling the full product 2.0.

## V1 coexistence and production cutover

1. **Inventory and rehearse.** On an operator-approved *copy*, identify actual DB schema, vault, boards/media, per-origin IndexedDB and local preferences, active URLs, scoped upstreams and access method. Map one historical single-owner data set to one explicit principal. Write a dry-run report including ambiguous sources, missing EPUBs/conflicts and any required old-client export. Never treat an empty target as proof of migration.
2. **Run side by side.** Start v2 at a different host port/project with distinct volumes, app tokens and disposable test accounts. Keep v1 authoritative for the real reader until an agreed switch. Use read-only v1 snapshots. Disable outbound sync, schedules and timers on the rehearsal. Do not have v1 and v2 writing the same upstream progress or vault concurrently. Confirm counts, text offsets and a private-content denial before scheduling cutover.
3. **Preserve client data.** If an upgrade needs new origin or app ID, release an export-capable v1 client or same-origin bridge before switching. Supply a visible receipt for the original bytes, unsent notes, recordings and bookmarks. Do not uninstall the only copy to free space. Keep local imports and ambiguous editions in review until their owner resolves them.
4. **Final sync and switch.** Set v1 read-only/quiesce, drain or export each outstanding outbox, take a final verified snapshot, replay the staged importer idempotently and reconcile the delta. Configure private ingress/old reader entry to the tested target, re-pair, and verify the same phrase, note and ACL from two devices. Enable writes, jobs and chosen external integrations only after cutover verification.
5. **Recover deliberately.** Before new writes, switch traffic back to v1 and its original state if validation fails. After v2 accepts writes, preserve v2 state and export/reconcile new edits before any rollback. Keep previous images, backup keys and source data until the operator has verified restores and reviewed quarantine. Publish how to operate old and new client versions during the transition.
6. **Finish.** Record the source/destination versions, fixtures counted, unresolved user-visible decisions, restored evidence and retention end date chosen by the operator. Only after acceptance retire the required legacy endpoint or Python runtime from new bundles. Changes to security-sensitive interfaces require a separate compatibility test or an actionable client upgrade response.

## Evidence to attach to a release

Use one machine-readable record per run plus a human-readable support matrix in the release. Include test/gate ID, commit, artifact/checksum, dependency lock, CPU/OS, data format/fixture digest, deployment/ingress, client/firmware/transport, configuration switches, elapsed time and result. For failure record what remained readable and the reproducible recovery. For physical gates include an observer, lock state, visible and audible result and one redacted artifact. Store private credentials and personal media outside the repository. Run documents must link exact commands and actual evidence instead of inferring success from a sibling platform.

**Baseline verification.** On the unchanged `da09aca` application, `npm ci`, `npm run check`, the built Astryx check and Python discovery succeeded (138 TypeScript tests, 44 Python tests). The existing Vite build reported a chunk-size warning. The built-output Astryx run did not inspect original JSX source. Earlier Android/iOS/device evidence is in the [baseline release ledger](../contributing/release.md). New Compose, live Kavita integration, provider isolation, hardware and rollback results must come from the v2 implementation and its release candidates.


The development matrix evaluator accepts a reviewed evidence JSON file, checks that all eight mandatory gates are represented and requires an image digest for readiness. It exits with status 1 when qualification is incomplete. The current record is a preflight over branch evidence. Signature attestation and artifact verification still need to run independently before submitting passing release evidence. [December 7 preflight](QUALIFICATION-2026-12-07.json)
