# Moving the WordPerch client to Flutter

[Objective #249](https://github.com/StevenBuglione/wordperch/issues/249) covers the Playground and the user interface. The Kotlin server owns the library, accounts, durable state and migrations throughout. The current Compose clients remain supported until their replacements pass the release gates.

## 1. Compare before converting

[Review #250](https://github.com/StevenBuglione/wordperch/issues/250) freezes [the Kotlin design](https://github.com/StevenBuglione/wordperch/tree/0fc2f152278143116a1e92fa8a91528ee333a847/ui/catalog) at `0fc2f152278143116a1e92fa8a91528ee333a847`. This is a design reference. Use main for current client and server behavior. [Build and review the comparison](../../apps/flutter/README.md).

The reviewer should try the following with Play off as well as with it on.

| Screen | Evidence to inspect |
| --- | --- |
| Home and details | Select a cover, follow its movement into the centered position, read the metadata, move between chapters and return to the shelf. Check the cover-derived lighting, scroll continuity, hit areas and focus. |
| Reader | Start paused, set WPM, seek, play, pause, change mode and inspect X-Ray. The black stage keeps only the word and progress. Watch for jumps at play and pause. |
| Ask | Change book or choose the library, ask a question, open a source and save the answer. Start a voice sample deliberately. Check the difference between remote, pointer and touch input. |
| Notebook | Hide and restore the rail, edit a document, start with a blank page and insert a passage. Check the private phone view when starting from the TV. |

Record the decision and discrepancies in #250 per screen and display. The decision can be approval, changes requested, or a stop pending technical evidence. An acceptably similar image on a desktop does not qualify native text input, frame pacing or TV controls. **Stop here until the owner reviews the comparison.**

## 2. Bring the complete Playground across

[Design and interaction parity #251](https://github.com/StevenBuglione/wordperch/issues/251) begins after that decision.

1. Inventory the frozen catalog, mobile and TV companions, deep links and scripted steps against current product requirements. Include #248, #111, #247 and #211. Give each independent task an owner, reference, route, mock state, verification recipe and disposition. Track intentional differences.
2. Promote validated typography, focus, spacing, materials, motion and navigation into one reusable Flutter kit. Use available bounds, input and accessibility settings in the clients. Named dimensions belong to the review harness. Keep application state independent of view size, route and rotation.
3. Prove the document model first. Compare candidate editors against the same multiline selection, undo, clipboard, IME, hardware keyboard, RTL, tables, citations, block identity, accessibility and web tests. Evaluate maintenance, license, export and migration cost. Validate permissioned voice suggestions, diff review, undo, anchored sources and bounded interactive answers before choosing a package.
4. Convert by end-to-end task, starting with library, discovery, details, search, authors and series. Follow with reading, listening, Ask and Notebook, then setup, settings, accounts, role-gated admin and recovery. Preserve all tours, gestures, error states, empty states, paper appearance, reduced motion and direct entry. Exercise both scripted and unscripted paths on each preset.
5. Keep fixtures and test adapters outside production services. Record visual and input differences against the frozen baseline for owner review. Reuse the approved widgets in production.

## 3. Connect clients to durable behavior

[Client boundary and continuity #252](https://github.com/StevenBuglione/wordperch/issues/252) requires reviewed design parity.

- Map every use of Kotlin shared/core and shared/client to a server contract, deterministic Dart implementation or narrow native integration. Preserve position and coverage semantics with common fixtures, including `./tools/verify fixture-parity`. Retain server dependencies until proven unused.
- Exercise a disposable server and library. Test pagination, sync, offline edits, idempotent retry, conflicting revisions, download recovery, spoiler scope and cross-device handoff. Upgrade real schema shapes with synthetic data. Verify note anchors, progress, settings, account isolation and authorization after upgrade, restart and rollback.
- Preserve the private browser origin, subpath, callbacks, storage keys and identity. On native hosts preserve package and bundle IDs, signatures, keychain groups and data containers. Prove media controls, backgrounding, accessibility, input and permissions per platform. Keep the [Intelligence qualification gates](../v2.0/intelligence/qualification.md). Never move server secrets or personal providers into the Playground.

## 4. Qualify, release and retire

[Device qualification and retirement #253](https://github.com/StevenBuglione/wordperch/issues/253) follows contract and recovery evidence.

- Compare release builds under matching device, OS, power and refresh conditions. Record startup to first usable control with cold and warm caches, transferred bytes, peak memory, frame-time distributions and missed refreshes through book selection, shelf scroll, RSVP, keyboard opening, document editing and rotation. Repeat runs on the same hardware and report medians and tails. Compare against the current Kotlin build and review budgets before cutover. Keep development tools and the comparison shell out of these measurements.
- Require browser qualification in Safari on iPhone, Chromium, Firefox and WebKit, including a cached upgrade, failing network and deep links. Exercise native iPhone, iPad, Android phone/tablet and BRAVIA with physical keyboards, assistive technologies and D-pad. Include portrait and landscape, text scaling, focus restoration, speaker interruption and private handoff. Record the app build, hardware, OS, transport, input and observed result for each.
- Rehearse backup, restore, upgrade and rollback with disposable copies. Confirm the previous build can reopen data or provide a tested recovery path. Collect owner approval before device replacement and release. Stage distribution, verify each target and keep a known-good rollback during the agreed observation period.
- After final approval and observation, remove obsolete Compose UI, superseded app hosts, stale pipelines and duplicate Playground tools. Audit module dependencies and refresh contributor, release, verification and agent guidance. Preserve required native bridges, the Kotlin service, its migrations, contract tests and a recoverable Git checkpoint. Prove clean builds and recovery from a fresh checkout.

Closing #249 requires linked evidence from all four phases.
