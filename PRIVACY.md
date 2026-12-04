# Wordperch privacy

Wordperch requests your book catalog, covers and EPUBs through the configured private library address. The iPhone keeps downloaded text, covers and reading positions in local app storage. The connector stores the latest word position and forwards an EPUB section position to your configured Kavita server. While the glasses are in use, the connector relays the book identifier, word position, playback status, and display diagnostics to the standalone app. Reader text stays in the downloaded EPUB and local reader storage.

The gateway authorizes requests using the Tailscale account associated with the device or an optional access key saved locally on the device. Upstream Kavita or Calibre credentials belong to the self-hosted gateway. Neither app includes tracking or analytics.

Search by voice opens the glasses microphone for one short clip when you select the command. Wordperch sends that clip to your configured library gateway, which transcribes it locally and deletes the temporary audio and transcript. The Even app uses the returned text to search your library.
