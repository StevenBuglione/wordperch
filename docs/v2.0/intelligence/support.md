# Intelligence support by device

Reviewed December 13, 2026. See the [verification record](implementation.md) for scope and the tested configurations. This covers the Kotlin server and shared Compose reader. Check the running build before relying on a feature. A preview requires its own launcher or build and a disposable library.

## Reader controls

| Device and distribution | Reading and study | Personal accounts | Evidence and limits |
| --- | --- | --- | --- |
| Web on a household server | Source passages, saved notes, quizzes and recaps. Settings reflect server grants. | No personal credential store or paid requests in the website. | Production Kotlin/Wasm, Chromium 156 on Linux over loopback HTTP. [iPhone Safari startup](../IMPLEMENTATION_STATUS.md#safari-startup) also worked on build 201 over HTTPS. [Independent Chromium profiles](qualification.md#independent-browser-profiles) recovered interrupted reviews. Home Screen recovery and mobile offline behavior remain open. |
| Android phones and tablets | Shared study and settings. | Only the debug preview exposes ChatGPT plan preferences and OpenRouter account controls. No personal inference. | API 36 emulator [browser launch and cancellation](personal-accounts.md#live-account-checks) and [recovery in four processes](qualification.md#account-recovery-after-restart) with synthetic credentials. Real device persistence and release sign-in remain open. |
| Native iPhone and iPad | Shared screens. | A separate opt-in Debug build includes ChatGPT account controls and [plan preferences](qualification.md#personal-model-preferences). Normal builds keep them off. | [Synthetic native checks](qualification.md#native-apple-account-preview) cover loopback and Keychain across launches. Actual provider approval, system-browser return, device persistence and remote logout are open. |
| Paired Android TV | Source study and authorized server choices. Read-only model overview. | No personal login, usage history, companion approvals or plan spending. | [Paired API 36 emulator](qualification.md#paired-android-tv-study), 1920 × 1080 catalog and server isolation tests. Physical remote, approval handoff and accessibility review pending. |
| WordPerch Personal on Linux | Same web reader with an isolated local account bridge. | ChatGPT and OpenRouter sign-in and removal preview with [ChatGPT model selection](qualification.md#personal-model-preferences). An opt-in [personal Explain build](personal-accounts.md#explain-a-saved-highlight) connects the preferred model to a placed highlight. | [Personal account checks](personal-accounts.md#dashboard-checks) and [synthetic recovery in Secret Service](qualification.md#account-recovery-after-restart). A real account across packaged app restarts still needs verification. |

## What each account can do

These restrictions apply across every device. Outside the named distribution keep the task disabled. A model advertised by a provider or listed as a favorite grants no new permission.

| Account and task | Decision | Evidence and remaining condition |
| --- | --- | --- |
| No model, no account | Available. Read and cite the confirmed passage, review a quiz or recap and record progress. | The source-only trial below checks exact locations after the connector is removed. |
| Household server model | Explicit server grants only. Ask, word help, descriptions, Explain, Quiz and Recap use pinned profiles. Comparison and scheduled jobs have separate gates. | [Local checks](implementation.md#local-verification-record). A task needs its own grant and quality review. No personal fallback. |
| ChatGPT identity only | Account controls only. | [Sign-in decision](implementation.md#where-to-resume). A verified plan grant is separate. |
| ChatGPT plan, Explain | Single-reader Linux desktop preview. A saved model choice and one independent approval cover one placed highlight. | [Saved passage verification](qualification.md#saved-passage-explain). No automatic second request. Real library use, other tasks, images and background jobs remain off. |
| Codex App Server, voice | Linux desktop voice preview only. A separate managed session permits one synthetic bookmark command in the sample book. On-screen feedback and a per-session estimate were tested with fixtures. Unknown usage may still cost credits. | [Interrupt and rollback](qualification.md#voice-preview-controls). No general tools. Live billing, account revocation scope and device audio remain unqualified. |
| OpenRouter personal credits | Account controls only. Local removal leaves remote key management with the reader. | [Route tests](providers.md#openrouter). No live generation until endpoint, privacy, connected keys and actual cost are verifiable. |
| Claude subscription | External link only. No automatic passage transfer or Console fallback. | [Eligibility decision](providers.md#claude-subscription). No in-app subscription session. |
| Antigravity personal account | No reader task enabled. | [Harness decision](providers.md#antigravity). Tool isolation, billing, retention and remote revocation remain open. |
| Other accounts, generated images, recorded audio and arbitrary actions | Disabled. | Require a separately qualified [task and deployment](../../../shared/core/src/commonMain/kotlin/wordperch/study/providers/Capabilities.kt). |

## Disable and verify

1. Stop new approvals and close the personal runtime. Use the [individual account controls](personal-accounts.md) to revoke or remove the intended session. If a request may already have left the device, keep the outcome unconfirmed until independently reconciled. Never resubmit to determine its status.
2. On the disposable installation, unset `WORDPERCH_CONNECTOR_DEMO`, `WORDPERCH_PLAN_TRIAL`, `WORDPERCH_NOTES_TRIAL`, `WORDPERCH_HIGHLIGHT_PRACTICE` and `WORDPERCH_VOICE_TRIAL`. Remove `WORDPERCH_MODEL_COMPARISON` if testing the comparison rollback. Run the ordinary server and web bundle against the same data. Preserve the library, key and history.
3. Follow the [packaging steps](qualification.md#rehearse-connector-upgrades-and-voice-interruptions) and run `python3 -I tests/integration/intelligence_demo.py --trial` with the packaged dependencies. This creates its own server and reader. Never point it at a reading installation.
4. In the [packaged rehearsal](../../../tests/integration/intelligence_demo.py), the old offer and pairing routes returned 404. Two expired job claims lost their leases, retained unknown outcomes and published nothing. An existing completion receipt survived. The same signed-in reader received a source-only recap and quiz. Every citation matched its exact passage, and no new model usage appeared. The [voice rehearsal](qualification.md#voice-preview-controls) separately verified that the saved bookmark survived disabling voice.

These results cover synthetic fixtures and feature rollback on the current schema. See [qualification](qualification.md#rollout-and-rollback) for release decisions, backup and recovery.
