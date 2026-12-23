# How WordPerch 2.0 handles reading data

## Your library and server

A [WordPerch account](docs/v2.0/platform/independent-accounts.md) works without a library. Your server stores your username, a salted password hash, a verifier for your recovery code and any registered public passkey credentials. Your authenticator keeps the private keys. Protect your server backups as you would the live installation.

When connected, WordPerch contacts the Kavita server configured by the installation owner. Existing readers can continue signing in through Kavita. The WordPerch server uses a reader’s library permissions to request catalog information, covers and EPUBs. It stores the Kavita reader key encrypted with the installation key.

The server stores reading editions, positions, reading activity, bookmarks, notes and study history. An installation can retain copies of imported EPUBs, including previous editions. Anyone administering the underlying machine or its backups may be able to access private reading data. Protect the host, volumes, exports and encryption key. See the [installation](deploy/README.md) and [backup](docs/v2.0/WP-10-OPERATIONS.md) guides.

## On your devices

Browser and native clients keep session information and preferences. Offline books and pending changes can contain book text, reading positions and notes. A paired TV can show the paired reader’s library and activity. Review connected devices and remove access when you stop using a shared display. Sync pending work before clearing app or browser storage.

## Optional services

- **Study and voice** · Core reading and source-based study work without an AI account. A configured model may receive a question and relevant passages. The personal account and live voice previews have separate controls and may send text or audio to the chosen provider. Review the [available features](docs/v2.0/intelligence/implementation.md) and [provider details](docs/v2.0/intelligence/providers.md) before use.
- **Plugins and notifications** · Approved integrations can contact external services. Review requested plugin permissions and the [notification transport](deploy/README.md#alerts-while-wordperch-is-closed) for your device.
- **Update check** · Once a day the server asks GitHub whether a newer WordPerch exists. It sends nothing about you, your readers or your books. GitHub sees the server's internet address, as any website does. [Turn it off](deploy/README.md#backups-and-updates) if you prefer.
- **Exports and sharing** · A shared quote, screenshot, note export or backup may include reading material. Keep those files private unless you intend to share them.

For questions about a particular deployment, contact the person operating that WordPerch server.
