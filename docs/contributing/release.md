# Verification and releases

[Contributor handbook](README.md)

## Verification ladder

| Level | Check | What it proves |
| --- | --- | --- |
| Shared code | `npm run check`, `npx --no-install astryx doctor --built dist` and `python3 -m unittest discover -s server` | Unit contracts, TypeScript/Vite build and gateway functionality on disposable data. Read `.github/workflows/ci.yml` for the current CI matrix. |
| Phone browser | `npm run dev -- --host 127.0.0.1`, open `/?phone=1` | Import, navigation, offline local data, phone settings and visual states. |
| Even simulator | Run `npm run simulate` against the Vite origin; use example or production entry as appropriate | Frame/layout, SDK calls in simulator, focus and input. It does not prove Bluetooth throughput, device rendering or iOS background execution. |
| Android emulator | Compile the APK, install, run `.MainActivity` via test proxy or independent gateway | Native host, WebView integration, D-pad and focus restoration, navigation, direct data paths and rendering. Use `.DesignReviewActivity` only for design review. |
| iOS Simulator and signing | Build both Xcode schemes; test launch and packaging | Native compilation and app integration. Hardware tradeoffs need G2, ring and iPhone. Device install additionally checks signing and provisioning. |
| Physical hardware | Record installed versions and test Sony, G2, R1, iPhone and AirPods through the requested path | Real display, independent private networking, lock state, audible output, device latency and end-to-end experience. |

The primary suites cluster in [src](../../src) and [server](../../server). Start with adjacent tests for the subsystem, then run the full suites. Use `git diff --check`. Run the documented Android compile and relevant iOS build for changes to their wrappers or shared payload. Astryx checks the phone surfaces; it cannot validate couch-distance TV focus or the 576 × 288 glasses display. Mention known unrelated warnings when they affect verification.

## High-value acceptance walkthroughs

1. **Reading and progress.** Import a fixture EPUB or open an uncached server title. Browse by author/genre, verify progress, pause and resume, check last opened book after relaunch, then disconnect and reopen the downloaded edition. Compare iPhone exact checkpoint to G2 and verify the section exchange with Kavita. Test around 400 WPM in both display styles and under lock where requested.
2. **TV and remote.** On a production launcher, use Home → book → Notes, source and Back. Do the same from Search. Enter text only using the D-pad, then with a connected keyboard. Check the query field during remote activation, artwork and content previews, and saved query, filter and focus. Demonstrate a real prepared edition and codebook/no-art fallback. Repeat on 1080p and check lower resolution when changing layouts.
3. **Voice and context.** From Dune Chapter 4 ask Jeff to summarize Chapter 3, then continue the conversation. Confirm it resolves the intended Dune edition, responds with an in-scope quote and leaves the bookmark in Chapter 4. Run a concise R1 interruption and re-arm, then a longer follow-up. Exercise the unlocked AirPods baseline and record the optional locked path separately. Confirm audible output explicitly.
4. **Recap, cast and quiz.** Finish a real chapter with the end pause enabled. Request a narrated recap, compare each spoken segment to the highlighted event and source, inspect a selected character/relationship and verify no later plot facts. Start a quiz and verify questions are available before advancing. Test source inspection and long choices on the glasses.
5. **Notes and recovery.** Dictate a legacy note offline, reconnect and verify it syncs once. Edit the vault note and check phone and G2. Start Jeff Live, draft and revise a structured note, save, retry and undo. Verify the TV and phone see the same anchor, and repeat with loss of connectivity and a newer edit. A structured inbound Obsidian edit is a separate unfinished acceptance item.
6. **TV images and reliability.** From G2 request an illustration and observe the immediate TV pending state, then ready visual, sourced credit where applicable, and explicit save. Browse away and return. Test reconnect and provider outage. Measure p95 on real repeated trials before claiming it meets the target. Restore a recent Synology archive into a scratch gateway and inspect real saved content and a draft when present.

Label each result `pass`, `fail`, `simulated`, or `not run`. Include build, date, fixture/device, relevant procedures, and evidence path. For a release with known limits put the most important open gate beside the tested result.

## Build identity and packaging

| Artifact | Identity and source |
| --- | --- |
| Even | [app.json](../../app.json) controls app version and default package ID. The `package.json` npm metadata version is unrelated. The packer stages the shared destination and may override the ID to match an existing private pilot. |
| Standalone iPhone | [capacitor.config.json](../../capacitor.config.json), the [Xcode project](../../ios/App/App.xcodeproj/project.pbxproj), and installed bundle metadata. Check emitted `CFBundleShortVersionString` and `CFBundleVersion`. A target or plist override can make a copied bundle install with the old visible version. |
| Perch Gateway | [PerchGate project](../../ios/Gateway/PerchGate.xcodeproj/project.pbxproj), prepared Mentra SDK, and bundled reader. Optional Even companion has [its own manifest](../../ios/Gateway/Companion/app.json). |
| Android TV | [build.gradle.kts](../../android-tv/app/build.gradle.kts) version name/code and `com.wordperch.tv`. The shared JavaScript is copied into the APK. The Android package does not update when the Even beta changes. |

```sh
# Local EPUB Even build
npm run pack

# Shared private-host build, using the package ID of your existing project
python3 .agents/skills/wordperch-tailnet-setup/scripts/setup.py pack --shared --package-id "$EVEN_PACKAGE_ID"

# Capacitor bundle on the development Mac
npm run build:ios

# Android APK
gradle -p android-tv :app:assembleDebug
```

The Mac's Xcode signing session may need to run in the logged-in user's security context. Use the existing project/signing configuration and a provisioned iPhone. If an SSH build reports `errSecInternalComponent`, confirm signing identity availability and whether the logged-in session can access its keychain. Recheck the actual build metadata after installing. An install or simulator compile doesn't prove the hardware flow passed.

When authorized to publish, upload the package to the existing Even project. Verify the file and build version, select the existing private beta channel, and confirm the portal shows the new published beta. If the CLI session has expired, use the existing signed-in portal session and its file chooser. Do not create a public listing as part of a private-beta update. The tester installs or updates through **Even Realities → Me → Beta tester**. Reader and TV build versions can move independently as long as the deployed gateway preserves their contracts.

## Baseline release ledger

| Artifact or check | Last recorded evidence before this handbook |
| --- | --- |
| Even private beta 0.2.35 | Portal showed beta Published. The build includes book-first TV / Jeff Live integration, R1 interruption during Jeff Live and retry of a transcribed TV note through the iPhone outbox. The full spoken walkthrough has not been confirmed on this beta. |
| Standalone iPhone 0.2.35 | Installed through the development Mac after checking native version metadata and signing. Treat device install and actual audio reception as separate results. |
| Sony 0.2.5 | Installed and exercised on Sony and emulator. D-pad Search, query editing without Android keyboard takeover, typed spaces, ranking, note filters, Back/focus and same-size cover cards passed. |
| Jeff Live on Sony | Gateway-driven test showed conversation state, committed a correctly filed note, read it through the gateway, and undid that test save. This used a synthetic gateway stimulus rather than an acoustic G2 conversation. |
| Synology | A prior snapshot restored into an isolated directory with the vault, checkpoints, boards and five image assets. That snapshot did not contain a committed structured note or live draft. |
| Recap, characters and quiz | Source validation, guide sequencing and quiz behavior have automated coverage. Earlier hardware smoke results apply to their own beta versions. A matched Sony event and G2/AirPods narration, deeper follow-up, and scoped offline recovery still need the current walkthrough. |

The handbook review reran 138 TypeScript tests, 44 Python tests, Astryx against `dist`, and the Android debug build with no pilot credentials. The disposable OPDS example served a real reader EPUB and persisted a checkpoint. The phone browser opened both the import and download. The official Even simulator passed all eight Perch menu smoke steps after the fixture's assistant-state mock was updated.

Keep the [TV plan](../tv-redesign/implementation-plan.md) and [Intelligent Notebook spec](../tv-redesign/intelligent-notebook.md) for remaining scope. File follow-ups against explicit missing acceptance steps. Maintain the ledger when a change updates versions, persistence, provisioning or an operational command.

## Maintain the handoff

For a feature change, link the owning code, add the normal user entry point and relevant reproduction, and list any persistence or compatibility implications. When a behavior differs by transport or requires the physical device, name that boundary in the PR and in this ledger. Keep pilot addresses, signing details, OPDS links, EPUBs, generated book art and observations from private sessions in the operator's private workspace. The public checkout should support useful verification with fictional data.
