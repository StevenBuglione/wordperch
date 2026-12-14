# Signing in to AI providers

Each reader signs in to an AI provider with their own account, from any of their devices except the TV ([#101](https://github.com/StevenBuglione/wordperch/issues/101)). AI runs on the server, so the device is only where the reader gives consent. The provider's token stays on the server, in that reader's [vault](../platform/credential-vault.md) or in their own sandbox volume. No answer, log or client ever holds it.

## Decided

- **Where sign-in happens.** Web, phone, tablet and desktop can sign in. A paired TV can't. It shows each provider's state and the words "Connect from your phone". The server tells them apart by credential: a reader session can sign in, and a TV's display credential can only read the state. A client header names the surface (`X-WordPerch-Surface`), but it can't turn a TV into a reader. A TV never holds a reader session.
- **Screen.** Settings → Intelligence has a **Connect** button for each provider. It shows the provider's real domain before the reader continues. For a device-code provider it also shows the code to enter. Next to it is **Scan to sign in**, a QR handoff to the same reader's phone.
- **QR handoff.** The QR code carries only a single-use reference that expires after five minutes and is bound to the reader who made it. The phone that redeems it must be signed in as the same reader. It then starts the provider's own sign-in there. A reused or expired reference, or another reader's phone, is refused.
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
| `GET /api/v2/me/ai` | Reader or TV | Each provider and `signed_out`, `connected`, `other_account` or `unavailable`. `signInHere` is false on a TV. |
| `POST /api/v2/me/ai/{provider}/sign-in` | Reader | Starts the provider's sign-in: its page, domain and expiry, plus `userCode` for a device code. |
| `POST /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | Passes a pasted code once. Only the account category comes back. |
| `DELETE /api/v2/me/ai/{provider}/sign-in/{flow}` | Reader | Cancels a sign-in. Another reader's flow is left alone. |
| `POST /api/v2/me/ai/{provider}/handoff` | Reader | Makes a QR reference. |
| `POST /api/v2/me/ai/{provider}/handoff/redeem` | Reader's phone | Redeems the reference and starts the sign-in there. |
| `DELETE /api/v2/me/ai/{provider}` | Reader | Signs out and removes the token on the server. |

Every route acts for the caller alone and names no other reader. Mutations need a trusted origin.

## Verified

Tests use stand-in providers with synthetic tokens. No real provider or account is used.

- `AiSignInRoutesTest`:
  - a paste-code sign-in is single-use, and another reader can't finish it;
  - the connection shows on every one of the reader's devices, the TV included, and on no other reader's;
  - signing out on any device removes it;
  - the TV is refused every sign-in step;
  - QR references are single-use and bound to their reader;
  - an unknown provider or another site is refused;
  - no answer carries the token or the code.
- `DeviceSignInTest`:
  - a device-code sign-in follows pending, slow down, pending, then granted, and stops polling after that;
  - the access and refresh tokens are sealed in the reader's vault, and no answer carried them;
  - signing out empties the vault slot;
  - a refusal stops polling;
  - a sign-in page on another host is refused before the reader sees it;
  - a cancelled sign-in never polls;
  - plain http is allowed only for loopback stand-ins.

## Still to do

- **Screens.** Settings → Intelligence's Connect and Scan to sign in, and the TV's "Connect from your phone", in `ui/screens`. Playground renders and the production Wasm build are needed. The phone's scanner screen must show the reader, the provider and its domain before it redeems the reference.
- **Providers.** Each one is turned on with its operator switch and qualification: Claude (#155) and ChatGPT and Codex (#170). A device-code provider needs its endpoints and a client registration. Whether each household registers its own client is still open.
- **Refresh.** The server refreshes tokens before they expire. When a refresh fails, the reader is asked once to sign in again (`needs_relink`).
- **Receipts.** Every sign-in and sign-out is recorded in the reader's receipts. Today the vault records them for tokens it holds, but not for providers whose sign-in lives in a sandbox volume.
- **Research questions** in #101: which flows each provider offers and allows, client registration for self-hosted servers, and the app-relayed redirect on each platform.
