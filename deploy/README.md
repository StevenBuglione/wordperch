# WordPerch 2.0 development install

This checkout builds a development image with the browser owner-setup page. See the [implementation status](../docs/v2.0/IMPLEMENTATION_STATUS.md) before using it with a library you depend on.

The [development image](Dockerfile) builds the Flutter release reader and adds it to the Rust server's Nix image (`.#wordperch-image`), which carries the server, its content helper, pdfium, the agent runtime's Go helpers, the CA bundle, the time zones and a busybox shell. The web build checks out Flutter 3.50.3 at the pinned release commit, enforces `pubspec.lock` and seals the offline bundle. The runtime serves the Flutter reader from `/opt/wordperch/web`. The Playground and test controls stay outside the image.

To install on a Linux computer without Docker, Nix or administrator rights, see [install and update WordPerch](server-manager.md).

For an existing private installation, see [household releases, device updates and recovery](household/README.md).

## Start and claim

Run these commands from the repository root with Docker Engine, Compose v2 and Nix. Compose reads [the base configuration](../compose.yaml) by default. Optional overrides live in this directory. Pass the base file first so relative paths resolve from the repository root. First load the server's Nix image and tag it `wordperch-server:local` (or name another tag in `WORDPERCH_SERVER_IMAGE`); the build adds the reader to it.

```sh
docker tag "$(docker load -q -i "$(nix build --no-link --print-out-paths .#wordperch-image)" \
  | sed -n 's/^Loaded image: //p')" wordperch-server:local
docker compose up --build -d --wait
docker compose logs wordperch
```

Open `http://127.0.0.1:8785` on the Docker host or forward its loopback port from a headless host. A server that nobody owns prints a setup link and code each time it starts, unless an earlier code still works. Open the link, or paste it into the phone app once the server has an HTTPS address. Run `docker compose exec wordperch wordperch admin claim` for another code without a restart. See [household setup](../docs/v2.0/platform/household-setup.md) for the steps on a phone and in a browser. Setup remembers where it stopped, and server admin shows a **Finish setting up** card until it is done. The code expires after 15 minutes, can be used once, and accepts ten failed guesses before requiring a new code. Keep it, and the log that shows it, private. After establishing the owner, use `docker compose exec wordperch wordperch admin recover` to recover the existing owner session. That is the Docker command: [every kind of install has its own](#when-nobody-can-open-your-server). Using that recovery code revokes prior owner sessions. It preserves the owner's identity.

The first start makes the [encryption key](../docs/v2.0/platform/household-setup.md#the-encryption-key) in its own volume, so keep a copy of it apart from your database backups.

The application uses distinct named volumes for state and assets. Use local disk for the SQLite volume. If you change the host port, update `WORDPERCH_HOST_PORT` before starting Compose and open that port in the browser. The readiness endpoint is `/health/ready`, which Compose's health check polls with the image's busybox `wget`. For a setup problem, check `docker compose ps` and `docker compose logs wordperch`.

## When nobody can open Your server

Make a one-time code on the computer that runs the server and enter it in the app, under **Settings › I run this server**, or under **Can’t sign in?** on the sign-in page. It works for 15 minutes. The app shows the command for your install when the server knows how it was started, and all three when it doesn't.

| How the server was installed | Command |
| --- | --- |
| [The installer](server-manager.md) | `wordperch admin recover` |
| Docker Compose | `docker compose exec wordperch wordperch admin recover`, in the folder with the Compose file |
| [The household's start script](household/README.md) | `./start admin recover` in the stable folder, or `./tools/release/household recover` from a checkout |

A server that nobody owns yet needs `admin claim` in place of `admin recover`.

## Standalone accounts and books

Create a WordPerch account, save its recovery code and add a [managed or read-only library](../docs/v2.0/platform/folder-library.md) in Administration. Keep the library files, database and installation key in persistent storage. External [Kavita](../docs/v2.0/platform/kavita-component.md) and [Stump](../docs/v2.0/platform/stump-component.md) connections are optional. See [account and library administration](../docs/v2.0/platform/account-library-review.md) for enrollment, permissions, and recovery.

## Managed Kavita

Set `KAVITA_BOOKS` to an existing EPUB directory and start `docker compose --profile kavita up --build -d --wait`. Open Kavita at `http://127.0.0.1:8786` on the host. Give Kavita the media path `/books` when creating a library and wait for its initial scan. Kavita has its own volume and stock account setup. Turn off **Send Data** in Kavita's admin settings for a local-only installation. The WordPerch server can reach this Compose service at `http://kavita:5000`.

Enable `WORDPERCH_ALLOW_PRIVATE_HTTP=true` in the Compose environment if using HTTP on the private managed network. Recreate the WordPerch container after changing that setting.

While signed in as the instance owner, open **Connect Kavita**. Enter `http://kavita:5000` for the private managed profile or a trusted HTTPS URL including the subpath for an external Kavita. Provide a verification Auth Key from a stock Kavita account. WordPerch verifies the reported version and reachable API without saving that key. After setup, open **Invite a reader**, choose a username, and share the one-time code privately. The reader opens the invitation link, or selects **I have an invitation** on the sign-in page, and chooses a password for their [WordPerch account](../docs/v2.0/platform/independent-accounts.md). They then connect their own Kavita account in **Settings → Library & downloads**. The code expires after an hour. Creating another code for that username replaces the old one. An explicit environment URL remains available for automation. The browser owner claim remains available if the library is down. The key file is separate from database storage. Retain it independently in a protected backup. It also wraps each reader's [credential vault](../docs/v2.0/platform/credential-vault.md) key. A database backup restored with another key file keeps the books and notes, but each reader has to link their AI keys and library accounts again. [Kavita Docker layout](https://wiki.kavitareader.com/installation/docker/) · [Kavita privacy settings](https://wiki.kavitareader.com/troubleshooting/faq/)

## External Kavita with a private CA

For an upstream Kavita signed by a household CA, set `KAVITA_CA_PEM` to the absolute path of the CA's public PEM bundle and use the Compose override. The container needs read access to that public file. Use the DNS hostname listed on the upstream certificate, including the Kavita path if it has one. Keep the CA private key and server private key on their respective hosts.

```sh
docker compose -f compose.yaml -f deploy/compose.kavita-ca.yaml up -d --build
```

The mounted trust bundle applies to WordPerch's Kavita client and replaces that client's default roots. The browser's inbound WordPerch HTTPS trust is separate. A native installation can set `WORDPERCH_KAVITA_CA_FILE` directly. After replacing a CA bundle, recreate the service so it reloads the trust configuration.

## Sign-in with your identity provider

Readers can link a household identity provider that speaks OpenID Connect, such as Authentik, Keycloak or Authelia, to their WordPerch account and then sign in with it. It opens only an account it was linked to. The provider must support PKCE (S256).

### Set it up in Admin

Open **Admin → Sign-in** in the web reader. Enter the provider's issuer URL, the client ID, the client secret for a confidential client, and the name the sign-in button shows. Optionally, add reader groups. When reader groups are set, only their members may sign in. The page shows the redirect URI and back-channel logout URI to register at the provider. WordPerch reads the provider's discovery document before saving, and refuses an issuer that doesn't answer or that names another issuer. The client secret is sealed with the installation key and never shown again. Leave the secret field empty to keep it. WordPerch asks the provider for `openid profile email`.

**Linking readers.** A reader signs in to their WordPerch account and links the provider in **Settings → Account**. An identity nobody linked opens nothing, whatever its email, name or groups. Readers from before WordPerch accounts who only used the provider [make an account once](../docs/v2.0/platform/independent-accounts.md#a-household-from-before) and keep that link.

**Permissions by group.** Under **Permissions by group**, set what members of each provider group may do: libraries, downloads, uploads, metadata and Intelligence. At each sign-in, WordPerch sets the reader's permissions from the groups the provider names. A reader in several groups gets everything any of them allows. A reader in no mapped group gets the defaults. Once you change a reader's permissions by hand, your choice wins over their groups from then on. **Use groups** in that reader's panel hands them back. Request limits are always yours to set.

**If the provider goes away.** Every account keeps its password or passkey and its recovery code, so nobody is locked out when the provider stops working or is removed. The provider never opens **Your server**. That takes the linked admin's phone, passkey or password, or a code from the server computer.

**TVs.** A TV pairs as before. Scanning its QR code with a phone opens the web reader. If prompted, sign in to WordPerch. The web reader then opens **Settings → Devices** with that TV ready to approve.

### Set it up in the environment

The environment can set the provider instead. Admin then shows it without letting you change it there. Register WordPerch as a client at the provider with the redirect URI `<WORDPERCH_PUBLIC_ORIGIN><WORDPERCH_BASE_PATH>/api/v2/auth/oidc/callback`, then set:

| Variable | Meaning |
| --- | --- |
| `WORDPERCH_OIDC_ISSUER` | The provider's issuer URL, exactly as its discovery document names it. HTTPS, or HTTP on a private network with `WORDPERCH_ALLOW_PRIVATE_HTTP=true`. |
| `WORDPERCH_OIDC_CLIENT_ID` | The client ID from the provider. |
| `WORDPERCH_OIDC_CLIENT_SECRET_FILE` | Optional. A file holding the client secret, for a confidential client. Leave it out for a public client: PKCE protects the code either way. |
| `WORDPERCH_OIDC_NAME` | What the sign-in button calls the provider, such as `Authentik`. |
| `WORDPERCH_OIDC_SCOPES` | Optional extra scopes, comma-separated, such as `profile,email,groups`. `openid` is always asked for. |
| `WORDPERCH_OIDC_ROLE_CLAIM` | The claim holding group or role names. Defaults to `groups`. A dotted path such as `realm_access.roles` reaches a nested claim. |
| `WORDPERCH_OIDC_READER_ROLES` | Optional, comma-separated. Only accounts with one of these values may sign in as a reader. Empty allows any linked account. |
| `WORDPERCH_OIDC_ADMIN_ROLES` | Optional, comma-separated. Members may sign in as a reader even when they are in no reader group. It gives no admin rights. |
| `WORDPERCH_OIDC_CHECK_MINUTES` | Optional. How often WordPerch asks the provider whether each sign-in still has access. Defaults to 15. |
| `WORDPERCH_OIDC_SESSION_HOURS` | Optional. How long a provider sign-in lasts after the provider last confirmed it. Defaults to 12. At least twice the check interval. |

Use the linking steps above for each reader. A provider account links to one reader only, and an unlinked account signs no reader in. The owner's claim code is still needed to establish the first owner. Recreate WordPerch after changing these values.

### When the provider removes access

A sign-in through the provider lasts only while the provider keeps confirming it. This covers the reader session and any TV paired from that session. Sign-ins with a password or passkey aren't affected. WordPerch ends a provider sign-in in three ways:

- **Back-channel logout, at once.** Register `<WORDPERCH_PUBLIC_ORIGIN><WORDPERCH_BASE_PATH>/api/v2/auth/oidc/backchannel-logout` as the client's back-channel logout URI. When an account signs out at the provider, or the provider ends its sessions, the sign-ins it names end straight away. Turn on the provider's session ID (`sid`) option so a single sign-out ends only that session.
- **Refresh checks, within `WORDPERCH_OIDC_CHECK_MINUTES` plus a minute.** When the provider issues refresh tokens, WordPerch uses each sign-in's token on that interval. Some providers need the `offline_access` scope in `WORDPERCH_OIDC_SCOPES` for this. A refused token or a disabled account ends the sign-in. So does an account whose groups no longer grant a role. Refresh tokens are sealed with the installation key.
- **The session window, within `WORDPERCH_OIDC_SESSION_HOURS`.** A sign-in the provider hasn't confirmed in that time ends, even if the provider can't be reached. Without refresh tokens, nothing renews a sign-in, so readers sign in again, and re-pair TVs, after that many hours.

### Backups and updates

The server backs itself up every night and checks once a day for a newer version. Neither needs setup. See [what it keeps and what it tells you](../docs/v2.0/WP-10-OPERATIONS.md).

| Setting | Effect |
|---|---|
| `WORDPERCH_BACKUP_DIR` | Optional. Where backups go. Defaults to `backups` in the state folder. Another disk is safer. |
| `WORDPERCH_NIGHTLY_BACKUPS` | Optional. Set to `off` if something else already backs this server up. |
| `WORDPERCH_UPDATE_CHECK` | Optional. Set to `off` to never ask GitHub for newer versions. |
| `WORDPERCH_UPDATE_URL` | Optional. Another address to ask, with GitHub's releases format. |
| `WORDPERCH_OUTSIDE_SOURCES` | Optional. Set to `off` to never look up authors, whatever plugins are on. See [Outside sources](../docs/v2.0/platform/outside-sources.md). |

### Diagnostics

The server keeps its own errors and timings on this machine, at most 160 MB, and sends them nowhere. See [Diagnostics](../docs/v2.0/platform/diagnostics.md).

| Setting | Effect |
|---|---|
| `WORDPERCH_DEVELOPMENT_MODE` | Optional. Set to `true` only on a development install. It also records what the owner's own reader accounts search, ask and are told, until the setting is removed. |

### Readers' automations

Readers send highlights, notes and reading milestones elsewhere from **Settings → Automations**. See [Automations and hooks](../docs/v2.0/platform/automations.md). Webhooks and Readwise work without setup. Two settings change what readers can choose:

| Setting | Effect |
|---|---|
| `WORDPERCH_AUTOMATION_EXPORT_DIR` | Optional. A folder where readers' Markdown exports go, each in a folder of its own. Readers can choose a Markdown folder only when this is set. Mount it where your notes app, such as an Obsidian vault, syncs from. |
| `WORDPERCH_AUTOMATION_ALLOW_PRIVATE` | Optional. Set to `true` to let readers' webhooks reach addresses on your home network, over HTTP too. Off, webhooks reach only public HTTPS addresses. |

The owner can narrow what each reader may do in **Admin → Readers**: which libraries they see, and whether they can download books, upload archives and metadata, edit metadata and use Intelligence. Everything is allowed until the owner changes it. These limits add to the Kavita account's own permissions and are enforced by the server for the reader's devices and paired TVs. The apps hide what's turned off. With Intelligence off, readers don't see Ask, Talk, X-Ray, the people in search, quizzes and recaps, Explain in the Notebook, or the Intelligence and AI-account settings. With downloads off, "Save to this device" is gone. With uploads off, so is importing an export. An app picks up a change the next time it starts or signs in, and the server refuses the action in the meantime.

## Private proxy and Tailscale

A reverse proxy needs to preserve the configured base path and provide trusted HTTPS. Set `WORDPERCH_PUBLIC_ORIGIN` to the browser's exact HTTPS origin without a path. Optionally set `WORDPERCH_BASE_PATH=/wordperch` and forward that path to WordPerch unchanged. Recreate WordPerch after changing either value.

An existing private Tailscale Serve configuration can proxy host loopback. The optional [Tailscale override](compose.tailnet.yaml) uses a distinct node in the WordPerch container's network namespace and maps port 443 to the core server. Render it with:

```sh
docker compose -f compose.yaml -f deploy/compose.tailnet.yaml config
```

For that mode, enroll the sidecar in an operator-authorized tailnet, enable tailnet HTTPS, set the resulting HTTPS origin and check reachability from a second enrolled device. Sidecar and real second-device acceptance are still open. The core needs neither Tailscale nor model access for local recovery. [Tailscale container parameters](https://tailscale.com/docs/features/containers/docker/docker-params) · [Tailnet HTTPS certificates](https://tailscale.com/docs/how-to/set-up-https-certificates)

## Alerts while WordPerch is closed

Readers choose which news reaches each device in **Settings → Notifications**. While WordPerch is open, every device checks the Inbox every few minutes. While it is closed, news reaches the device in one of these ways:

- **Browsers** use Web Push. Your server encrypts each message for that browser alone (RFC 8291) and signs it with its own key (VAPID, RFC 8292). The key is made on first use and stored encrypted with the installation key. The browser's push service (Google's for Chrome, Mozilla's for Firefox, Apple's for Safari) carries the message without being able to read it. Web Push needs the HTTPS origin in `WORDPERCH_PUBLIC_ORIGIN`. Set `WORDPERCH_PUSH_CONTACT` to a `mailto:` or `https:` address the push services can use to reach you; it defaults to the public origin.
- **Android** uses UnifiedPush when the reader has a distributor app, such as ntfy, and needs no Google service. Without a distributor, the phone checks the Inbox in the background about every 15 minutes, when Android allows it.
- **iPhone and iPad** check in the background when iOS allows it, which needs no setup. For faster alerts, run the relay described below.

A device's alerts end when it signs out, when the reader deletes their profile, or after a month without use. Push endpoints must be public HTTPS addresses. To use a push server on your own network, set `WORDPERCH_PUSH_ALLOW_PRIVATE=true`. Even then, WordPerch never posts to this machine itself, or to link-local and metadata addresses.

### The iPhone and iPad relay (optional)

Apple delivers pushes only from a developer account's key, so this relay is yours to run. It needs an Apple developer account, an APNs key (`.p8`), and an app build signed by your team with the `aps-environment` entitlement. The relay never learns what the news is. WordPerch sends it only a device token, and the relay sends a silent wake-up; the app then reads the Inbox from your server itself.

```sh
WORDPERCH_RELAY_APNS_KEY_FILE=/secrets/AuthKey_ABC123.p8 WORDPERCH_RELAY_APNS_KEY_ID=ABC123 \
WORDPERCH_RELAY_APNS_TEAM_ID=TEAM456 WORDPERCH_RELAY_APNS_TOPIC=com.wordperch.app \
WORDPERCH_RELAY_SECRET=<at least 32 random characters> wordperch relay
```

The relay listens on `127.0.0.1:8786` (`WORDPERCH_RELAY_BIND_ADDRESS`, `WORDPERCH_RELAY_PORT`). Set `WORDPERCH_RELAY_APNS_SANDBOX=true` for development builds. It reads only these `WORDPERCH_RELAY_*` settings and opens no database. If one is missing or wrong, it stops at once with `WordPerch could not start or run the command:` and the reason. The key must be the `.p8` file Apple gave you, unchanged. The relay talks to Apple over HTTP/2 only and keeps one connection open between wake-ups. Then start WordPerch with `WORDPERCH_PUSH_RELAY=http://127.0.0.1:8786` and the same `WORDPERCH_PUSH_RELAY_SECRET`. iOS decides when a silent wake-up runs, and it may delay or drop wake-ups for an app the reader rarely opens.

## Reproduce the local development evidence

Use Docker Compose, Node.js with built-in fetch and Python 3. Run from the repository root. The checks create unique disposable projects and volumes. They exercise the production web shell and server API for owner recovery and restarts.

```sh
docker compose -p wordperch-v2-build build wordperch
./tools/verify install --library external --ingress loopback
./tools/verify install --library managed --ingress loopback
```

The external case checks recovery without Kavita. Set `WORDPERCH_TEST_EXTERNAL_STOCK=1` to add a separate stock Kavita instance. The managed case verifies two readers with different library grants, EPUB checksums and saved positions. Add `WORDPERCH_TEST_MANAGED_RESTORE=1` to restore the Kavita configuration to a new volume and verify both readers again. Use `--ingress private-https` with OpenSSL to run through a disposable TLS proxy.

For browser rendering and saved-position checks, run [the household test](../docs/contributing/README.md#check-a-change). Review [backup and restore](../docs/v2.0/WP-10-OPERATIONS.md) before an upgrade.
