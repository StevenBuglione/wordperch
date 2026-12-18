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
  - **OAuth relayed by the app** (`OAUTH_RELAY`). Designed, but no provider uses it yet.
  - **API key.** The vault's own route, `PUT /api/v2/me/credentials/{kind}/{provider}`.
- **Endpoints and client.** A device-code provider declares its sign-in in its manifest, as `DeviceSignIn` in its declaration. It names one host, the device, token and optional registration endpoints, the host of the page the reader is sent to, and the scope. Every address must be https on that host or under it, on the default port, with no user part. Core refuses a declaration that strays at registration, builds the sign-in only from those addresses (`DeviceAuthorization.declared`), and checks the page the provider names again on every sign-in. It never follows a redirect. The client is one of two kinds:
  - a public client id the provider publishes for self-hosted apps (`clientId`);
  - a registration endpoint (`registrationEndpoint`), where core registers this household once, as a public client for the device and refresh grants (RFC 7591). It keeps the id in the server's settings, so a restart doesn't register again. It asks for no secret and keeps none, even if the provider sends one.

  A provider that only issues clients to a registered app owner needs a client id the owner enters. That is a later slice.
- **Refresh.** The vault keeps each token with when it expires and when to refresh it. The refresh is due five minutes before expiry, plus up to five more minutes of jitter, so readers' refreshes spread out. It is never due before halfway through the token's life. A sweep every minute refreshes tokens that are due, and a task that finds its token due refreshes it first. One refresh runs at a time for each reader, so a rotated refresh token is never used twice. When the provider sends no new refresh token, the old one is kept.
  - **The provider refuses it** with any OAuth error, such as `invalid_grant`. The vault marks the slot `needs_relink`, and the row says "Needs sign-in again". It is not tried again.
  - **A failure that may pass**, such as no answer or a server error. The token is kept and the refresh is retried until the token expires. Only then does the row ask for a new sign-in. So does a token that came without a refresh token, once it expires.
- **One state everywhere.** Every one of the reader's devices, the TV included, reads the same state from the server. Signing out on any device removes the token on the server. Revoking it at the provider is the reader's step, where the provider offers one.
- **Off by default.** Only providers the operator has turned on are listed (`AiSignIns`). None are on by default.

## Routes

| Route | Who | What |
| --- | --- | --- |
| `GET /api/v2/me/ai` | Reader or TV | Each provider and `signed_out`, `connected`, `needs_sign_in`, `other_account` or `unavailable`, its sign-in method, when it was last used, and for a key provider the vault slot its key goes in. `signInHere` is false on a TV. |
| `POST /api/v2/me/ai/{provider}/sign-in` | Reader | Starts the provider's sign-in: its page, domain and expiry, plus `userCode` for a device code. |
| `POST /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | Passes a pasted code once. Only the account category comes back. |
| `GET /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | How a device-code sign-in stands: `waiting`, `connected`, `refused`, `expired` or `cancelled`. The sheet asks every 3 seconds. |
| `DELETE /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | Cancels a sign-in, so the server stops asking the provider. Another reader's flow is left alone. |
| `POST /api/v2/me/ai/{provider}/handoff` | Reader or TV | Makes a QR reference. |
| `POST /api/v2/me/ai/{provider}/handoff/redeem` | Reader's phone | Redeems the reference and starts the sign-in there. |
| `DELETE /api/v2/me/ai/{provider}` | Reader | Signs out and removes the token on the server. |
| `GET /api/v2/me/ai/{provider}/consent` | Reader | What allowing a reader-key provider means, and the consent given, if any ([#17](implementation.md#usage-limits-and-uncertain-charges)). |
| `PUT /api/v2/me/ai/{provider}/consent` | Reader | Allows it once, or changes the spend bounds. `{"perTask":20000,"daily":200000,"revision":1}`, in millionths of a dollar; no bounds for a provider that reports no cost. |
| `DELETE /api/v2/me/ai/{provider}/consent` | Reader | Withdraws consent. The key still works at the provider. |

Every route acts for the caller alone and names no other reader. Mutations need a trusted origin.

## Verified

Tests use stand-in providers with synthetic tokens. No real provider or account is used.

- The AI accounts [conformance suite](../../../crates/wordperch-conformance/src/suite/ai_accounts.rs) runs against the server: a reader's AI accounts are listed for them and their TV, a reader connects an OpenRouter key and signs out, and a TV hands a sign-in to the reader's phone.
- [`providers_readers.rs`](../../../crates/wordperch-intelligence/tests/providers_readers.rs): sign-ins belong to one reader and expire, and a QR reference is redeemed once, by the same reader.
- [`providers_codex.rs`](../../../crates/wordperch-intelligence/tests/providers_codex.rs): a device sign-in connects the reader, a waiting sign-in holds the reader's step until cancelled, the device prompt is read only from OpenAI's hosts, a refreshed sign-in is written back only for the same account, and a refused sign-in asks the reader to sign in again.
- `DeviceSignIn::problems` in the provider contract kit ([`declaration.rs`](../../../crates/wordperch-testkit/src/provider/declaration.rs)) refuses device sign-in endpoints off their host or over http, and a declaration with both or neither of a client id and a registration endpoint.
- [`reader_accounts_test.dart`](../../../apps/flutter/test/reader_accounts_test.dart) checks each device's connection sheet and its states in the Flutter client.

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
  - **Sign in to Claude** opens Claude's own `claude.ai/oauth/authorize` page in the platform's sign-in browser: `ASWebAuthenticationSession` on iPhone and iPad, a Custom Tab on Android, a new tab on the web. The reader pastes Claude's one-time code back once.
  - **Sign out of Claude** asks first.
  - **Scan to sign in** shows the QR code. It is on every sign-in screen, the TV included.
  - **Open Claude** opens `claude.ai` as an ordinary link.
- **The phone that scans.** Before it starts anything, it shows the reader's name, Claude and `claude.ai`, and asks the reader to continue. The server refuses another reader's phone. The screen that showed the code turns Connected, or Expired.
- **While Explain runs.** The request card reads "Explain with Claude" and "Uses your Claude plan · 1 passage", with Stop beside it.
- **Verified with a stand-in Claude** in a fake engine, with no real account ([`providers_claude.rs`](../../../crates/wordperch-intelligence/tests/providers_claude.rs), [`providers_readers.rs`](../../../crates/wordperch-intelligence/tests/providers_readers.rs) and the AI settings [conformance suite](../../../crates/wordperch-conformance/src/suite/ai_settings.rs)):
  - the switch is off by default and hides every route;
  - each of readers A and B signs in to their own profile only;
  - a wrong code ends the sign-in;
  - the owner's session is refused;
  - the TV may only show a QR code, which only its reader's phone redeems, once and in time.
- **Screens.** The Flutter account tests ([`reader_accounts_test.dart`](../../../apps/flutter/test/reader_accounts_test.dart)) check the connection sheet and its wording on each device size.

## Still to do

- **Live check.** Run a real device-code sign-in in the browser and on a phone once a provider is turned on.
- **Providers.** Each one is turned on with its operator switch and qualification: Claude's switch is in (#155), and its live sign-in, Explain, cancel and sign-out wait for the owner's own plan on a disposable library; ChatGPT through Codex (#170) runs Codex's own `codex login --device-auth` in the sandbox for the server's operator only: the sheet shows OpenAI's page and code with a QR for another device, polls until Codex finishes, and says where to turn on device code sign-in when the account has it off. Every other reader's ChatGPT row reads "Not available for your account yet" (state `not_for_you`, with its `reason`), with nothing to tap. Each device-code provider then declares its real endpoints and client in its manifest, once its terms allow it.
- **An owner-entered client id**, for providers that only issue clients to a registered app owner.
- **Receipts.** Every sign-in and sign-out is recorded in the reader's receipts. Today the vault records them for tokens it holds, but not for providers whose sign-in lives in a sandbox volume.
- **Research questions** in #101: which flows each provider offers and allows, client registration for self-hosted servers, and the app-relayed redirect on each platform.
