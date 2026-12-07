# One Even Hub package with split DNS

Use the same origin, `https://library.wordperch.internal`, in every copy of the shared Even app. Each tailnet forwards that name to the reader's private DNS resolver, which returns their gateway's Tailscale address. `.internal` is reserved for private use. Caddy creates a separate private CA for each installation and renews its HTTPS certificate. The setup uses the free Tailscale Personal plan and the reader's existing hardware. It needs no public domain, shared signing key, or Wordperch relay. [Tailscale split DNS](https://tailscale.com/docs/reference/dns-in-tailscale#restricted-nameservers) · [.internal reservation](https://www.icann.org/en/system/files/files/presentation-iana-update-25sep24-en.pdf) · [Caddy local HTTPS](https://caddyserver.com/docs/automatic-https#local-https)

This pilot uses a Linux gateway because the referenced Tailscale auth helper runs on Linux. Kavita or calibre can stay on any reachable host. Validate an installed beta before promoting the connection as a public release feature.

## Set up the reader's gateway

Use an existing Linux machine that can reach the user's OPDS feed. Connect it and the iPhone to the reader's own tailnet. Determine the gateway's actual address with `tailscale ip -4`. Determine the exact Tailscale user login on the iPhone, which can differ from the gateway's login. See the main skill for getting the OPDS feed and the [host reference](host.md#linux-with-systemd) for the gateway service. Leave current Serve and DNS settings in place during the pilot. Choose a different gateway device if its Tailscale address already has a conflicting port 53 or 443 listener.

From the checkout, prepare the private gateway configuration. The config helper reads the OPDS credentials in the terminal and keeps them in the service user's private config instead of the app package.

```sh
skill=.agents/skills/wordperch-tailnet-setup
python3 "$skill/scripts/setup.py" config --shared
FLOWREAD_CONFIG="$HOME/.config/wordperch/config.json" python3 server/flowread.py
```

For an existing installation, add `https://library.wordperch.internal` to `FLOWREAD_ALLOWED_ORIGINS`. Keep the database and OPDS settings. Check that `FLOWREAD_TAILSCALE_LOGIN` matches the reader and that the access-key field can stay blank. For the hosted iPhone reader, build `dist` and set `FLOWREAD_WEB_ROOT` as in the main skill.

## Route only the private Wordperch name

Use an existing DNS service if it can serve the one private record, or start a dedicated dnsmasq instance using this configuration. Substitute the real address in both places. Bind only on the gateway's Tailscale address and use its existing host firewall configuration to limit access to the Tailscale interface. Serve DNS on TCP and UDP 53 and HTTPS on TCP 443. The dedicated DNS service handles just this private hostname and has no upstream resolver.

```ini
bind-interfaces
listen-address=100.x.y.z
no-hosts
no-resolv
local=/wordperch.internal/
host-record=library.wordperch.internal,100.x.y.z
```

In the reader's Tailscale admin DNS page, add the gateway's Tailscale IP as a **restricted nameserver** for `wordperch.internal`. Keep the existing nameservers and resolver policy. The iPhone must accept the tailnet DNS configuration. Verify the hostname resolves to the correct address from a separate device connected to the tailnet before testing the app. If a macOS client uses Tailscale DNS, use its native resolver or a normal HTTPS request for the end-to-end check. [Tailscale DNS configuration and testing](https://tailscale.com/docs/reference/dns-in-tailscale)

## Terminate HTTPS and verify the Tailscale user

Run the official [Tailscale `nginx-auth` helper](https://github.com/tailscale/tailscale/tree/main/cmd/nginx-auth) on its private Unix socket. Use the host's package and service manager where available. Grant the Caddy service account access to the auth socket using the service's group permissions. Keep the auth socket and loopback gateway local. Never authorize using a caller-supplied identity or forwarded IP. Caddy replaces both with data from the actual connection and the auth service. [Caddy forward authentication with Tailscale](https://caddyserver.com/docs/caddyfile/directives/forward_auth#tailscale) · [Auth helper headers](https://github.com/tailscale/tailscale/blob/main/cmd/nginx-auth/nginx-auth.go)

If building the helper on a different Linux distribution from the gateway, use `CGO_ENABLED=0` with `go install tailscale.com/cmd/nginx-auth@<compatible-version>` so the binary can run without the build host's dynamic loader. Check that the auth service starts and that the library returns `200` from a user-owned Tailscale device before configuring iPhone trust.

Use a dedicated Caddy instance or adapt the existing configuration without changing its other sites. Persist this instance's Caddy data directory with restricted permissions. Supply `WORDPERCH_TAILSCALE_IP` to the service. Replace the auth socket path and gateway port below if they differ locally.

```caddyfile
{
    admin off
    skip_install_trust
    auto_https disable_redirects
}

https://library.wordperch.internal {
    bind {$WORDPERCH_TAILSCALE_IP}
    tls internal
    route /wordperch/* {
        request_header -Tailscale-User-Login
        forward_auth unix//run/tailscale-nginx-auth/tailscale-nginx-auth.sock {
            uri /auth
            header_up Remote-Addr {remote_host}
            header_up Remote-Port {remote_port}
            copy_headers Tailscale-User>Tailscale-User-Login
        }
        reverse_proxy 127.0.0.1:8785
    }
}
```

Caddy writes the public root certificate at `pki/authorities/local/root.crt` in its data directory. Transfer only `root.crt` directly to the reader, for example by AirDrop from their computer. Keep the CA keys on the gateway. Explain that trusting a root affects TLS trust system-wide and that control of its private key matters. Have the reader install their own certificate and enable full trust in **Settings → General → About → Certificate Trust Settings**. Use a separate CA for every gateway. No shared root is distributed with Wordperch. Keep normal TLS verification on. [Apple certificate trust](https://support.apple.com/en-us/102390)

If Taildrop is already enabled, use `tailscale file cp` to deliver the public certificate or a certificate-only `.mobileconfig` profile to the reader's specific iPhone Tailscale IP. Confirm the iPhone belongs to the same user and have the reader approve the profile and trust setting. If Files previews the profile without making it available in Settings, deliver it through Safari over an existing trusted, private HTTPS endpoint using the `application/x-apple-aspen-config` MIME type. [Taildrop](https://tailscale.com/docs/features/taildrop?tab=ios) · [Apple profile installation](https://support.apple.com/en-us/102400)

## Build once, verify on each device

The project maintainer builds the shared package once per release. The helper keeps the canonical package ID in `app.json` and stages an exact origin whitelist for the shared name. Individual readers reuse that same beta or store build and skip the build command.

```sh
npm ci
python3 .agents/skills/wordperch-tailnet-setup/scripts/setup.py pack --shared
```

On the iPhone, first open `https://library.wordperch.internal/wordperch/health` in Safari, then `/wordperch/library`. Confirm the certificate is trusted and the catalog belongs to this reader. Install the shared Wordperch beta using the maintainer's Even Hub distribution. The shared app uses `https://library.wordperch.internal/wordperch` automatically. To retry from **Settings → Library connection**, leave **Access key** blank and tap **Connect**. Verify title browsing, an EPUB download, bookmark sync, and R1 playback with the phone locked for five minutes. Verify that another tailnet account cannot retrieve the catalog, and that the fixed hostname becomes unreachable when Tailscale is disconnected. Reconnect Tailscale after testing.

On removal, delete just the restricted Wordperch DNS record from the tailnet, stop the dedicated services, and remove the specific certificate profile from iOS. Keep the original Serve setup and library data available until the new beta succeeds.
