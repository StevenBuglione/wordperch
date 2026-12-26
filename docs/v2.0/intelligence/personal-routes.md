# Where personal ChatGPT requests may run

**Decision · December 13, 2026 · [#47](https://github.com/StevenBuglione/wordperch/issues/47)** · [Support by device](support.md) · [Provider plan](providers.md#chatgpt) · [Personal accounts](personal-accounts.md) · [Qualification](qualification.md)

This record decides where a reader's own ChatGPT plan may fund a WordPerch request and who may approve it. It covers the Linux desktop app, native Android and iPhone, the household web reader and a paired TV. Text sign-in ([Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source)) and managed Codex voice ([App Server](https://learn.chatgpt.com/docs/app-server)) are separate integrations, with separate records. A verified sign-in alone grants no right to process a whole library or another reader's request.

**Update · December 17, 2026 · [#260](https://github.com/StevenBuglione/wordperch/issues/260).** The Linux desktop text route, the paired-TV companion practice and their loopback switches were retired with the device-side connector. ChatGPT plan explanations now run through server Codex with model picking ([#241](https://github.com/StevenBuglione/wordperch/issues/241)). The Linux desktop text record below is kept as history. See [Device-side runtime retired](implementation.md#device-side-runtime-retired-2026-12-17).

**What applies today · December 26, 2026.** A reader's plan runs on the household server, in the provider's own program and in a sandbox, on a sign-in the server keeps in that reader's vault. ChatGPT runs this way through Codex, for text and live voice, only for the admin who installs it and signs in with their own plan ([#170](https://github.com/StevenBuglione/wordperch/issues/170), [record](providers.md#chatgpt-and-codex-on-the-household-server)). For every other reader it stays denied, and the server refuses them. Claude runs for each reader who signs in ([record](#each-readers-claude-plan-on-the-household-server)). Phones, browsers and TVs ask the server and hold no plan. The decision below is the one of December 13, kept as history. Where it says that ChatGPT runs only on the reader's own desktop, this paragraph replaces it. Its other denials stand: no plan token in a browser or on a shared screen, and no plan that serves someone else.

## Decision of December 13, 2026

1. **Only the reader's own desktop may hold the credential and send the request.** The one permitted route is Explain on one placed highlight in the opt-in Linux personal preview, on a standalone loopback server with a disposable library. Everyday use on a real library is deferred to [#48](https://github.com/StevenBuglione/wordperch/issues/48) and [#46](https://github.com/StevenBuglione/wordperch/issues/46). This preview was retired in #260.
2. **The household server, shared screens and browser storage never hold a ChatGPT credential.** Plan-funded requests from or through the household server are **denied**, including server-held plan tokens as proposed in [#96](https://github.com/StevenBuglione/wordperch/issues/96) and [#101](https://github.com/StevenBuglione/wordperch/issues/101). Those proposals may still apply to other providers, local models or API billing, each with its own decision. The one exception is the server's operator: on December 14, 2026 the owner allowed their own ChatGPT plan through the Codex CLI route of [#170](https://github.com/StevenBuglione/wordperch/issues/170), on their own server, behind a switch that is off by default. Every other reader stays denied. The [record](providers.md#chatgpt-and-codex-on-the-household-server) gives the reading and what would lift the denial for them. A reader's own OpenAI API key is API billing, not a plan.
3. **Native phones and tablets: deferred.** Account controls stay in debug previews. There is no native inference or voice until OpenAI documents an eligible open-source mobile route.
4. **Web and TV as requesters: deferred.** A browser tab or paired TV may later ask the reader's own desktop to run one request ([#51](https://github.com/StevenBuglione/wordperch/issues/51)), approved there each time. The simulated practice was retired in #260.
5. **Managed Codex voice: deferred beyond the isolated preview.** It needs a separate login, has a separate cost and unresolved eligibility. It never reuses the text grant.
6. **Claude is decided separately.** Each reader's own Claude plan may run on the household server under [its own record](#each-readers-claude-plan-on-the-household-server), because Anthropic's carve-out covers an end user signing in to the unmodified binary where a platform hosts it.
7. **Kept developer lab sign-ins stay on the developer's own workstation.** They are an opt-in lab profile and never a reader route. See [developer lab credentials](#developer-lab-credentials).

Denial, a missing runtime or an unavailable provider leaves reading, saved notes and source-only study (passages, citations, quiz progress and grading) unchanged.

### Who can approve

Only the reader who owns the credential may approve, on the device that holds it, once per request. Each approval names the passage, model, account number and cost basis and starts with **Cancel** focused. None of the following can approve or widen a personal request:

- the household owner or an administrator;
- another reader;
- a TV, a browser tab, a saved model preference or favorite;
- an earlier approval or an **Allow for this book** setting.

Server grants only cover models running on the household server (`InferencePath.SERVER`, payer `local`). No server setting can open a personal route.

## Provider evidence

Retrieved December 13, 2026. Recheck before changing any route below.

| Source (date shown) | What it settles |
| --- | --- |
| [Sign in with ChatGPT terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) (effective November 4, 2026) | Requests must come from the user's local runtime, or a remote runtime only that user controls. One user's plan must not serve another user, and another user's activity must not trigger requests. Persistent tokens stay local and under the user's control. Pooling and sharing plan access are prohibited. Users must be able to use the plan without paying the app. Disclosure and consent are required, with express consent before background use. |
| [Open-source plan usage](https://developers.openai.com/siwc/token-sharing-open-source) (no date) | Covers open-source and locally hosted apps. Paid or remotely hosted apps use OpenAI's interest form. Each client is bound to one user and workspace and uses a stable host ID. |
| [Sign-in](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) (no date) | The system browser returns to an HTTP loopback callback on `127.0.0.1`. `chatgpt.tokens.use.direct` is the plan grant. Identity alone is a separate state. |
| [Profiles and sessions](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions) (no date) | Keep tokens in protected local or self-hosted runtime storage, never in browser storage, logs or analytics. Sign-out revokes the refresh token at the advertised endpoint without deleting the registered client. Plus usage limits are shared across apps. |
| [Preview limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) (no date) | Requires `store: false` and streaming. Audio and video input, transcription, image generation and hosted tools are excluded, including through Codex App Server. The text grant cannot carry voice. |
| [Self-hosted VMs](https://developers.openai.com/siwc/token-sharing-open-source/self-hosted-vms) (no date) | A user may move their own credential to their own VM. Host-specific attribution and revocation of transferred sessions are not yet available. |
| [Native mobile](https://developers.openai.com/siwc/native-mobile), [website](https://developers.openai.com/siwc/website), [client IDs](https://developers.openai.com/siwc/request-client-id) (no date) | Identity sign-in for selected commercial partners with registered, reviewed clients. App Links or Universal Links on mobile. The browser never receives tokens. No plan usage. |
| [App Server](https://learn.chatgpt.com/docs/app-server) (no date) | Local or open-source integrations may keep managed ChatGPT login. OpenAI recommends migrating to Sign in with ChatGPT and has never permitted this login for commercial or hosted services. The page as read documents no realtime voice method. |
| [Pricing](https://learn.chatgpt.com/docs/pricing) (no date) | First-party desktop voice costs $0.05 per minute against the Codex budget, or 1.25 credits per minute, separate from task tokens. Third-party billing is not stated. |
| [Service Terms §8](https://openai.com/policies/service-terms/) (updated November 13, 2026) | ChatGPT Voice output is for noncommercial use only, with no standalone recording or redistribution. |
| [Plan in other apps](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites) (relative date only) | Go, Plus, Pro and Business plans in participating apps, with supported open-source tools available to all users. Business administrators enable each app. Revoke at **Settings → Security and login → Login connections → Sign in with ChatGPT → Manage connection → Disconnect**. Disconnecting neither reverses recorded usage nor recalls data already sent. |
| [ChatGPT Voice](https://help.openai.com/en/articles/20001274-chatgpt-voice) (relative date only) | Voice limits vary by plan, workspace, region and parental controls. Audio is kept with the transcript for 30 days. |

These are WordPerch's reading of public documents, with no OpenAI approval or verification claimed. The questions below remain open.

## Surface records

### Linux desktop · text sign-in

*Retired in #260. Historical record.*

| Field | Record |
| --- | --- |
| Distribution | The reader builds WordPerch Personal from this MIT repository with `tools/dev/package-personal-desktop --explain`. There is no binary installer. It runs against a server the reader starts with `WORDPERCH_PERSONAL_PASSAGES=1` on numeric loopback. |
| Official integration | Sign in with ChatGPT for open-source apps. System browser, PKCE S256, state, nonce, `127.0.0.1` callback, stable host ID, Responses with `store: false`. |
| Account eligibility | The reader's own adult account that returns `chatgpt.tokens.use.direct`. Identity-only accounts get account controls only. A Business workspace needs its administrator's approval. WordPerch never infers eligibility from a plan name. |
| Request origin | The reader's own action in the WordPerch Personal tab. A one-use tab capability is held only in memory. The server binds session, reader, edition, passage and model, and rechecks them at release. |
| Credential owner | The reader. The token stays in Linux Secret Service on their desktop and never reaches the server, the browser or Git. |
| Payment boundary | The reader's ChatGPT plan allowance or credits. WordPerch charges nothing and never falls back to an API key, another account or another model. A lost outcome stays **unconfirmed**. |
| Revoke path | **Sign out and revoke** in Settings revokes the refresh token and clears local tokens. If revocation is unconfirmed, use ChatGPT **Login connections** as above. |
| Route | **Permitted as a preview:** one Explain per approval on a placed highlight of 12 to 450 characters in a disposable library. Other tasks, real libraries, images and background work are off. |
| Default-off controls | The `--explain` build, `WORDPERCH_PERSONAL_PASSAGES=1` (refused with a public origin, path prefix, non-loopback bind, second port or the connector demo), a plan-scoped account, a saved preferred model and a separate **Allow once** window. |
| Private book | **Keep this book private** removes the option. The server rechecks privacy before release. |
| Support wording | “Explain with ChatGPT: WordPerch Personal on Linux, preview. You approve each request on this computer. Your ChatGPT plan's limits apply. WordPerch does not charge you.” |
| Rollback | Revoke, close the app and restart without `WORDPERCH_PERSONAL_PASSAGES`. Saved explanations remain ordinary cited notes. Source-only study continues, as the after-disconnect fixture checks. |

### Linux desktop · managed Codex voice

| Field | Record |
| --- | --- |
| Distribution | Retired with the voice lab. It was a separate qualification build, run with `WORDPERCH_VOICE_TRIAL=1` on an explicit `127.0.0.1` bind and a disposable book. The server still serves a voice lab bundle only under that loopback switch. It was never offered to readers. |
| Official integration | Codex App Server managed ChatGPT login on a pinned binary (0.177.3 last verified). Realtime methods are experimental in the protocol source and undocumented on the current page. |
| Account eligibility | Unknown. Voice access varies by plan, workspace, region and parental controls. A text plan grant is no evidence. |
| Request origin | The reader's explicit Start in the preview on the same desktop. One synthetic command can produce one bookmark action. |
| Credential owner | The reader, through the Codex process in a fresh in-memory home. Nothing is written to WordPerch storage. A Codex CLI on the server is ignored (`WORDPERCH_CODEX_CLI_BIN`). |
| Payment boundary | The Codex usage budget, at a rate unknown for this integration. There is no API fallback and no text grant reuse. Voice output is noncommercial only, with no recording or export. |
| Revoke path | Acknowledged `account/logout` followed by an empty account. Provider-wide revocation is not established, so also check ChatGPT **Login connections**. |
| Route | **Deferred** beyond the isolated preview. Actions are decided in [#59](https://github.com/StevenBuglione/wordperch/issues/59). Reliability is measured in [#54](https://github.com/StevenBuglione/wordperch/issues/54). |
| Default-off controls | The separate build, `WORDPERCH_VOICE_TRIAL=1` (refused off loopback), explicit sign-in, then a separate Start for each session. |
| Private book | A privacy or edition change invalidates the pending grant. |
| Support wording | “Voice: Linux developer preview only. Uses a separate Codex sign-in and may use your Codex allowance. Not available in the reader.” |
| Rollback | Close the preview, confirm logout or report it unconfirmed and run the ordinary build. Bookmarks survive and the voice routes return 404. |

### Each reader's Claude plan on the household server

Added December 13, 2026 by [#69](https://github.com/StevenBuglione/wordperch/issues/69). This is a separate decision from the ChatGPT records above. Anthropic's rules, not OpenAI's, apply. The full record, with Anthropic's wording and the open questions, is in [providers.md](providers.md#claude-subscription).

| Field | Record |
| --- | --- |
| Distribution | The household server, off by default. The routes, Settings rows and QR screen are [#155](https://github.com/StevenBuglione/wordperch/issues/155). Developer lab today. |
| Official integration | Anthropic's unmodified Claude binary, verified by published digest, run by the server with one profile per reader. Sign-in is only Claude's own `claude auth login`. No Agent SDK. |
| Account eligibility | The reader's own Claude plan (`authMethod` `claude.ai`, first party). API key, Console and cloud-provider sign-ins are refused for this route. |
| Request origin | That reader's own action, from any of their devices. Never another reader, an administrator, a household default or a scheduled job. |
| Credential owner | The reader. The credential lives in Claude's own files in that reader's `0700` profile on the server. WordPerch never opens them and never returns them to a device. |
| Payment boundary | That reader's Claude plan limits. No pooling, borrowing between readers, Console, API key or other provider fallback. |
| Revoke path | **Sign out of Claude** runs `claude auth logout` in that profile, confirms signed out, then deletes the profile. If unconfirmed, sign out at claude.ai. |
| Route | **Permitted, default off:** one text Explain per approval, with every Claude tool, MCP server, hook, skill, plugin source, settings file and memory off. |
| Sign-in devices | Web, phone, tablet and desktop open Claude's page and pass Claude's one-time code to the reader's own login process. A TV only shows a single-use QR reference for the same reader's phone ([#101](https://github.com/StevenBuglione/wordperch/issues/101)). |
| Private book | **Keep this book private** removes the option, as for other providers once wired in [#155](https://github.com/StevenBuglione/wordperch/issues/155). |
| Support wording | “Explain with Claude uses your own Claude plan, signed in through Claude. Nobody else in your household can use it. WordPerch does not charge you.” |
| Rollback | Each reader signs out, the operator turns the route off. Reading and source-only study are unchanged. |

### Native Android and iPhone

| Field | Record |
| --- | --- |
| Distribution | Android debug APK only: `accounts()` is null unless `BuildConfig.DEBUG`, and always null on TV. The household build type is not debuggable. iOS requires both `DEBUG` and `WORDPERCH_ACCOUNT_PREVIEW`. The household iPhone update refuses a binary carrying the preview. |
| Official integration | None qualified. The open-source plan flow documents a `127.0.0.1` callback for desktops, CLIs and the user's own VMs. OpenAI's native mobile sign-in is identity-only for reviewed partner clients. |
| Account eligibility | Same as desktop text for the account controls. No inference eligibility is claimed. |
| Request origin | None. The previews list models and manage sessions without generating. |
| Credential owner | The reader. Android uses an AES-GCM vault wrapped by Keystore and excluded from backups. iOS uses a device-only Keychain item. Neither crosses to the server. |
| Payment boundary | None, because nothing generates. Listing models sends no reading content. |
| Revoke path | **Sign out and revoke** in the preview, then ChatGPT **Login connections** if unconfirmed. |
| Route | **Deferred.** Continue account-only work in [#49](https://github.com/StevenBuglione/wordperch/issues/49) and [#50](https://github.com/StevenBuglione/wordperch/issues/50). A phone may become a requester to the reader's desktop under [#51](https://github.com/StevenBuglione/wordperch/issues/51). |
| Default-off controls | Build type and compile flags. Release, household and store builds contain no account manager. |
| Private book | Not applicable. Source-only study is unchanged. |
| Support wording | “Phones and tablets: account preview in development builds only. No ChatGPT requests.” |
| Rollback | Revoke each session, then remove or replace the debug build. There is no server migration. |

### Household web reader

**History.** This record is about a plan the browser itself would use, which stays denied. A request the web reader sends through the server follows [what applies today](#where-personal-chatgpt-requests-may-run).

| Field | Record |
| --- | --- |
| Distribution | The Flutter web reader at `/reader/`, served by the household server to every reader. |
| Official integration | None. Website sign-in is identity-only for partners. Plan usage must originate from the user's own runtime, and tokens must stay out of browser storage. |
| Account eligibility | Not applicable. |
| Request origin | **Denied** as the origin of a plan-funded request. The desktop app that could open a loopback tab with a one-use offer was retired in #260. |
| Credential owner | None. No credential is kept on the server, in cookies, in IndexedDB or in local storage. |
| Payment boundary | Household models only, through a server grant, payer `local`. |
| Revoke path | Administrators revoke household model grants. There is no personal session to revoke. |
| Route | **Denied:** server-held or browser-held plan tokens, and plan requests from the household server. **Deferred:** the tab as a requester to the reader's own desktop ([#51](https://github.com/StevenBuglione/wordperch/issues/51)). |
| Default-off controls | No switch exists. The loopback trial switches were removed in #260. `WORDPERCH_VOICE_TRIAL` is refused with a public origin, path prefix or non-loopback bind. |
| Private book | **Keep this book private** limits a reader to sources. No model sees the book, wherever it runs. |
| Support wording | None. The earlier wording, “The website can't use your ChatGPT plan”, is no longer true for the admin who installed ChatGPT. |
| Rollback | Nothing to roll back. Reading and source-only study are unaffected. |

### Paired TV

| Field | Record |
| --- | --- |
| Distribution | The Android TV household build, paired as a display session to one reader. |
| Official integration | None. The TV has no sign-in, account controls or usage history. |
| Account eligibility | Not applicable. |
| Request origin | **Deferred.** A shared screen can be operated by anyone in the room, and OpenAI's terms forbid another user's activity triggering a request. The simulated companion practice was retired in #260. |
| Credential owner | None. The display API rejects model, provider, device and passage fields. |
| Payment boundary | None. |
| Revoke path | Disconnect the display. |
| Route | **Deferred** to [#51](https://github.com/StevenBuglione/wordperch/issues/51) after AI-08 and provider clarification. |
| Default-off controls | None. The companion practice switches were removed in #260. |
| Private book | Not applicable. A future route must recheck privacy at release. |
| Support wording | “TV: reading, sources and household models. Personal accounts stay on your phone or computer.” |
| Rollback | Nothing to roll back. |

## Developer lab credentials

Added December 13, 2026 for the live lab runs in [#54](https://github.com/StevenBuglione/wordperch/issues/54). The owner wants a test sign-in kept between lab runs so that each run doesn't need a new browser approval. Keeping it is a developer exception, not a reader route. Every reader surface above is unchanged.

| Field | Record |
| --- | --- |
| Where it may live | Only on the developer's own workstation, under the opt-in Codex lab profile `~/.local/state/wordperch/lab/codex`. The directory is mode `0700` and owned by that user. Never on the household server, remote builders, a shared screen, browser storage, the repository, a backup of WordPerch state or CI. |
| Who owns it | The developer's own ChatGPT account, signed in through the managed App Server browser flow. Never a reader's account, a shared login or a WordPerch service identity. |
| What it may do | Only explicitly started lab commands on synthetic material and disposable books. Never a real library, a scheduled or CI run, or a reader request. The voice route keeps its separate login and never reuses the text grant. |
| Refresh | Codex refreshes its own managed session inside the profile. WordPerch never reads, copies, prints or logs the token. A lab run that finds the account missing or expired asks for a fresh sign-in, with no fallback account or API key. |
| Revoke | The lab's separate `--sign-out` command sends `account/logout` and then verifies an empty account. If that is unconfirmed, disconnect at ChatGPT **Settings → Security and login → Login connections**, or use **Settings → Usage**, then delete the profile directory. Do this before lending, repairing or retiring the workstation, or on any suspicion of exposure. |
| Isolation | The profile is opt-in per command, and the default lab run still uses a fresh temporary home. Only `tools/dev` lab scripts start App Server with this profile. The server runs Codex only in its sandbox with tokens from the vault, and ignores `WORDPERCH_CODEX_CLI_BIN`. The web bundle, Android, iOS and TV builds contain no App Server launcher. Lab servers get a temporary `HOME`. Voice needs `WORDPERCH_VOICE_TRIAL=1` on loopback, which a household configuration cannot satisfy (`voice_trial` in the server's [`main.rs`](../../../crates/server/src/main.rs)). The household update refuses preview builds (`test_household.py`). |
| Conditions for #54 | The lab must refuse a profile that is not a `0700` directory owned by the current user, or that is a symlink or inside the repository. It must never pass the profile path to a WordPerch server process. It must keep provider diagnostics, account IDs and callback URLs out of logs. Add a test for each refusal and for `--sign-out` with the profile change. |

**Provider statements on keeping tokens locally,** retrieved December 13, 2026:

- The [Sign in with ChatGPT terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) (effective November 4, 2026) allow persistent token storage only if it is local and under the user's control.
- [Profiles and sessions](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions) (no date shown) asks for protected local or self-hosted runtime storage, kept out of browser storage, source control, logs and analytics, with one owner-only credential record per client and account.
- [App Server](https://learn.chatgpt.com/docs/app-server) (no date shown) says managed `chatgpt` login lets Codex store and refresh the tokens itself, without saying where. Local or open-source integrations may keep using it; commercial or hosted services may not.

None of these pages addresses a kept developer test profile specifically. This exception relies on the general local-storage rules above.

**Installed personal app lab.** Retired in #260 with the connector. The [#46 restart run](qualification.md#retired-device-side-checks) keeps its text sign-in in `~/.local/state/wordperch/lab/personal-desktop`, under the same workstation, `0700`, owner, symlink and repository refusals. The token sits in a lab GNOME Keyring on a private D-Bus inside that profile, so the desktop keyring is never read or changed. The lab never reads the keyring's files or prints tickets, callback addresses or tokens. Sign out with **Sign out and revoke** in the app's Settings and confirm **Revoked**, then run `teardown --delete`. If revocation is unconfirmed, use ChatGPT **Login connections** before deleting the profile. The December 13 run revoked its connection, and the profile held no live session afterward.

**OpenRouter free lab key.** Added December 13, 2026 for [#68](https://github.com/StevenBuglione/wordperch/issues/68) and [#17](https://github.com/StevenBuglione/wordperch/issues/17). With `--keep-signin`, the free route lab kept one OpenRouter key in `~/.local/state/wordperch/lab/openrouter`. That lab was removed with the connector in #260. The [server labs](provider-lab.md#openrouter-kept-lab-key) still read a key kept earlier and never write it.

- **Location.** The directory is `0700` and the files are `0600`. The same workstation, owner, symlink and repository refusals apply, and the profile must also be outside `~/wordperch-stable`.
- **Key.** It is a personal key made by OAuth PKCE, with a USD 0.01 limit and no reset. The limit is read back on every run. It can reach only `meta/muse-ember-1.1:free` through the `meta` endpoint, and send only the fixed fictional sentence.
- **Sign-out.** Delete the profile folder to erase the local key. Disabling or deleting it at [OpenRouter keys](https://openrouter.ai/settings/keys) is a separate step for the owner. Local erasure is not revocation.

**Live chat lab.** Added December 23, 2026 for [#227](https://github.com/StevenBuglione/wordperch/issues/227). The [live chat lab](provider-lab.md#live-chat-lab) keeps its Claude and ChatGPT sign-ins the way any WordPerch server does, inside a server of its own: ChatGPT's in that server's vault, Claude's in a volume of the lab's own Podman store, all under `~/.local/state/wordperch/lab/chat`. The owner makes each one in the lab's `setup`. The Codex lab profile above is never given to it. `sign-out` is a separate step. The refusals are tested in [`test_chat_lab.py`](../../../tools/dev/test_chat_lab.py).

**Claude lab.** The Claude reader lab is not part of the current server. It kept one lab reader's Claude sign-in in that reader's own volume. The volume was named with a key kept under `~/.local/state/wordperch/lab`, exactly as a server names reader volumes. Anthropic's installer placed the binary in `~/.local/state/wordperch/lab/claude-install`, so the developer's own `~/.local/bin`, `~/.claude` and `PATH` stayed untouched. Every lab step ran Claude only on the [agent runtime](../platform/agent-runtime.md#claude-on-the-runtime), in rootless Podman or Docker, behind the Anthropic-only egress proxy container. Its `--check` proved this without an account: a probe stood in for Claude in the same container, then Claude reported its status in an empty volume. Its `--sign-out` ran Claude's own `claude auth logout`, then required a signed-out status and a failed Explain before removing the volume and the kept folder. If a kept lab sign-in remains, sign out at claude.ai.

## Denied combinations and their tests

| Denied combination | Test |
| --- | --- |
| A task outside its provider's qualified path, a provider running for another reader, or a sign-in or handoff used by another reader. The household serves only server-granted text. | [`readers.rs`](../../../crates/providers/tests/readers.rs) `only_permitted_tasks_run_and_prechecks_and_reasons_apply`, `sign_ins_belong_to_one_reader_and_expire`, `a_handoff_is_redeemed_once_by_the_same_reader` |
| A household configuration (public origin, path prefix, non-loopback bind, second port) serving the voice lab's bundle. | No dedicated test. The server's `voice_trial` switch in [`main.rs`](../../../crates/server/src/main.rs) requires all of them. |
| A Claude connection serving another reader or granting anything but text Explain. A TV opening Claude's page or relaying its code. | `Identity::qualified` in [`providers.rs`](../../../crates/providers/src/lib.rs), [`readers.rs`](../../../crates/providers/tests/readers.rs), [`providers_claude.rs`](../../../crates/server/tests/intelligence_providers_claude.rs) and the AI accounts [conformance suite](../../../crates/conformance/src/suite/ai_accounts.rs) |
| Antigravity before the owner approves it, before the reader agrees, for someone under 18, or with a tool that isn't WordPerch's. | [`harness_plugin/antigravity.rs`](../../../crates/server/tests/harness_plugin/antigravity.rs) |
| Antigravity live voice before the owner agrees to its points, for any other reader or administrator, twice at once, or after it is turned off. | [`harness_plugin/antigravity_voice.rs`](../../../crates/server/tests/harness_plugin/antigravity_voice.rs) |
| A Claude binary that is wrapped, patched or unpublished, a shared or ambient profile, an API key or Console sign-in, any tool, MCP server, hook, skill or plugin source in the session, a passage on the command line, or an answer after cancellation. One reader finishing, redeeming or using another reader's sign-in or profile. A TV starting Claude's sign-in. | [`providers_claude.rs`](../../../crates/server/tests/intelligence_providers_claude.rs) `only_anthropics_unmodified_program_is_accepted`, `the_process_boundary_is_fixed`, `a_stopped_explain_kills_its_container`; [`readers.rs`](../../../crates/providers/tests/readers.rs) |
| A debug or account-preview binary reaching the household iPhone, or any preview reaching a household release. | [`test_household.py`](../../../tests/integration/test_household.py) `test_phone_rejects_simulator_debug_and_account_preview_binaries`, `test_rejects_mixed_incomplete_or_preview_flutter_packages_before_selection` |
| A kept developer lab sign-in reaching a server, release or household build. Lab servers get a temporary `HOME`. The server ignores a host Codex CLI. Voice is off without its loopback switch. The household update refuses previews. | The server's `voice_trial` switch, [`test_household.py`](../../../tests/integration/test_household.py). Profile refusal and `--sign-out` tests arrive with the #54 profile. |

The rows for real passages, the plan trial, the desktop account bridge and study after switching the personal route off were removed with their tests in #260. The voice opt-in and per-session grant rows went with the voice lab.

**Retired gates.** The account previews' release-build and TV gate and the browser offer check belonged to the earlier clients. They are not part of the Flutter clients.

## Needs provider clarification

Ask OpenAI before enabling any of these:

1. **Native mobile.** May an open-source Android or iOS app use plan usage with an on-device loopback callback? Or does it need the partner client and App Link flow, which is identity-only today?
2. **A reader's own self-hosted server.** Does a server that one person owns, but that other household members also use, count as “a remote runtime only that user controls”? Transferred-session revocation is not yet available.
3. **Shared displays.** May a request typed on a shared TV or browser, then approved on the credential holder's own desktop, count as that user's activity?
4. **Codex voice.** Is managed App Server login permitted for live voice in a local open-source reader? Which plans are eligible, how is usage billed and attributed, and does Service Terms §8 apply to that output?
5. **Revocation path.** The developer guide sends users to **Settings → Usage**, while the help center names **Login connections**. Which disconnects a WordPerch client?

## Recheck triggers

Disable the affected route until reviewed when any of these change:

- OpenAI's terms, eligibility, sign-in or preview limits;
- a new distribution (installer, app store or hosted service);
- payment or charging;
- the execution host;
- the task or modality;
- the Codex binary.

The record template is in [providers.md](providers.md#decision-record). Qualification gates are in [qualification.md](qualification.md#rollout-and-rollback).
