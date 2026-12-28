# Signing in to AI providers

Each reader signs in to an AI provider with their own account, from any of their devices except the TV ([#101](https://github.com/StevenBuglione/wordperch/issues/101)). AI runs on the server, so the device is only where the reader gives consent. The provider's token stays on the server, in that reader's [vault](../platform/credential-vault.md) or in their own sandbox volume. No answer, log or client ever holds it.

## Decided

- **Where sign-in happens.** Web, phone, tablet and desktop can sign in. A paired TV can't: it shows each provider's state, "Connect from your phone or the web", and a QR code. The server tells them apart by credential: a reader session can sign in, and a TV's display credential can only read the state and make a QR reference for the reader who approved it. A client header names the surface (`X-WordPerch-Surface`), but it can't turn a TV into a reader. A TV never holds a reader session.
- **Screen.** Settings → Intelligence has **Your AI accounts**, a row per provider. Each row says Not connected, Connected · last used …, or Needs sign-in again. Since [#27](personal-accounts.md#what-a-reader-sees) it is the reader's one list of AI accounts. `GET /api/v2/me/ai` also returns each provider's declared `tasks`, `cost` and `dataHandling` for the Permissions section and the sign-in sheet.
  - **Connect** opens the standard sheet. For a device code, it shows the code large, in fixed-width cells, with **Copy code**, **Open sign-in page**, a calm spinner with "Waiting for you to finish signing in…", and **Scan to sign in on another device**.
  - For a key provider, the sheet has a masked "Paste your API key" field instead. For a paste-code provider, it has the sign-in page and a masked field for the provider's code.
  - On success the sheet shows a check and closes itself. Expired, refused and cancelled sign-ins each say so, say that nothing was saved, and offer to start again.
  - **Disconnect** asks first, and says how to end the sign-in at the provider too.
  - On a TV each row is read-only, and **Show QR** opens the same sheet with only the QR code. The reader's phone scans it and signs in there, and the TV notices the connection.
- **QR handoff.** The QR code is a link to the reader app, `/reader/?connect=<provider>&handoff=<reference>`. The reference is single-use, expires after five minutes and is bound to the reader who made it. The web app takes it out of the address at once and opens Settings → Intelligence. The phone that redeems it must be signed in as the same reader. It then starts the provider's own sign-in there. A reused or expired reference, or another reader's phone, is refused.
- **Flows.** These come from the plugin contract's `SignInMethod`. None needs an inbound connection to the server.
  - **Device code** (`DEVICE_CODE`, RFC 8628). The reader enters the code on the provider's own page, from any device, and the server collects the token itself. The page must be on the provider's declared host, over https. Polling follows the provider's interval and slows down when told to. It stops at expiry, at a refusal or when the reader cancels, with no silent retries. `DeviceCodeAccounts` seals the access and refresh tokens in the reader's vault slot. The screen either watches the reader's state or confirms with an empty code. The confirmation then waits for the provider's answer, as the plugin contract's `SignIn.userCode` describes.
  - **Paste the provider's code** (`PASTE_CODE`, such as Claude's `claude auth login`). The code is passed once to that reader's own sign-in on the server.
  - **OAuth relayed by the app** (`OAUTH_RELAY`). Not built, because no provider needs it. See [what each provider offers](#what-each-provider-offers-and-allows).
  - **API key.** The vault's own route, `PUT /api/v2/me/credentials/{kind}/{provider}`.
- **Endpoints and client.** A device-code provider declares its sign-in in its manifest, as `DeviceSignIn` in its declaration. It names one host, the device, token and optional registration endpoints, the host of the page the reader is sent to, and the scope. Every address must be https on that host or under it, on the default port, with no user part. Core refuses a declaration that strays at registration, builds the sign-in only from those addresses (`DeviceAuthorization.declared`), and checks the page the provider names again on every sign-in. It never follows a redirect. The client is one of two kinds:
  - a public client id the provider publishes for self-hosted apps (`clientId`);
  - a registration endpoint (`registrationEndpoint`), where core registers this household once, as a public client for the device and refresh grants (RFC 7591). It keeps the id in the server's settings, so a restart doesn't register again. It asks for no secret and keeps none, even if the provider sends one.

  A provider that only issues clients to a registered app owner needs a client id the owner enters. That is a later slice.
- **Refresh.** The vault keeps each token with when it expires and when to refresh it. The refresh is due five minutes before expiry, plus up to five more minutes of jitter, so readers' refreshes spread out. It is never due before halfway through the token's life. A sweep every minute refreshes tokens that are due, and a task that finds its token due refreshes it first. One refresh runs at a time for each reader, so a rotated refresh token is never used twice. When the provider sends no new refresh token, the old one is kept.
  - **The provider refuses it** with any OAuth error, such as `invalid_grant`. The vault marks the slot `needs_relink`, and the row says "Needs sign-in again". It is not tried again.
  - **A failure that may pass**, such as no answer or a server error. The token is kept and the refresh is retried until the token expires. Only then does the row ask for a new sign-in. So does a token that came without a refresh token, once it expires.
- **A record of every sign-in and sign-out.** An account's page lists its latest six under **Recent sign-ins**: signed in, signed out, or refused by the provider. For a key they read Key added, Key removed and refused. The list stays after the reader disconnects, and a TV doesn't show it.
  - The entries are in the vault's `credential_audit`. The vault writes them for a token it holds, and `ReaderProviders` writes them for a program that keeps its own sign-in in a sandbox volume (Claude and plugin programs). They hold the provider, what happened and when, and never a code, token or account name.
  - A device-code sign-in that finished after the reader closed the page is recorded when its flow ends. A cancelled or refused attempt, and a sign-out nobody confirmed, are not recorded as a sign-in or sign-out.
  - A token refreshed by the server isn't a sign-in, so it isn't listed.
- **One state everywhere.** Every one of the reader's devices, the TV included, reads the same state from the server. Signing out on any device removes the token on the server. See [what happens at the provider](#ending-access-at-the-provider).
- **Off by default.** Only providers the operator has turned on are listed (`AiSignIns`). None are on by default.

## Routes

| Route | Who | What |
| --- | --- | --- |
| `GET /api/v2/me/ai` | Reader or TV | Each provider with its latest sign-ins (`history`, empty on a TV) and `signed_out`, `connected`, `needs_sign_in`, `other_account` or `unavailable`, its sign-in method, when it was last used, and for a key provider the vault slot its key goes in. `signInHere` is false on a TV. |
| `POST /api/v2/me/ai/{provider}/sign-in` | Reader | Starts the provider's sign-in: its page, domain and expiry, plus `userCode` for a device code. |
| `POST /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | Passes a pasted code once. Only the account category comes back. |
| `GET /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | How a device-code sign-in stands: `waiting`, `connected`, `refused`, `expired` or `cancelled`. The sheet asks every 3 seconds. |
| `DELETE /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | Cancels a sign-in, so the server stops asking the provider. Another reader's flow is left alone. |
| `POST /api/v2/me/ai/{provider}/handoff` | Reader or TV | Makes a QR reference. |
| `POST /api/v2/me/ai/{provider}/handoff/redeem` | Reader's phone | Redeems the reference and starts the sign-in there. |
| `POST /api/v2/me/ai/{provider}/handoff/progress` | Reader or TV | How the sign-in from that code is going: `waiting`, then `connected`, `refused`, `cancelled` or `expired`. The reference is in the body, never in the address. A code that isn't this reader's reads as `expired`. |
| `DELETE /api/v2/me/ai/{provider}` | Reader | Signs out and removes the token on the server. |
| `GET /api/v2/me/ai/{provider}/consent` | Reader | What allowing a reader-key provider means, and the consent given, if any ([#17](implementation.md#usage-limits-and-uncertain-charges)). |
| `PUT /api/v2/me/ai/{provider}/consent` | Reader | Allows it once, or changes the spend bounds. `{"perTask":20000,"daily":200000,"revision":1}`, in millionths of a dollar; no bounds for a provider that reports no cost. |
| `DELETE /api/v2/me/ai/{provider}/consent` | Reader | Withdraws consent. The key still works at the provider. |

Every route acts for the caller alone and names no other reader. Mutations need a trusted origin.

## Verified

Tests use stand-in providers with synthetic tokens. No real provider or account is used.

- The AI accounts [conformance suite](../../../crates/conformance/src/suite/ai_accounts.rs) runs against the server: a reader's AI accounts are listed for them and their TV, a reader connects an OpenRouter key and signs out, and a TV hands a sign-in to the reader's phone.
- [`readers.rs`](../../../crates/providers/tests/readers.rs): sign-ins belong to one reader and expire, and a QR reference is redeemed once, by the same reader.
- [`providers_codex.rs`](../../../crates/server/tests/intelligence_providers_codex.rs): a device sign-in connects the reader, a waiting sign-in holds the reader's step until cancelled, the device prompt is read only from OpenAI's hosts, a refreshed sign-in is written back only for the same account, and a refused sign-in asks the reader to sign in again.
- `DeviceSignIn::problems` in the provider contract kit ([`declaration.rs`](../../../crates/testkit/src/provider/declaration.rs)) refuses device sign-in endpoints off their host or over http, and a declaration with both or neither of a client id and a registration endpoint.
- Recorded sign-ins: [`history.rs`](../../../crates/accounts/src/vault/history.rs) for what a reader is shown, [`noting.rs`](../../../crates/providers/tests/readers/noting.rs) for when one is recorded, [`antigravity_history.rs`](../../../crates/server/tests/harness_plugin/antigravity_history.rs) for a stand-in program that keeps its own sign-in, and [`sign_in_history_test.dart`](../../../apps/flutter/test/sign_in_history_test.dart) for the page on a phone, a wide screen and a TV.
- In the app, [`left_access_test.dart`](../../../apps/flutter/test/left_access_test.dart) covers disconnecting, and [`provider_sign_in_page_test.dart`](../../../apps/flutter/test/provider_sign_in_page_test.dart) signs in to a stand-in provider on a phone and a tablet: the page opens inside the app, and the pasted code goes only to the server. Check how the sheet looks in WordPerch Studio.

The generic device-code route for a declared provider, with one-time client registration and the refresh sweep, is not in the current server. Codex runs its own device sign-in.

## Each reader's own Claude plan

[#155](https://github.com/StevenBuglione/wordperch/issues/155) turns on the paste-code route for Claude, which [#69](providers.md#claude-subscription) designed. [#175](https://github.com/StevenBuglione/wordperch/issues/175) runs it in the agent runtime.

- **Owner's switch.** Admin → AI and X-Ray → **Readers' own Claude plans** has "Allow readers to connect their own Claude plan". It is off by default (`claudeReaders` in `/api/v2/admin/settings`, stored as `ai.claude_readers`).
  - The five open questions from [providers.md](providers.md#claude-subscription) are always in view. The first is whether Anthropic's Commercial Terms apply to the owner's own use.
  - Turning it on takes a second press that says the owner has reviewed them.
  - It can be turned on only when the server can run Claude at all (`claudeOffered`).
  - While it is off, Claude is in no reader's list. Every `/api/v2/me/ai/claude/...` route answers `ai_provider_not_found`, and no study task can choose `account:claude`. Readers' sign-ins stay in their volumes, and turning it back on finds them.
- **Routes.** The routes above, for the signed-in reader's own profile only: status, begin, complete, cancel, disconnect, and the QR handoff. The owner's admin session is no reader, so it can't act for anyone.
- **Settings → Intelligence → Your AI accounts → Claude.** A page of its own, on a TV too:
  - **Account** shows the category only: Claude plan, Another kind of Claude account, or Not signed in. It never shows an email or a token.
  - **Connect**, then **Sign in to claude.ai**, opens Claude's own `claude.ai/oauth/authorize` page in the system's in-app browser: `SFSafariViewController` on iPhone and iPad, a Custom Tab on Android, a new tab on the web. The reader pastes Claude's one-time code back once.
  - **Sign out** asks first.
  - **Use another device** shows the QR code. It is on every sign-in screen. On a TV it is called **Scan to sign in** and is the only way in. The screen that shows the code asks every three seconds how it's going and changes to Connected, Expired or Cancelled by itself. Closing the sign-in on the phone, or scanning with another reader's phone, uses the code up, so the screen says Cancelled and offers **Try again**. With a server from before build 298 it can only tell Connected and Expired.
  - **Manage at claude.ai** opens it as an ordinary link.
- **The phone that scans.** Before it starts anything, it shows the reader's name, Claude and `claude.ai`, and asks the reader to continue. The server refuses another reader's phone. The screen that showed the code turns Connected, Expired or Cancelled.
- **While Explain runs.** The request card reads "Explain with Claude" and "Uses your Claude plan · 1 passage", with Stop beside it.
- **Verified with a stand-in Claude** in a fake engine, with no real account ([`providers_claude.rs`](../../../crates/server/tests/intelligence_providers_claude.rs), [`readers.rs`](../../../crates/providers/tests/readers.rs) and the AI settings [conformance suite](../../../crates/conformance/src/suite/ai_settings.rs)):
  - the switch is off by default and hides every route;
  - each of readers A and B signs in to their own profile only;
  - a wrong code ends the sign-in;
  - the owner's session is refused;
  - the TV may only show a QR code, which only its reader's phone redeems, once and in time.
- **The screens are tested** on a phone, a tablet, the web on both sizes and a TV ([`claude_sign_in_test.dart`](../../../apps/flutter/test/claude_sign_in_test.dart)): connecting, a wrong code, signing out, whose phone scanned, and how the code ends. Claude's own page, a real code and a real sign-out still need a person with a Claude account.
- **Screens.** The tests don't look at the connection sheet's layout. Check it and its wording in WordPerch Studio on each device size.

## Still to do

- **Live check.** Run a real device-code sign-in in the browser and on a phone once a provider is turned on.
- **Providers.** Each one is turned on with its operator switch and qualification: Claude's switch is in (#155), and its live sign-in, Explain, cancel and sign-out wait for the owner's own plan on a disposable library; ChatGPT through Codex (#170) runs Codex's own `codex login --device-auth` in the sandbox for the server's operator only: the sheet shows OpenAI's page and code with a QR for another device, polls until Codex finishes, and says where to turn on device code sign-in when the account has it off. Every other reader's ChatGPT row reads "Not available for your account yet" (state `not_for_you`, with its `reason`), with nothing to tap. Each device-code provider then declares its real endpoints and client in its manifest, once its terms allow it.
- **An owner-entered client id**, for providers that only issue clients to a registered app owner. None of today's providers does.

## What each provider offers and allows

Checked against the providers' public pages on December 26, 2026, with no account and no request ([#197](https://github.com/StevenBuglione/wordperch/issues/197)). This is a reading of public pages, not legal advice. Check them again before a release.

| Provider | Sign-ins it documents | What WordPerch uses, and why | What its pages allow |
| --- | --- | --- | --- |
| **Claude** | [Claude Code](https://code.claude.com/docs/en/authentication): browser sign-in, with a code to paste when the browser can't return to the program; a one-year token from `claude setup-token`; an API key. | The pasted code, through `claude auth login`. It is the documented way for a program without a browser. The long-lived token is made for scripts: WordPerch would have to hold it, which the next column rules out. | [Anthropic's page](https://code.claude.com/docs/en/legal-and-compliance) doesn't let another product offer a Claude.ai login of its own or hold its tokens. It does let a person sign in to the unmodified program on a platform that hosts it, under conditions. See [the open questions](providers.md#claude-subscription). |
| **ChatGPT** | [Codex](https://learn.chatgpt.com/docs/auth): browser sign-in that returns to `localhost:1455`; a device code (beta), which the reader first turns on in ChatGPT; an API key; access tokens for Enterprise workspaces. | The device code. OpenAI recommends it for a machine without a browser. The browser sign-in returns to the computer it was opened on, which is never the server when the reader holds a phone. | The person who runs the server only. See [the terms, route by route](providers.md#chatgpt). |
| **OpenRouter** | [OAuth with PKCE](https://openrouter.ai/docs/guides/overview/auth/oauth), which returns a key; the same with a code to paste, when no return address is given; a key made by hand. | The key made by hand. It works from every device. See [OpenRouter without a key to copy](#openrouter-without-a-key-to-copy). | The key belongs to the reader, who sets its limit and can delete it. |
| **Antigravity** | [Its program](https://antigravity.google/docs/cli/install): browser sign-in; an address and a code to paste (`agy login --no-browser`); a Gemini API key; Google Cloud credentials. | The pasted code, inside the program's own sandbox. | [Google's terms](https://antigravity.google/terms) allow the unmodified program behind another interface and without a screen. They don't allow its tokens in other software, or one person's plan for several people. |

**Tokens on a server.** For Claude and Antigravity the provider's own program keeps them, in that reader's volume, and WordPerch never reads them. For ChatGPT and OpenRouter they are sealed in the reader's vault. No provider's page describes a household server that several people use. That is why ChatGPT serves only the person who runs the server, and why Claude has a switch the owner turns on after reading the open questions.

## Registering a client

**Decided: WordPerch registers no client, and no household has to.** Each sign-in above runs under the client of the provider's own program, or needs none: OpenRouter's page describes no registration.

| Alternative | Why not |
| --- | --- |
| One public WordPerch client for every household | Every server would depend on one registration that the project holds. A provider could end sign-in everywhere at once. It also goes against the rule that nothing passes through the project. |
| Each household registers its own client | It is work for the owner, and none of these providers offers it for a personal plan. It stays the way to go for a provider that asks for one. |
| The server registers itself | Best where a provider offers it, because nobody has to do anything. [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) does, for open-source apps on the reader's own computer. Its terms rule out keeping the tokens on a server someone else runs, so that route is [deferred](providers.md#chatgpt). The other three don't document one. |
| Using the client id of a provider's program in WordPerch's own code | WordPerch would pass itself off as that program and hold its tokens. Anthropic's and Google's pages rule it out. |

## Returning to the app

**Decided: no provider sign-in returns to the app.** A pasted code or a device code works the same on every platform, on a server without a public address, and when a second device does the signing in. If a provider ever offers only a redirect, this is what each platform needs:

| Platform | Return address | What it needs |
| --- | --- | --- |
| iPhone and iPad | `ASWebAuthenticationSession` with an app scheme, or with an https address [from iOS 17.4](https://developer.apple.com/documentation/authenticationservices/aswebauthenticationsession/callback) | A few lines of native code. An https address must be on a domain tied to the app, and a household's own server name isn't. |
| Android | [Auth Tab](https://developer.chrome.com/docs/android/custom-tabs/guide-auth-tab) (Chrome 137 and later) with an app scheme or an https address, or a Custom Tab with an intent filter | The same limit: an https address needs Digital Asset Links on that domain. |
| Web | The server's own https address | The provider must accept an address it can't reach. The browser does the redirect, so the server needs no public address. |
| TV | None | It never signs in. It shows the QR code. |

[RFC 8252](https://www.rfc-editor.org/rfc/rfc8252.html) prefers an https address that belongs to the app, and asks for PKCE and the system's browser. An app installed for many household servers has no such address of its own, so an app scheme with PKCE is the choice left. The server would make and keep the verifier and state, and the app would pass on only the one-time code, once, over the reader's session.

**The browser surface today.** The provider's page opens in the system's in-app browser (`LaunchMode.inAppBrowserView`: a Custom Tab on Android, `SFSafariViewController` on iPhone and iPad) or in a new tab on the web, and never in a web view WordPerch can read. A code sign-in needs no more than that.

## OpenRouter without a key to copy

OpenRouter's PKCE sign-in with a code to paste would fit the paste-code route as it is: no redirect, no registration, and a spending limit filled in for the reader to confirm. The reader would copy a short-lived code instead of a lasting key. It isn't built, because the key works today and only a real sign-in can show that the code page works on a phone. It is the best first use if signing in to OpenRouter turns out to be too hard.

## What only a real sign-in can show

- **Claude:** that the page shows its code on an iPhone and an Android phone, and that copying it across works.
- **ChatGPT:** where the setting for device codes is, and what Codex says when it is off.
- **Antigravity:** that Google's page shows the code in the in-app browser, and that the program keeps its sign-in in the volume without a system keyring.
- **All:** that signing out on one device shows on the others, and appears under **Recent sign-ins**.

## Ending access at the provider

Disconnecting tells three outcomes apart ([#195](https://github.com/StevenBuglione/wordperch/issues/195)). `disconnectAiProvider` returns them as `access`:

| Outcome | What happened | What the reader sees |
| --- | --- | --- |
| `revoked` | The provider confirmed that the sign-in ended. | Nothing more to do. |
| `open` | The copy on this server is gone. WordPerch has no way to end the access at the provider. | The provider's page where they can end it. |
| `unresolved` | Nobody confirmed that it ended. | **Check your … access**, with the provider's page and **I've checked**. |

- **ChatGPT** is the only provider WordPerch asks. It sends the reader's refresh token to `https://auth.openai.com/oauth/revoke`, the address OpenAI's own Codex program uses when it signs out. Only a success status counts as confirmed. `WORDPERCH_CODEX_REVOKE` names another address, and tests always set it to a closed local port.
- **OpenRouter** deletes a key only for a management key, which WordPerch never asks for. The reader deletes the key on OpenRouter's page.
- **Claude and plugin programs** sign out with their own command. It doesn't say whether the provider ended the session, so the outcome is `open`. If the program can't confirm that it signed out, the outcome is `unresolved` and the sign-in may still be on the server.
- **An unresolved access is kept** in `reader_ai_unresolved`. For ChatGPT it is written before the token is deleted, so a server that stops halfway still shows it. It stays after a restart and after the provider is removed, until the reader settles it (`settleAiAccess`). A TV doesn't show it.

The tests use a stand-in for OpenAI's address: [`leaving.rs`](../../../crates/server/tests/codex_harness/leaving.rs) covers a provider with a revoke address and one without. It hasn't been tried with a real ChatGPT account.
