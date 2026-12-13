# How WordPerch 2.0 handles reading data

## Your library and server

WordPerch connects to the Kavita server configured by the installation owner. Readers sign in with their own Kavita identities. The WordPerch server uses a reader’s library permissions to request catalog information, covers and EPUBs. It stores the Kavita reader key encrypted with the installation key.

The server stores reading editions, positions, reading activity, bookmarks, notes and study history. An installation can retain copies of imported EPUBs, including previous editions. Anyone administering the underlying machine or its backups may be able to access private reading data. Protect the host, volumes, exports and encryption key. See the [installation](deploy/README.md) and [backup](docs/v2.0/WP-10-OPERATIONS.md) guides.

## On your devices

Browser and native clients keep session information and preferences. Offline books and pending changes can contain book text, reading positions and notes. A paired TV can show the paired reader’s library and activity. Review connected devices and remove access when you stop using a shared display. Sync pending work before clearing app or browser storage.

## Optional services

- **Study and voice** · Core reading and source-based study work without an AI account. A configured model may receive a question and relevant passages. The personal account and live voice previews have separate controls and may send text or audio to the chosen provider. Review the [available features](docs/v2.0/intelligence/implementation.md) and [provider details](docs/v2.0/intelligence/providers.md) before use.
- **Plugins and notifications** · Approved integrations can contact external services. Review requested plugin permissions and the [notification transport](deploy/README.md#alerts-while-wordperch-is-closed) for your device.
- **Exports and sharing** · A shared quote, screenshot, note export or backup may include reading material. Keep those files private unless you intend to share them.

For questions about a particular deployment, contact the person operating that WordPerch server.
