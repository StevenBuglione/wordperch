# WP-05 private display pairing

Open the server reader URL with `?display=1` on the display and choose **Start pairing**. On another screen, sign in as a reader on the same server, choose **Pair a display**, enter the displayed eight-character code, review the device name, and approve. The display exchanges its private proof for an HttpOnly cookie. The reader can revoke their device from the same menu. The display can disconnect itself.

The exchange follows the split proof and human code pattern in the OAuth device authorization grant. WordPerch uses a same-origin cookie and its own pairing API. It does not operate an OAuth authorization server. Pairings expire after ten minutes. The API rate limits guesses and bounds outstanding requests. The cookie expires after 30 days or is revoked earlier. The credential authorizes the display status route. A paired display receives no reader session, unrestricted catalog, EPUB content or progress writes. [RFC 8628](https://www.rfc-editor.org/rfc/rfc8628.html)

Run `./ops/verify kavita-contract --wordperch --same-origin-replacement` after building server Web and JVM. Independent Chromium contexts for the display and two readers verified remote approval, display reconnect after reload, reader isolation and revocation. API checks verified denied owner-only credentials, pending and invalid proof, one successful exchange, replay denial and sign-out. Source replacement revokes prior-generation devices and approvals.

Android production hosting, session-scoped presentation, ordered commands and handoff remain to be wired to this pairing flow. The browser display is a working pairing and connectivity surface.
