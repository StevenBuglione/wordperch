# WordPerch 2.0 implementation status

Updated December 7, 2026. Work is isolated on `v2.0`. Application baseline `da09aca`, reviewed plan `37bcd50`. Production and the `main` branch have their own release history.

## Packets and release gates

| Packet | Depends on | State | Verified work and remaining acceptance |
| --- | --- | --- | --- |
| WP-00 Capture baseline | — | Verified locally | Fixture generator, fixed fingerprints/UTF-16 goldens, V1 compatibility test, [export inventory](V1_EXPORT_INVENTORY.md), checksummed wrapper and branch CI. Fresh Linux, Android and both iOS simulator builds recorded below. Hosted Linux and iOS passed. The first Android CI job rejected the JDK version syntax before build. The corrected version passed all three jobs in the next hosted run. |
| WP-01 Adoption | 00 | In progress | Stock Kavita auth, catalog ACL, denied downloads, fingerprints, raw progress round trip and native upstream subpath passed on amd64. Stock installation and overlapping account ID probes passed. JVM and generated browser anchor vectors passed. The SQLite scheduler recovered a claimed task after its process was killed. Online SQLite backup restored at the intended snapshot boundary. See the [adoption decision](WP-01-ADOPTION.md) for partial proof and open probes. |
| WP-02 Server and install | 00 and 01 image evidence | In progress | Kotlin/Ktor setup, SQLite migrations, claim race and recovery passed in both disposable Compose modes. Second-client Serve testing is blocked by host operator permission. Live sidecar enrollment remains open. [Evidence](WP-02-SERVER.md) |
| WP-03 Per-reader catalog | 01 and 02 | In progress | Reader sign-in and encrypted link, scoped listing/search and pagination, detail/cover authorization and denial, rotation and relink verified against stock Kavita. Owner setup verified against real Kavita. Reader sign-in rate limiting and owner-issued single-use reader invitations passed. Independent same-origin reused account ID was rejected. Source generations, private CA, native sessions, principal recovery and remaining ACL tests remain open. [Evidence](WP-03-LIBRARY.md) |
| WP-04 Reading and offline | 01 KMP and 03 | In progress | Stock single-EPUB preparation, verified digests, browser reading, edition-scoped checkpoints, verified block rendering, file replacement, offline browser relaunch and automatic checkpoint replay and conflicts between independent browser sessions tested. Real JVM restarts preserve resume and reconnect. Checkpoint replay is bound to the authenticated reader. Shared coverage vectors passed in JVM and Chromium. Fenced evidence writes, remaining conflict/revocation coverage and real devices remain open. [Evidence](WP-04-READING.md) |
| WP-05 Devices and TV | 03 and 04 | Not started | D-pad pairing and handoff, signed grants, ordered sessions, shipped TV source and device recovery. |
| WP-06 Providers and jobs | 01 provider/DB and 03 | Not started | Prove optional local inference and official harness, schedule/lease fencing and recovery. |
| WP-07 Metadata workflow | 04 and 06 | Not started | Select and schedule real books, preserve edits, scope results and port an export. |
| WP-08 Notes, voice and native | 04–06 and 07 for generated features | Not started | Note revisions/vault import and native journeys with real audio and display verification. |
| WP-09 Migration | Inventory at 00. Complete after 04, 07, 08 | In progress | Inventory and representative synthetic inputs exist. Build the exporter/importer, reconcile counts and prove recovery without lost or duplicate writes. |
| WP-10 Operations | Packaging at 02. Complete after 06 and 09 | Not started | Signed pinned artifacts, independently restored backup, upgrade and rollback with failed migration. |
| WP-11 Qualification | 00–10 | Not started | Clean-host, independent operator and all applicable release gates. |

**Release completion is 0 of 8 verified gates.** G1 install, G2 permissions, G3 reading, G4 metadata, G5 clients, G6 migration, G7 privacy and G8 maintenance each still require an end-to-end v2 implementation and evidence. Baseline compile success grants no v2 device capability.

## WP-00 evidence and pin decisions

| Check | Command | Result |
| --- | --- | --- |
| TypeScript baseline | `npm ci --no-audit --no-fund && npm run check` | 138 existing tests and Vite build at `37bcd50`. The fixture characterization adds one test. Linux amd64 used Node 24.21.0, npm 11.19.0 and the npm lockfile. |
| Built Astryx UI | `npx --no-install astryx doctor --built dist` | 28 passed, 0 warnings, 0 failures. This was a built-output check. Vite reports its existing chunk-size warning. |
| Python and synthetic inputs | `python3 -m unittest discover -s server` and `python3 -m unittest discover -s tests/integration` | 44 baseline tests and three fixture tests on Python 3.14.8. Baseline gateway tests use a synthetic upstream. |
| Gradle and Android TV | `./gradlew check` and `./gradlew -p android-tv :app:assembleDebug` | Checksummed Gradle 8.14.4 and OpenJDK 17.0.20.1+1. Fresh baseline built 38 tasks. The wrapper reproduced the same build on the same SDK with the host-provided `aapt2` override. Root `check` acquires JVM tests as modules land. |
| Standalone iOS and direct Gateway | `npm run build:ios`, `sh ios/Gateway/SDK/prepare-mentra.sh` and both [unsigned Xcode simulator commands](04-clients-devices.md#test-inventory-and-exit-criteria) | Both passed from a clean Git archive on macOS 26.4, Xcode 26.6 (17F113), iOS simulator runtime 26.5, Node 24.14.1 and npm 11.11.0. No physical actions or pairing exercised. |
| GitHub CI | [Workflow](../../.github/workflows/ci.yml) | Runs for pushes to `main` and `v2.0`, and pull requests. Ubuntu 24.04, macOS 26, Node 24.21.0 with its bundled npm, Python 3.14.8, Temurin 17.0.20+101 (the upstream SemVer for 17.0.20.1+1), Xcode 26.6 and pinned action revisions. |

The [first hosted run](https://github.com/StevenBuglione/wordperch/actions/runs/47921603973) passed Linux and iOS. It failed Android during JDK version selection. The [corrected baseline run](https://github.com/StevenBuglione/wordperch/actions/runs/47922108648) passed all jobs. The subsequent [KMP run](https://github.com/StevenBuglione/wordperch/actions/runs/47922561279) hit Maven Central HTTP 429 while resolving the Kotlin BOM. The local JVM and browser checks passed. The [Kotlin server run](https://github.com/StevenBuglione/wordperch/actions/runs/47923888634) passed Linux, Android and iOS.

The wrapper distribution and the checked-in wrapper JAR were verified against Gradle's published SHA-256 values. V2 JVM modules follow the approved layout under `shared/core` and `services/server`. The existing Android build retains its Android Kotlin 2.1.21 and SDK 36 pins. The first Kotlin modules will introduce the version catalog. [Gradle wrapper verification](https://docs.gradle.org/current/userguide/gradle_wrapper.html) · [GitHub macOS runner image](https://github.com/actions/runner-images/blob/main/images/macos/macos-26-arm64-Readme.md)

Baseline tooling and fixture changes are in the `WP-00` commit. For the exact Git revision run `git log -1 --format=%H -- fixtures/v2/generate.py`. Native simulator results are from before those changes. The local v1 apps remain the compatibility reference. [Historical V1 release evidence](../contributing/release.md)

## Open decisions and exact next action

Finish WP-03’s source generation and reviewed remapping. Use the observed admin-only Kavita install ID to design explicit source generation and an operator-reviewed remap flow. Verify library remapping on a second independent Kavita. Use `./ops/verify kavita-contract --wordperch` as the starting live suite. For WP-04, add confirmed read ranges separately from seeks and exercise the overlapping-range, skipped-passage and interrupted-transaction cases. Extend the two-browser conflict fixture to paired hardware and fence the previous writer after a server restart. On an authorized Tailscale Serve host, add a disposable HTTPS mount, open setup from a second enrolled client and remove only that mount. Extend the Kavita replacement probe to verify library and edition identity through approved remapping. Measure a real EPUB reader page conversion before enabling coarse sync. The remaining research gates are listed in [WP-01 adoption](WP-01-ADOPTION.md).

The hosted [rate-limit run](https://github.com/StevenBuglione/wordperch/actions/runs/47929171063) failed in the Android job during Gradle Kotlin plugin resolution. The local JVM check and succeeding hosted [subpath](https://github.com/StevenBuglione/wordperch/actions/runs/47929617271) and [invitation](https://github.com/StevenBuglione/wordperch/actions/runs/47930136894) runs passed. The hosted workflow covers compatibility builds and JVM tests. The disposable stock Kavita and Chromium cases are run separately.
