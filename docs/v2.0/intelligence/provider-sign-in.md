# Signing in to AI providers

Each reader signs in to an AI provider with their own account, from any of their devices except the TV ([#101](https://github.com/StevenBuglione/wordperch/issues/101)). AI runs on the server, so the device is only where the reader gives consent. The provider's token stays on the server, in that reader's [vault](../platform/credential-vault.md) or in their own sandbox volume. No answer, log or client ever holds it.

## Decided

- **Where sign-in happens.** Web, phone, tablet and desktop can sign in. A paired TV can't: it shows each provider's state, "Connect from your phone or the web", and a QR code. The server tells them apart by credential: a reader session can sign in, and a TV's display credential can only read the state and make a QR reference for the reader who approved it. A client header names the surface (`X-WordPerch-Surface`), but it can't turn a TV into a reader. A TV never holds a reader session.
- **Screen.** Settings → Intelligence has **Your AI accounts**, a row per provider. Each row says Not connected, Connected · last used …, or Needs sign-in again.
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

Every route acts for the caller alone and names no other reader. Mutations need a trusted origin.

## Verified

Tests use stand-in providers with synthetic tokens. No real provider or account is used.

- `AiSignInRoutesTest`:
  - a paste-code sign-in is single-use, and another reader can't finish it;
  - the connection shows on every one of the reader's devices, the TV included, and on no other reader's;
  - signing out on any device removes it;
  - the TV is refused every sign-in step, but may show a QR code that only its reader's phone can redeem;
  - QR references are single-use and bound to their reader;
  - an unknown provider or another site is refused;
  - no answer carries the token or the code.
- `DeviceSignInTest`:
  - a device-code sign-in follows pending, slow down, pending, then granted, and stops polling after that; its progress reads `connected`, and `cancelled` to another reader;
  - the access and refresh tokens are sealed in the reader's vault, and no answer carried them;
  - signing out empties the vault slot;
  - a refusal stops polling;
  - a sign-in page on another host is refused before the reader sees it;
  - a cancelled sign-in never polls;
  - plain http is allowed only for loopback stand-ins.

- `AiConnectTest`: each row's state, each ending's words and the server's refusals in plain words.
- **Playground renders** (`WP_LIVE=1 WP_PARITY_ONLY=ai-… :ui:catalog:renderParallel`). They cover phone, phone landscape, tablet, web and TV: the account list; and, off the TV, the code, the QR code, done, expired, refused, cancelled, the key field and Disconnect. On the TV they cover the list and Show QR.

## Still to do

- **Live check.** Run a real device-code sign-in in the browser and on a phone once a provider is turned on.
- **Providers.** Each one is turned on with its operator switch and qualification: Claude (#155) and ChatGPT and Codex (#170). A device-code provider needs its endpoints and a client registration. Whether each household registers its own client is still open.
- **Refresh.** The server refreshes tokens before they expire. When a refresh fails, the reader is asked once to sign in again (`needs_relink`).
- **Receipts.** Every sign-in and sign-out is recorded in the reader's receipts. Today the vault records them for tokens it holds, but not for providers whose sign-in lives in a sandbox volume.
- **Research questions** in #101: which flows each provider offers and allows, client registration for self-hosted servers, and the app-relayed redirect on each platform.
