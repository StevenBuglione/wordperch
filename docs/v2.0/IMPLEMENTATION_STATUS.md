# WordPerch 2.0 verification record

Updated December 13, 2026. The [contributor handbook](../contributing/README.md#check-a-change) lists the commands behind these checks. The [earlier verification log](https://github.com/StevenBuglione/wordperch/blob/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/v2.0/IMPLEMENTATION_STATUS.md) includes the original device, performance and recovery evidence.

| Surface | Evidence | Limits |
| --- | --- | --- |
| Compose web | Production Kotlin/Wasm distribution served by the Kotlin server. The Chromium household test opens a fixture reader session under a base path and checks the edition, manifest and saved position. | The [Safari startup check](#safari-startup) covers an iOS simulator. Physical touch, installed Home Screen behavior and offline recovery need separate checks. |
| Android | Debug APK, unsigned release APK and debug lint. One host for phones, tablets and TV. | Prior emulator checks cover touch and TV. Physical devices, system services and release signing remain separate. |
| iPhone and iPad | [XcodeGen host and UI tests](../../apps/ios) with shared Compose screens. | A current macOS build, device run and native provider sign-in remain outstanding. |
| Desktop | JVM tests exercise the shared UI and client. The [Playground](../../ui/catalog) rendered ten fixture views in each of five frames covering phone portrait, phone landscape, tablet, TV and web. | Preview frames cannot validate hardware, browser input or device performance. |
| Reading core | JVM and Wasm/Node run the same UTF-16 and coverage tests against [reading vectors](../../tests/fixtures/reading.json). | Browser rendering is checked separately. |
| Server and Kavita | JVM tests and a disposable stock Kavita household on Linux amd64 cover library grants, pagination during initial indexing, edition replacement, checkpoints, revocation and same-address server replacement. | Verify the specific Kavita version, network and host used for deployment. |
| Install and restore | Clean Docker build, loopback and private HTTPS proxy checks. Managed Kavita restored to a fresh volume. Separate tests cover SQLite, originals and corrupt backups. | Local proxy evidence does not establish access from a second enrolled device. |
| Existing libraries | The installed server restored a synthetic backup from `5d940db` over the same SQLite schema. HTTP checks against stock Kavita verified the bookmark, study note history, Markdown notes, reader isolation and paired display. SQLite integrity and foreign keys passed. | The snapshot contained previously imported records. Restoring a 2.0 backup preserves them. The server no longer accepts 1.x archives. |
| Intelligence | [Implementation record](intelligence/implementation.md), [provider trials](intelligence/provider-lab.md) and [account support](intelligence/personal-accounts.md). | Personal inference and live voice stay behind preview controls. Check account, task and distribution individually. |

## Safari startup

On December 13, 2026, a clean iPhone 17 simulator running Safari on iOS 26.5 reproduced a white loading surface and a failed first frame over isolated HTTPS. The Kotlin server returned both Wasm files and the fonts. A 3× WebGL surface failed during shader initialization on a cold launch. A later warm 3× launch worked. The failure may have other causes on physical phones.

On high-density iPhone WebKit the startup page caps the backing canvas at 2× while preserving the CSS viewport. It keeps the splash opaque, reports startup errors, and offers a manual retry. It never initiates an automatic reload or clears stored reading data. On build 201 with only the startup page changed, Safari reached sign-in from both the root and the reader URL. XCUITest switched to API key entry and rotated to landscape and back. Build 201 still clipped the sign-in form in short landscape viewports.

A separate failure can leave the canvas white **after** the loading bar disappears. See [Compose CMP-10986](https://youtrack.jetbrains.com/issue/CMP-10986) and [WebKit's fix for argument conversion](https://github.com/WebKit/WebKit/pull/79391). The browser build now prevents JavaScript tail calls in the generated Skiko bridge and checks the minified result. All 971 affected wrappers in build 201 matched the current production build after applying this change. The Wasm files stayed identical. Playwright WebKit 27.2 and Chromium 156 on Linux both showed sign-in on a synthetic account server. A physical iPhone user confirmed Safari could open the reader over HTTPS after the second change. The first change alone still left a white screen after the loading bar. OS and hardware version were not recorded. Recheck the wrapper format and browser support before retiring the workaround.

The shared sign-in form now measures available height and puts the server and invitation controls alongside the fields on wide, short windows. All controls scroll with the form. The Compose catalog checks that controls stay visible and do not overlap in the phone, tablet and desktop fixtures. This layout change is separate from the build 201 startup repair.

Run [the failure and recovery checks](../../tests/integration/browser_startup.py) against the built distribution. With Python Playwright, WebKit 27.2 and Chromium 156 on Linux, these passed for the simulated high-density iPhone, a failed script followed by a manual retry, missing WebGL, lost graphics context and a 3× Android viewport. Use the regular iOS simulator and test hardware to verify WebKit itself. Track the remaining device checks in [issue 6](https://github.com/StevenBuglione/wordperch/issues/6).

## Release evidence

Record the source commit, target hardware, OS, build type, transport, fixture and result. Distinguish automated checks, emulation and physical-device review. Run verification locally. GitHub Actions is reserved for [Release Please](../contributing/releases.md). The original [delivery criteria](https://github.com/StevenBuglione/wordperch/blob/f86a1a24c88119d4d1da02a0d471597c9531cca4/docs/v2.0/06-delivery-verification.md) and signed artifact records cover their specific revisions only.
