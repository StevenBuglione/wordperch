# Intelligence support by device

Reviewed December 26, 2026. See the [verification record](implementation.md) for scope and the tested configurations. The [personal route record](personal-routes.md) sets where a ChatGPT plan may fund a request and who approves it. Its [denied combinations](personal-routes.md#denied-combinations-and-their-tests) list the tests that enforce them. This covers the server and the Flutter reader. Check the running build before relying on a feature. A preview requires its own launcher or build and a disposable library.

## Reader controls

Every device uses the same accounts. They are connected in **Settings** and kept in the server's vault, and the server sends the request. No phone, browser or TV holds a plan or a key.

| Device and distribution | Reading and study | Personal accounts | Evidence and limits |
| --- | --- | --- | --- |
| Web on a household server | Source passages, saved notes, quizzes and recaps. Settings reflect server grants. | ChatGPT for the admin who installed it, Claude and OpenRouter for each reader who signs in. The server runs them. [Where requests run](personal-routes.md). | Production web reader, Chromium 156 on Linux over loopback HTTP. [iPhone Safari startup](../IMPLEMENTATION_STATUS.md#safari-startup) also worked on build 201 over HTTPS. [Independent Chromium profiles](qualification.md#independent-browser-profiles) recovered interrupted reviews. Home Screen recovery and mobile offline behavior remain open. |
| Android phones and tablets | Shared study and settings. | ChatGPT for the admin who installed it, Claude and OpenRouter for each reader who signs in. The server runs them. [Where requests run](personal-routes.md). | Checked on emulators with made-up accounts. |
| Native iPhone and iPad | Shared screens. | ChatGPT for the admin who installed it, Claude and OpenRouter for each reader who signs in. The server runs them. [Where requests run](personal-routes.md). | Checked on simulators with made-up accounts. |
| Paired Android TV | Source study and authorized server choices. Read-only model overview. | Uses the accounts of the reader it is paired with. It can't connect or remove one, and shows no usage history | [Paired API 36 emulator](qualification.md#paired-android-tv-study), 1920 × 1080 catalog and server isolation tests. Physical remote, approval handoff and accessibility review pending. |
| WordPerch Personal on Linux | Retired in #260. | The local account bridge, the personal Explain build and the plan route were removed with the desktop connector. See [Device-side runtime retired](implementation.md#device-side-runtime-retired-2026-12-17). | None current. |

## What each account can do

These restrictions apply across every device. Outside the named distribution keep the task disabled. A model advertised by a provider or listed as a favorite grants no new permission.

| Account and task | Decision | Evidence and remaining condition |
| --- | --- | --- |
| No model, no account | Available. Read and cite the confirmed passage, review a quiz or recap and record progress. | The source-only rehearsal below checked exact locations after the connector was disconnected. |
| Household server model | Explicit server grants only. Ask, word help, descriptions, Explain, Quiz and Recap use pinned profiles. Comparison and scheduled jobs have separate gates. | [Local checks](implementation.md#local-verification-record). A task needs its own grant and quality review. No personal fallback. |
| ChatGPT identity only | Account controls in the device previews only. | [Sign-in decision](implementation.md#where-to-resume), kept as history. The server's sign-in goes through Codex instead. |
| ChatGPT plan: chat, Explain, Ask, Quiz, Recap, X-Ray and Word help | Runs on the household server through OpenAI's Codex, for the admin who installed ChatGPT and signed in with their own plan. Off until then. Other readers are told it isn't available for their account | [The record](providers.md#chatgpt-and-codex-on-the-household-server), with OpenAI's wording and what still needs a live check. Its status in [qualification](qualification.md#chatgpt-and-codex-on-the-household-server) is unchanged. Browser-held plan tokens stay denied. The Linux desktop preview was retired in #260 |
| Codex App Server, voice | Live voice in the reader, on the same terms as ChatGPT text: only for the admin who installed it. The Linux desktop voice preview and its one bookmark command are retired | [The operator's voice](providers.md#the-operators-voice). The [preview's checks](qualification.md#voice-preview-controls) are history. Eligibility, billing and account revocation remain unqualified |
| OpenRouter key: every reading and study task | Runs on the household server through OpenCode, on the reader's own key, once the owner allows it. Free models only until the reader chooses otherwise. Removing the key here leaves it to the reader to delete it at OpenRouter | [How it runs](implementation.md#openrouter-through-opencode) and [route tests](providers.md#openrouter) |
| Claude plan: chat, Explain, Ask, Quiz, Recap, X-Ray and Word help | Each reader's own plan, hosted per reader on the household server, signed in through Claude itself. Off until an admin installs Claude. **Open Claude** stays available. | [Decision of December 13, 2026](providers.md#claude-subscription) and [live check](qualification.md#claude-per-reader-explain). No other reader, Console or API fallback. Anthropic has not reviewed this reading. |
| Antigravity personal account | Off unless the server's owner installs, approves and accepts the terms of the [plugin](providers.md#antigravity-plugin) ([#320](https://github.com/StevenBuglione/wordperch/issues/320)). Then for each adult reader's own Google account, after they agree to the disclosure. Not yet [qualified live](qualification.md#antigravity-plugin). | [Harness decision](providers.md#antigravity). It requires a managed container per reader ([#154](https://github.com/StevenBuglione/wordperch/issues/154)) with Google-only egress, the unmodified CLI over ACP, every tool but WordPerch's own refused, and telemetry off. The reader acknowledges that Google retains interactions with no stated period, that WordPerch sign-out was local only on the tested CLI 1.5.21, and that requests use shared quota. |
| Other accounts, generated images, recorded audio and arbitrary actions | Disabled. | Require a separately [qualified](qualification.md) task and deployment. |

## Sound and the microphone

Four different things are easy to mix up ([#58](https://github.com/StevenBuglione/wordperch/issues/58)). A page can report that sound plays while nobody hears it, and a phone can turn speech into text without WordPerch ever getting the sound. As of December 27, 2026:

| Where | The app says that it plays | Someone heard it, and from which output | Speech becomes text | WordPerch gets the microphone's sound |
| --- | --- | --- | --- | --- |
| Chromium on Linux | Tested: [recordings and music together](../platform/audiobooks.md), a live answer. Listen with a stand-in for the browser's voice | Not recorded | Tested with [made-up results](../../contributing/flutter-client.md#system-speech-prompt-and-tv-notes) in place of the browser's recognizer | Tested with a tone in place of a microphone (`flutter_voice.py`) |
| WebKit on Linux | Tested: recordings and music together | Not recorded | Not tested | Not tested |
| Safari on a real iPhone, iPad or Mac | Not tested | Not recorded | Not tested | Not tested |
| iPhone and iPad app | Simulator: recordings, music, and the two directions of a call | Reported by the owner: music and a live conversation (below). Whether over the loudspeaker, a cable or Bluetooth isn't recorded | The app has none of its own. The keyboard's microphone types | A real iPhone, by the report below. Otherwise only the simulator |
| Android phone and tablet app | Emulator: recordings and music. It has no voice for Listen | Not recorded | Not tested with a real recognizer | Not tested on a real phone |
| Android TV app | Emulator: recordings and music | Not recorded | Tested with a stand-in. The TV's own recognizer wasn't | Never. A TV has no live voice |

**Reported by the owner, not checked by us.** Which speaker or headphones were used isn't recorded for any of these.

- **Music on the iPhone:** December 23, 2026, build 253. It worked.
- **A live conversation on the iPhone with ChatGPT's voice:** December 23, 2026, build 247. It worked, with faults reported in the choice of voice, the sounds and a voice that changed during the call. They have been fixed since.
- **Antigravity's voice, device not recorded:** December 24, 2026, plugin 1.1.3. It was heard, and the call broke off at a question about a chapter. That was fixed in 1.1.5.

Nobody has recorded what happens when headphones are taken off, a Bluetooth headset is changed or another app starts to play on a real device. The rules for it are tested with [a simulated phone](../platform/background-music.md) only.

Live voice stays off until an admin turns on a service for it and the reader agrees. Listen, dictation and recordings are on everywhere, also where nobody has recorded hearing them.

## Disable and verify

1. Stop new approvals. Use the [account's own controls](personal-accounts.md) to revoke or remove the intended session. If a request may already have left the device, keep the outcome unconfirmed until independently reconciled. Never resubmit to determine its status.
2. On the disposable installation, unset `WORDPERCH_VOICE_TRIAL`. The other trial switches were removed in #260. Remove `WORDPERCH_MODEL_COMPARISON` if testing the comparison rollback. Run the ordinary server and web bundle against the same data. Preserve the library, key and history.
3. Run `python3 -I tests/integration/intelligence_demo.py` against the packaged server. This creates its own server and reader. Never point it at a reading installation. The `--trial` connector rehearsal was removed in #260.
4. In the December 13 packaged rehearsal (before #260), the old offer and pairing routes returned 404. Two expired job claims lost their leases, retained unknown outcomes and published nothing. An existing completion receipt survived. The same signed-in reader received a source-only recap and quiz. Every citation matched its exact passage, and no new model usage appeared. The [voice rehearsal](qualification.md#voice-preview-controls) separately verified that the saved bookmark survived disabling voice.

These results cover synthetic fixtures and feature rollback on the current schema. See [qualification](qualification.md#rollout-and-rollback) for release decisions, backup and recovery.
