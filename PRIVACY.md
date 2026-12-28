# How WordPerch handles reading data

This describes the self-hosted beta. Ask the operator of your server about its administrators, providers, retention, backups and deletion process before joining it.

## Your library and server

A [WordPerch account](docs/v2.0/platform/independent-accounts.md) works without a library. Your server stores your username, a salted password hash, a verifier for your recovery code and any registered public passkey credentials. Your authenticator keeps the private keys. Protect your server backups as you would the live installation.

A server can use local folders, managed imports or connected libraries such as Kavita and Stump. A connected library can receive requests for catalog entries, covers and book content. Existing readers can continue signing in through Kavita. The WordPerch server uses a reader’s library permissions to request catalog information, covers and EPUBs. It stores the Kavita reader key encrypted with the installation key.

The server stores reading editions, positions, reading activity, bookmarks, notes, study history, chats and playback activity. An installation can retain copies of imported EPUBs, including previous editions. Anyone administering the underlying machine or its backups may be able to access private reading data. Protect the host, volumes, exports and encryption key. See the [installation](deploy/README.md) and [backup](docs/v2.0/WP-10-OPERATIONS.md) guides.

### What deleting a profile does

**Deleting a reader profile leaves the account in place.** It clears reading data while retaining the login, registered passkeys, permissions, sign-in email, credential audit and feedback records. Removing local browser data does not erase records on a server. Ask the operator about account removal and remaining copies, including backups. See the [profile deletion test](crates/server/tests/reading_reader_data.rs).

## On your devices

Browser and native clients keep session information and preferences. Offline books and pending changes can contain book text, reading positions and notes. A paired TV can show the paired reader’s library and activity. Review connected devices and remove access when you stop using a shared display. Sync pending work before clearing app or browser storage.

## Diagnostics

The reader sends routine diagnostics to the WordPerch server. They include errors, timings and device information. Development mode can also capture searches, prompts, book passages, answers and transcripts. Avoid using private material while it is active. Server operators can review diagnostic information and configure an external collector.

[Diagnostic storage and controls](docs/v2.0/platform/diagnostics.md) describe the usual limits of 14 days for routine records and three days for development records. File logs, backups and external collectors can have different retention periods.

## Optional services

- **Study and voice** · Core reading and source-based study work without an AI account. A configured model may receive a question and relevant passages. The personal account and live voice previews have separate controls and may send text or audio to the chosen provider. Review the [available features](docs/v2.0/intelligence/implementation.md) and [provider details](docs/v2.0/intelligence/providers.md) before use.
- **Plugins and notifications** · Approved integrations can contact external services. Review requested plugin permissions and the [notification transport](deploy/README.md#alerts-while-wordperch-is-closed) for your device.
- **Update check** · Once a day the server asks GitHub whether a newer WordPerch exists. It sends nothing about you, your readers or your books. GitHub sees the server's internet address, as any website does. [Turn it off](deploy/README.md#backups-and-updates) if you prefer.
- **Exports and sharing** · A shared quote, screenshot, note export or backup may include reading material. Keep those files private unless you intend to share them.

## Local demo

The [local demo](docs/contributing/demo.md) uses a temporary session cookie and a disposable copy of the server. It keeps guest activity for the session and schedules removal after 30 minutes. Browser storage can persist. Close your private window after trying it. Avoid entering personal information.

For questions about a particular deployment, contact the person operating that WordPerch server.
