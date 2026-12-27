# Intelligence support by device

Reviewed December 27, 2026, at build 296 and the changes after it. See the [verification record](implementation.md) for scope and the tested configurations. The [personal route record](personal-routes.md) sets where a ChatGPT plan may fund a request and who approves it. Its [denied combinations](personal-routes.md#denied-combinations-and-their-tests) list the tests that enforce them. This covers the server and the Flutter reader. Check the running build before relying on a feature. A preview requires its own launcher or build and a disposable library.

## Reader controls

Every device uses the same accounts. They are connected in **Settings** and kept in the server's vault, and the server sends the request. No phone, browser or TV holds a plan or a key.

| Device | Reading and study | Personal accounts | Evidence and limits |
| --- | --- | --- | --- |
| Web reader | Source passages, saved notes, quizzes and recaps | Connect, use and disconnect | Chromium 156 and Playwright's WebKit on Linux, with made-up accounts. The live chats of December 26 used the web reader. Safari on a real device isn't tested ([browsers](../release-readiness.md)). |
| Android phones and tablets | The same | Connect, use and disconnect | Emulators with made-up accounts |
| iPhone and iPad | The same | Connect, use and disconnect | Simulators with made-up accounts |
| Paired Android TV | The same, for the reader it is paired with | Uses them. It can't connect or remove one: it shows a code to scan, and the phone signs in. It shows no usage history. | [Paired API 36 emulator](qualification.md#paired-android-tv-study) and server isolation tests. A remote in someone's hand isn't tested. |

## Who may use an account, and where

An account runs in one of three settings. The decision depends on who runs the server and whose account it is, never on the device in front of the reader.

| Setting | What it means |
| --- | --- |
| **Own server** | The person signed in is the admin who runs this server at home. |
| **Someone else's server** | A reader signs in on a server that a family member or friend runs. |
| **Hosted or sold** | WordPerch run as a paid or public service, or with an AI program already inside. |

Every account needs a Linux server with rootless Podman. All live evidence is from Linux on x86-64. Arm64 has none.

## What each account can do

Each row is one record: an account, a task, and the decision for each setting. **On** means an admin can turn it on and it was seen working with a real account. **On, not seen live** means an admin can turn it on, but only stand-ins have shown it. **Off** means the server refuses it. A model a provider advertises, or one a reader marks as a favorite, grants nothing new.

No account works on a new server. Each one waits until an admin turns it on, and then until the reader signs in.

| Account | Task | Own server | Someone else's server | Hosted or sold | Evidence, and what is missing |
| --- | --- | --- | --- | --- | --- |
| None | Read, cite a passage, review saved cards, keep notes by hand | On | On | On | Needs no AI and no approval |
| **Claude** plan | Chat with the book tools | On | On, not seen live | Off | [Two live chats](implementation.md), December 26, 2026, Claude Code 2.1.337. Missing: stopping a real answer half-way |
| | Explain | On | On, not seen live | Off | [Live run](qualification.md#claude-per-reader-explain), December 14, 2026, one passage from a lab. Missing: the same from the app |
| | Quiz, recap, X-Ray, word help | On, not seen live | On, not seen live | Off | [Claude's tests](../../../crates/server/tests/intelligence_providers_claude.rs) |
| | Notes that keep themselves | On | On, not seen live | Off | [Live trial](notebook.md#the-live-trial), December 23 and 24, 2026, 9 requests with made-up sessions |
| **ChatGPT** plan, through Codex | Chat with the book tools | On | Off | Off | Live chats on December 22 and [26](implementation.md), 2026, Codex 0.180.0. Missing: a refreshed or refused sign-in, and stopping half-way |
| | Explain, quiz, recap, X-Ray, word help | On, not seen live | Off | Off | [Codex's tests](../../../crates/server/tests/intelligence_providers_codex.rs) |
| | Notes that keep themselves | On | Off | Off | The same trial, 10 requests |
| | Live voice | On. It has its own switch | Off | Off | [Reported by the owner](#sound-and-the-microphone), not checked by us: a conversation on the iPhone, December 23, 2026, build 247, with faults that were fixed since. [How it works](providers.md#the-operators-voice). Missing: a recorded call with the current build |
| **OpenRouter** key, through OpenCode | Explain | On, with a free model | On, not seen live | Off | [Live run](qualification.md#openrouter-through-opencode), December 14, 2026, OpenCode 2.5.1. Missing: a paid model, zero data retention, a rate limit |
| | Chat, quiz, recap, X-Ray, word help, notes | On, not seen live | On, not seen live | Off | [OpenCode's tests](../../../crates/server/tests/intelligence_providers_opencode.rs) |
| **Antigravity** plugin | Chat and every other typed task | On, not seen live | On, not seen live | Off | A typed answer [failed on December 23, 2026](qualification.md#antigravity-plugin) with plugin 1.1.1. None is on record with a later one. Leave it off for readers until one is |
| | Live voice | On | Off | Off | [Real calls](providers.md#antigravity-in-real-calls), December 24, 2026, up to plugin 1.1.4. Missing: interrupting an answer, and the shorter wait since 1.1.6 |
| **A voice service the owner connects** | Live voice | On, not seen live | On, not seen live | Off | [Voice agents](../platform/voice-agents.md#limits) |
| OpenAI key, models on the owner's own computer, generated images from other services, any other account | Everything | Off | Off | Off | The server has no such provider |

Why each decision reads as it does:

- **Claude:** [decision of December 13, 2026](providers.md#claude-subscription). Each reader uses their own plan in Anthropic's own program. Anthropic hasn't reviewed this reading.
- **ChatGPT:** [record of December 14, 2026](providers.md#chatgpt-and-codex-on-the-household-server). Only the admin who installs it and signs in with their own plan. Other readers are refused at every step, until OpenAI answers for their case.
- **OpenRouter:** [how it runs](implementation.md#openrouter-through-opencode). Free models only until the reader chooses otherwise. Removing the key here leaves it to the reader to delete it at OpenRouter.
- **Antigravity:** [harness decision](providers.md#antigravity). The owner installs it and accepts its terms, and each adult reader agrees to what Google keeps.
- **Hosted or sold:** no provider's record covers it. The server can't tell that it is sold, so this one rests on the terms and not on a check in the code. Ask each provider first.

The tests named here use stand-ins. They show what WordPerch does, not what a provider does.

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

## Turn an account or a task off

An admin turns an account off under **Settings › Your server › Plugins**, or live voice under **Advanced › AI programs and services**. A plugin can also be removed. No restart is needed. Typed tasks have no switches of their own: they stop with their account. If the server's own settings file names OpenRouter in `WORDPERCH_AI_PROVIDERS`, only turning off its plugin stops it.

| | What happens |
| --- | --- |
| A running answer, explanation, quiz or recap | It ends within about a second, and its container goes. The reader sees "Your server doesn't offer this AI account any more. Choose another in Settings." |
| One that was waiting its turn | It ends too, and is never sent |
| A running call | It ends within about a second, and the microphone closes. The reader sees "This voice was turned off on your server. Choose another in Settings." |
| Notes being written | They stop. Nothing the reader kept is lost. Once an account can do it, the reader can try again, and new notes on that book take the waiting ones along |
| A tool the program still asks for | Refused. It gets nothing more from the book |
| A new question | Refused before anything is sent |
| Chats, saved answers, notes and cards | Stay readable. Another account can go on in the same chat |
| Helpers | Go on. They ask no AI |
| The reader's sign-in | Stays until the reader disconnects it, so turning the account on again needs no new sign-in |

Three other ways to end it work as quickly:

| | A running answer | A running call | What stays |
| --- | --- | --- | --- |
| An admin takes away a reader's right to use AI | It ends with "AI is turned off for you on this server. Its owner can turn it on for you." Nobody else's answer is touched | It ends with the same words | Chats, notes and cards stay readable |
| The reader signs out of the AI account on another device | It ends with "ChatGPT is signed out", or the account's own name, and where to sign in again | It ends and says that the account needs a new sign-in. The sign-out waits for the call to close and then goes through | Everything but the sign-in |
| The reader's device is signed out of WordPerch from another one | It goes on and is kept in the chat, because it belongs to the reader and not to the device. The signed-out device hears no more of it | It ends and asks for a new sign-in | Everything, on the other devices |

What had already reached the provider can't be called back. WordPerch never sends a stopped question again by itself.

A restored backup never turns an account on: what is off on the server stays off.

### Rehearsal on the current server

December 27, 2026, with stand-ins for every program and service. No real account was used. These tests run in the gate:

| What was in use | Test |
| --- | --- |
| A running and a waiting answer. Turned on again, it answers | [`crates/providers/tests/readers/offered.rs`](../../../crates/providers/tests/readers/offered.rs) |
| Each real switch, read by an account that is already in use | `an_account_already_in_use_notices_that_the_owner_turned_it_off` in [`beside.rs`](../../../crates/server/tests/opencode_harness/beside.rs) |
| Claude's container | `turning_claude_off_kills_the_container_of_the_explain_that_is_running` in [`intelligence_providers_claude.rs`](../../../crates/server/tests/intelligence_providers_claude.rs) |
| A chat with a kept helper, then another account in the same chat, and a tool asked for afterwards | [`switched_off.rs`](../../../crates/http/src/api/ai/space/tests/switched_off.rs) |
| Notes | `turning_the_account_off_ends_the_notes_and_none_are_lost` in [`limits.rs`](../../../crates/http/src/api/tidying/tests/limits.rs) |
| A call with ChatGPT's voice, for each of its three switches | `turning_the_voice_or_the_account_off_ends_the_call_that_is_running` in [`intelligence_voice.rs`](../../../crates/server/tests/intelligence_voice.rs) |
| A call with the owner's own voice service | `a_running_call_is_lost_once_the_owners_voice_service_is_disconnected` in [`agents.rs`](../../../crates/http/src/api/voice/agents.rs) and `a_call_ends_when_its_voice_is_gone` in [`live.rs`](../../../crates/server/tests/intelligence_voice/live.rs) |
| The plugin of Claude, ChatGPT or OpenRouter turned off, read by an account that is already in use. ChatGPT's, with a call running | `an_account_already_in_use_notices_that_its_plugin_was_turned_off` in [`beside.rs`](../../../crates/server/tests/opencode_harness/beside.rs), `turning_chatgpts_plugin_off_ends_the_call_that_is_running` in [`intelligence_voice.rs`](../../../crates/server/tests/intelligence_voice.rs) |
| Antigravity's plugin turned off and removed, with a call running | `turning_the_plugin_off_or_removing_it_ends_the_conversation_and_every_answer` in [`antigravity_voice.rs`](../../../crates/server/tests/harness_plugin/antigravity_voice.rs) |
| A reader who may no longer use AI: one of two running answers, a chat, a call | `taking_ai_away_from_one_reader_ends_their_answer_and_no_one_elses` in [`offered.rs`](../../../crates/providers/tests/readers/offered.rs), `taking_ai_away_from_a_reader_ends_their_answer_and_keeps_the_chat` in [`switched_off.rs`](../../../crates/http/src/api/ai/space/tests/switched_off.rs), `a_call_ends_when_ai_is_turned_off_for_its_reader` in [`ended.rs`](../../../crates/http/src/api/mcp/tests/spoken/ended.rs) |
| An account signed out on another device: an answer, a call with ChatGPT's voice, one with Antigravity's | `signing_out_elsewhere_ends_the_answer_and_names_the_reason` in [`offered.rs`](../../../crates/providers/tests/readers/offered.rs), `signing_out_of_chatgpt_on_another_device_ends_the_call_and_the_sign_in` in [`intelligence_voice.rs`](../../../crates/server/tests/intelligence_voice.rs), `a_chat_waits_its_turn_and_signing_out_ends_the_conversation` in [`antigravity_voice.rs`](../../../crates/server/tests/harness_plugin/antigravity_voice.rs) |
| A device signed out of WordPerch while an answer runs | `a_device_signed_out_elsewhere_hears_no_more_of_the_answer_that_goes_on` in [`switched_off.rs`](../../../crates/http/src/api/ai/space/tests/switched_off.rs) |
| What the call's screen says for each of these | `a call ended by … says that and not a lost line`, once for each reason, in [`reader_voice_live_test.dart`](../../../apps/flutter/test/reader_voice_live_test.dart) |
| A call with Antigravity's voice | `turning_voice_off_ends_the_conversation_that_is_running` in [`antigravity_voice.rs`](../../../crates/server/tests/harness_plugin/antigravity_voice.rs) |

The rehearsal found these faults, all fixed:

- A running answer, and a running call with ChatGPT's voice or the owner's own service, weren't told that the account had been turned off, so they went on to their end. Now they look once a second.
- An answer went on after its reader had lost the right to use AI. Only its next look into the book was refused.
- Signing out of ChatGPT during a call failed, because the sign-out waited for the call and gave up.
- An answer ended by a sign-out only said "Stopped". A call ended by a switch said "Connection lost". Both now give the reason.
- A device signed out from another one still received the running answer until its connection closed.

**Not covered:** a real program stopped half-way, and what its provider then counts.

See [qualification](qualification.md#rollout-and-rollback) for release decisions, backup and recovery.
