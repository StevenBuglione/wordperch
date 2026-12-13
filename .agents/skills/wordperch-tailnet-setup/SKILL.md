---
name: wordperch-tailnet-setup
description: For legacy WordPerch V1 only. Set up or troubleshoot the original Python gateway for Even G2 and iPhone. Use the shared Even Hub package with Tailscale split DNS and local managed HTTPS, or maintain an existing direct Tailscale Serve deployment.
---

# Set up Wordperch V1 on a personal tailnet

These steps apply only to the legacy Python gateway. For WordPerch 2.0 use the Kotlin server and its bundled Kotlin/Wasm client at `/reader/`. In a repository checkout, see `docs/v2.0/05-install-operations.md` and `docs/contributing/README.md` for 2.0 installation and web builds.

For a **single Even Hub package shared by readers on different tailnets**, use the [shared hostname procedure](references/shared-hostname.md). Every copy of the app uses `https://library.wordperch.internal`. Each reader's tailnet resolves that address to their own gateway. Caddy issues and renews that installation's certificate. The reader must explicitly trust their own gateway's root certificate on the iPhone once. This is a pilot until the installed Even beta and phone-lock behavior are verified. Readers using the shared package skip the per-host packaging steps below.

## Existing direct Tailscale Serve setups

Use an existing computer that can reach the library. It runs the loopback Wordperch gateway and Tailscale Serve. The reader's iPhone connects to the same tailnet. Tailscale requests and renews a publicly trusted Let's Encrypt certificate for the host's `*.ts.net` name. Use the free Personal plan for personal reading. This setup uses the reader's own hardware and accounts. It requires no domain purchase, certificate files, paid hosting, router forwarding, or Tailscale Funnel. The hostname appears in public certificate transparency logs, so mention that before enabling HTTPS and use a neutral device and tailnet name if the reader wants one. The service remains inside the tailnet. [Tailscale Personal plan](https://tailscale.com/docs/account/manage-plans/free-plans-discounts) · [Serve certificate renewal](https://tailscale.com/docs/solutions/host-private-server-docker) · [Certificate transparency](https://tailscale.com/docs/how-to/set-up-https-certificates)

## Find the host and library

1. Use the existing [Wordperch checkout](https://github.com/StevenBuglione/wordperch) or clone it. Check for an existing gateway, SQLite database, service manager and Serve mounts. Preserve them when updating a working deployment. Use a regular user account with Python 3.9 or later for the gateway. The build machine needs Node 24 and npm. It can be the same host. Keep the host at a stable path and awake when remote access is needed.
2. Install Tailscale on the host and iPhone using the platform's supported installation path. Have the reader sign in to their Personal tailnet on both. In the tailnet's DNS settings enable MagicDNS. From the host, read `tailscale status --json` and extract just `Self.DNSName`, removing its final dot. Determine the iPhone user's exact Tailscale login from the account or `tailscale whois <iPhone-Tailscale-IP>`. Use the iPhone identity even if the gateway host is tagged or belongs to a different account. The iPhone must be signed in as a user and allowed to reach the gateway host on the Serve HTTPS port by the existing tailnet policy. [Install Tailscale](https://tailscale.com/docs/install) · [Serve identity headers](https://tailscale.com/docs/features/tailscale-serve#identity-headers)
3. For Kavita, get the reader's OPDS URL from **Settings → 3rd Party Clients** and use a hostname reachable from the gateway. Ask the reader to paste it into the hidden terminal prompt or use an existing private config. The URL can contain an auth key. For calibre, use the Content server's `/opds` feed and its HTTP login if enabled. Use HTTPS for a remote upstream that needs a password. Keep upstream credentials on the gateway. [Kavita OPDS setup](https://wiki.kavitareader.com/guides/3rdparty/koreader/) · [calibre Content server](https://manual.calibre-ebook.com/server.html)

## Set up the private gateway

Check `tailscale serve status` and `tailscale funnel status` first. For a new deployment use `/wordperch` on private HTTPS port 443. Reuse the existing mount on an established installation so saved connections and home-screen shortcuts still work. If the port is used by Funnel, use a separate private HTTPS port supported by the host and its tailnet policy. Set `gateway` to the full Serve URL using the host's DNS name. Include any nondefault HTTPS port in that URL.

For a fresh deployment, run from the checkout. Use the installed skill directory for `skill` if it lives outside the repo. The examples use POSIX shell syntax. The [host reference](references/host.md) includes Windows equivalents and persistence steps.

```sh
skill=.agents/skills/wordperch-tailnet-setup
gateway='https://your-host.your-tailnet.ts.net/wordperch'
python3 "$skill/scripts/setup.py" config --gateway "$gateway"
FLOWREAD_CONFIG="$HOME/.config/wordperch/config.json" python3 server/flowread.py
```

The helper writes a private `config.json` and sets the SQLite file path next to it. For an existing config, keep its database and upstream settings. Use the exact `FLOWREAD_TAILSCALE_LOGIN`, clear `FLOWREAD_GATEWAY_TOKEN` for Tailscale-only authentication, and add this gateway's HTTPS origin without its mount path to `FLOWREAD_ALLOWED_ORIGINS`. Keep the gateway bound to `127.0.0.1` and put Tailscale Serve on that same host. The gateway trusts the identity headers Serve strips and regenerates. Avoid a parallel proxy or any LAN, container or public port mapping that exposes the gateway directly.

For the iPhone home-screen reader, run `npm ci` and `npm run build` on the host, then set `FLOWREAD_WEB_ROOT` in the private config to the absolute path of the checkout's `dist` directory. For a fresh config after building, pass `--web-root dist` to the helper. Use the OS service manager for the gateway once the foreground check succeeds. [Persistent host setup](references/host.md)

Verify `curl -fsS http://127.0.0.1:8785/health` from the host. In a separate terminal expose exactly this route, using the configured loopback port and chosen private HTTPS port.

```sh
tailscale serve --bg --https=443 --set-path=/wordperch http://127.0.0.1:8785
```

If Serve prompts to enable HTTPS, have the tailnet owner complete its browser flow and rerun Serve if needed. Keep TLS verification enabled. Record the exact URL the command outputs and confirm it matches the configured origin. The first request can take longer while the certificate is issued. The `--bg` route persists through Tailscale and host restarts. [Serve CLI](https://tailscale.com/docs/reference/tailscale-cli/serve)

## Build and install the Even app

Even Hub checks an exact HTTPS origin in the packaged manifest. Different tailnet hostnames therefore need separate packages. Reuse the reader's own package ID for updates and verify the source version is newer than the installed beta before uploading. The helper only builds a local package. It preserves the tracked app manifest and includes zero OPDS credentials or library data. [Even Hub networking](https://hub.evenrealities.com/docs/build/networking)

```sh
npm ci
# Replace this example with the package ID in the reader's own Even Hub account.
package_id='com.yourhandle.wordperch'
python3 "$skill/scripts/setup.py" pack --gateway "$gateway" --package-id "$package_id"
```

In the reader's [Even Hub portal](https://evenhub.evenrealities.com), create or open their project for that package ID. Upload the `.ehpk` from `build/`. Use **Testing group** for the reader's own Even account. Keep the tester list private to the intended reader and use **Promote to Beta** on the uploaded build. The [CLI commands](references/host.md#upload-to-even-hub-from-the-terminal) can handle these steps when the agent has authorized access to the reader's own project. Ask for the reader's account action when needed, including first sign-in or accepting their own invitation. On iPhone, install via **Even Realities → Me → Beta tester**. Use the beta for lock-screen and glasses-menu validation. [Even Hub Beta Testing](https://hub.evenrealities.com/docs/test/beta-testing)

In Wordperch on the phone, open **Settings → Library connection** and enter the full Serve URL ending in the configured mount path. Leave **Access key** blank. If the hosted reader is enabled, open `<gateway>/reader/` in Safari and add it to the Home Screen. The hosted reader gets its gateway address from the page URL and uses the same Tailscale identity.

## Verify on the reader's devices

- On the iPhone with Tailscale connected, open `<gateway>/health` in Safari to verify DNS, reachability and trusted HTTPS. Open `<gateway>/library` to independently verify the Tailscale identity and upstream. Use the HTTP status or ask whether it shows books. Avoid putting library data in setup logs or chat.
- Open Wordperch from the Even beta. Confirm the library loads and an EPUB downloads and opens. Pause and verify its location when reopening the same title. With the iPhone locked for five minutes, use R1 to play and pause. Try opening an already downloaded book with Tailscale temporarily disconnected on the iPhone, then reconnect it. Check network access and offline resume separately. If available, verify a different tailnet account receives `403` from `/library` without adding testers or sharing the library.
- If Safari works and the Even library doesn't, check the installed beta version and exact manifest origin before changing the gateway. If CORS is still failing, use the targeted diagnostic in the [host reference](references/host.md#diagnose-connection-failures). If the gateway is unavailable while the iPhone is locked, make sure Tailscale stays connected. If the reader wants automatic reconnection, check [iOS VPN On Demand](https://tailscale.com/docs/features/client/ios-vpn-on-demand?tab=ios) and their existing VPN before changing it.

Report the private endpoint to the reader, the installed beta version, the checks performed, and any phone action or verification still needed. When troubleshooting an existing setup, make the smallest repair that restores it. Preserve the reader's saved books and progress.


## Reading notes and quizzes

During server configuration offer the default Markdown vault beside the database or pass the reader's chosen folder with `--vault`. Wordperch manages the `Wordperch Notes` folder within it. If Obsidian runs on another machine, make that folder available through the reader's existing two-way file sync and test a real Markdown edit in both directions. Install the entire server directory, including the notebook, dictation and voice modules. Configure `FLOWREAD_VOICE_EXECUTABLE` and `FLOWREAD_VOICE_MODEL` for local whisper.cpp transcription. The gateway durably queues uploads and can finish processing while the phone is asleep.

If requested enable the reader's own assistant using `--ai-url`, `--ai-adapter` and `--ai-model`. A custom harness wrapper uses the HTTP contract in the repository README. Keep any provider key in the server configuration. Test one question and check its evidence against the supplied passage before using personal reading material.
