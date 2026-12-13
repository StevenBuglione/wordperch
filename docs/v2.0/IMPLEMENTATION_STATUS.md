# WordPerch 2.0 verification record

Updated December 12, 2026. The [contributor handbook](../contributing/README.md#check-a-change) lists the commands behind these checks. The [earlier verification log](https://github.com/StevenBuglione/wordperch/blob/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/v2.0/IMPLEMENTATION_STATUS.md) includes the original device, performance and recovery evidence.

| Surface | Evidence | Limits |
| --- | --- | --- |
| Compose web | Production Kotlin/Wasm distribution served by the Kotlin server. The Chromium household test opens a fixture reader session under a base path and checks the edition, manifest and saved position. | Chromium on Linux with a phone-sized viewport. Safari, mobile browsers and real touch need separate checks. |
| Android | Debug APK, unsigned release APK and debug lint. One host for phones, tablets and TV. | Prior emulator checks cover touch and TV. Physical devices, system services and release signing remain separate. |
| iPhone and iPad | [XcodeGen host and UI tests](../../apps/ios) with shared Compose screens. | A current macOS build, device run and native provider sign-in remain outstanding. |
| Desktop | JVM tests exercise the shared UI and client. The [Playground](../../ui/catalog) rendered ten fixture views in each of five frames covering phone portrait, phone landscape, tablet, TV and web. | Preview frames cannot validate hardware, browser input or device performance. |
| Reading core | JVM and Wasm/Node run the same UTF-16 and coverage tests against [reading vectors](../../tests/fixtures/reading.json). | Browser rendering is checked separately. |
| Server and Kavita | JVM tests and a disposable stock Kavita household on Linux amd64 cover library grants, pagination during initial indexing, edition replacement, checkpoints, revocation and same-address server replacement. | Verify the specific Kavita version, network and host used for deployment. |
| Install and restore | Clean Docker build, loopback and private HTTPS proxy checks. Managed Kavita restored to a fresh volume. Separate tests cover SQLite, originals and corrupt backups. | Local proxy evidence does not establish access from a second enrolled device. |
| Existing libraries | The installed server restored a synthetic backup from `5d940db` over the same SQLite schema. HTTP checks against stock Kavita verified the bookmark, study note history, Markdown notes, reader isolation and paired display. SQLite integrity and foreign keys passed. | The snapshot contained previously imported records. Restoring a 2.0 backup preserves them. The server no longer accepts 1.x archives. |
| Intelligence | [Implementation record](intelligence/implementation.md), [provider trials](intelligence/provider-lab.md) and [account support](intelligence/personal-accounts.md). | Personal inference and live voice stay behind preview controls. Check account, task and distribution individually. |

## Release evidence

Record the source commit, target hardware, OS, build type, transport, fixture and result. Distinguish automated checks, emulation and physical-device review. Run verification locally. GitHub Actions is reserved for [Release Please](../contributing/releases.md). The original [delivery criteria](https://github.com/StevenBuglione/wordperch/blob/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/v2.0/06-delivery-verification.md) and signed artifact records cover their specific revisions only.
