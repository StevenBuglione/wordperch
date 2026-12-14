# Per-reader credential vault

[Core boundary](core-boundary.md) · [Library provider contract](library-provider.md) · [Server map](../../../services/server/README.md)

**Decision record · December 14, 2026 · [#91](https://github.com/StevenBuglione/wordperch/issues/91), under [#87](https://github.com/StevenBuglione/wordperch/issues/87), building on [#89](https://github.com/StevenBuglione/wordperch/issues/89) and [#138](https://github.com/StevenBuglione/wordperch/issues/138).** Each reader keeps their library accounts and AI keys in one vault on the server. The parent session decided the design under the owner's delegation. The vault unblocks [#172](https://github.com/StevenBuglione/wordperch/issues/172) (OpenRouter on the server), [#101](https://github.com/StevenBuglione/wordperch/issues/101) (AI sign-in from any device) and [#109](https://github.com/StevenBuglione/wordperch/issues/109).

## Decision

1. **The vault is server-side, one per reader.** A secret is kept encrypted under the reader it belongs to and is never sent to a device. Clients see an opaque **handle** and a **status**: the slot, the method, an optional label, the state and its times. A reader can link, replace and remove only their own secrets. The owner can see which secrets a reader keeps and their state, but never a value or a handle.
2. **Envelope encryption under the installation key.** Each reader gets a random 256-bit data key, wrapped by the installation key (the Tink AES-256-GCM keyset in the key file) with the reader's ID as associated data. Each secret is sealed with AES-256-GCM under that data key. Its associated data binds it to its handle, reader and slot, so a row copied to another reader or slot doesn't open. The database holds only ciphertext.
3. **Secrets reach only code in the server process.** `CredentialVault.use(reader, slot) { secret -> … }` is the only way out. A `VaultSecret`'s text is reachable only through `reveal()`, and its `toString` is redacted, so printing one, logging it or putting it in an error shows nothing. No route returns a secret. A plugin gets the handle and the host makes the call with the secret ([core boundary](core-boundary.md#what-stays-in-core)). It never gets the vault.
4. **The server decides which slots exist.** A slot is a kind (`library` or `intelligence`), a provider and a method (`api_key`, `oauth`, `password_exchange` or `token`), and a reader keeps at most one secret in each. The first slot is a reader's own OpenRouter API key, which #172 uses. Replacing a secret keeps its handle, so whatever refers to it keeps working.
5. **Every change is audited without its value.** `credential_audit` records the reader, handle, slot, action (`linked`, `replaced`, `removed` or `needs_relink`), who did it (`reader`, `owner` or `server`) and when. It has no column that could hold a secret. It outlives the credential and the reader's profile.

## What each library supports

Taken from the [#89 survey](library-provider.md#fit-with-other-libraries-survey-december-2026). The vault stores whatever the provider's `exchange` returns, or the token the reader pastes.

| Library | Preferred link | Fallback |
| --- | --- | --- |
| Kavita | The reader's own Auth Key (today's `library_reader.key_ciphertext`) | Username and password, exchanged once for the key (`PASSWORD_EXCHANGE`). The password is not kept. |
| Komga 1.x | A per-user `X-API-Key` | Basic, kept as a `password_exchange` secret only when the server has no key support |
| Audiobookshelf | A per-user bearer token | Username and password exchanged for the token |
| calibre content server, Calibre-Web, OPDS | — | Basic or digest, kept as a password. These have no token. |
| WordPerch Library Protocol | A token issued by the library to this server | — |

A password is the last resort, and it is labelled as one in Settings.

## Backup, restore and key loss

- **A database backup holds only ciphertext.** `backupDatabase` copies the SQLite file and nothing else. The wrapped data keys and sealed secrets in it can't be opened without the key file, which is kept apart, as it already is for Kavita keys.
- **A restore opens with the same key file.** With another key, every secret reads as missing (`credential_required`) and each reader links again. Nothing is half-readable.
- **Deleting a profile deletes the reader's data key and secrets.** The audit stays. Copies of their ciphertext in later backups can no longer be opened, even with the installation key. Backups taken before the deletion still hold the old wrapped key; the operations guide covers retention.
- **Rotating the installation key** is future work. Only the per-reader data keys need rewrapping, not every secret.

## Alternatives considered

| Alternative | Why not |
| --- | --- |
| Seal each secret directly with the installation key, as Kavita keys are today | Works, but deleting a reader can't make their old ciphertext unreadable, and a later key rotation rewrites every row. A per-reader key gives both for one extra row. |
| A key derived per reader with HKDF from the installation key, with no stored data key | Nothing to delete when a profile goes, so a backup taken before the deletion stays readable after it, with no way to revoke that. |
| Keep secrets on each device (the Android and iOS preview vaults) | AI runs on the server (#96), and every device, the TV included, has to see one connection ([#101](https://github.com/StevenBuglione/wordperch/issues/101)). Device vaults stay for the personal desktop preview only. |
| An external secret store (Vault, a cloud KMS) | One more service for a household install. The envelope design lets a KMS wrap the data keys later without changing a row of ciphertext. |
| Let plugins read their own secrets | A plugin with a store of its own can leak or keep a secret after removal. The host keeps custody, and plugins get a handle. |

## Household shared accounts

A library with no user accounts (a folder #133, plain OPDS) doesn't need a vault entry per reader. The owner's connection credential serves everyone, and the owner's per-reader permissions decide what each reader sees. A shared mode for a library that *has* accounts is not offered. Sharing one person's account would merge everyone's reading progress and grants in that library.

## Expiry, revocation and relinking in Settings

A status's `state` is `linked`, `needs_relink` (the provider refused it, so `use` stops handing it out) or `expired` (past `expiresAt`). Settings lists each slot with its state and last use. It offers **Link**, **Replace** or **Remove**, and **Link again** for the other two states. Removing a secret in WordPerch doesn't revoke it at the provider. Settings says so and links to the provider's own page.

## First deliverable (this slice)

- Migration `V54__reader_credential_vault.sql`: `reader_vault_key`, `reader_credential` and `credential_audit`.
- `vault/CredentialVault.kt` and `vault/VaultRoutes.kt`:
  - `GET /api/v2/me/credentials`
  - `PUT /api/v2/me/credentials/{kind}/{provider}`
  - `DELETE /api/v2/me/credentials/{handle}`

  All are for readers only: a paired TV can't reach them. Each is in `contracts/v2/setup.openapi.json`.
- The owner's `GET /api/v2/admin/readers` lists each reader's secrets by slot and state.
- Profile deletion removes the reader's secrets and data key.

**Verification.** `CredentialVaultTest` uses synthetic secrets only. It captures every log event at every level, plus standard output and error, then checks:

- that no secret, or any part of one, appears in a response, header, log line, the database files or a backup;
- that the replaced handle stays stable;
- that another reader, a TV and a cross-origin request are refused;
- that a moved row, a different key or a missing key doesn't open;
- the expiry and relink states;
- that the audit has no value column and survives deletion.

As a mutation check, a planted debug log of the secret fails two of its tests. Run `tools/dev/gradlew :services:server:test`.

## Next slices

1. **Kavita reader links into the vault.** Move `library_reader.key_ciphertext` into a `library/kavita` slot with a migration that rewraps each key. `Library` then reads links through `use`.
2. **Settings.** A Compose "Connected accounts" list over these routes for phone, tablet and web. On the TV it is read-only.
3. **#172** reads the OpenRouter slot ([done](../intelligence/provider-plugins.md#openrouter-in-process-provider): a refused key marks it `needs_relink`, and disconnecting removes it). **#101** writes OAuth tokens into `intelligence` slots and refreshes them, marking `needs_relink` on refusal.

## Dependencies

- **Blocked by** #89 (contract, `ReaderLink`) and #138 (reader identity in core), both on `main`.
- **Blocks** #172, #101 and #109. #101 stores device-code sign-ins here; see [Signing in to AI providers](../intelligence/provider-sign-in.md).
