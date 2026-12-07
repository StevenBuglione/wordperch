# Wordperch gateway host

Use the existing service manager when available. Keep the same private config file, SQLite database and checkout paths when restarting or updating. Stop any foreground test instance before starting the persistent service. Run Python with the same unprivileged account that owns the private config. Changing a Serve route is independent of restarting Python.

## Linux with systemd

Create `~/.config/systemd/user/wordperch-gateway.service` using the actual absolute Python, checkout and config paths. Use a Python executable available to the service account after reboot. The unit only carries the path to the private config.

```ini
[Unit]
Description=Wordperch library gateway

[Service]
Environment="FLOWREAD_CONFIG=%h/.config/wordperch/config.json"
ExecStart=/usr/bin/python3 "/absolute/path/to/wordperch/server/flowread.py"
Restart=on-failure
RestartSec=5s

[Install]
WantedBy=default.target
```

```sh
systemctl --user daemon-reload
systemctl --user enable --now wordperch-gateway.service
systemctl --user status wordperch-gateway.service
```

For a host that needs to run without a logged-in desktop user, check `loginctl show-user "$USER" -p Linger`. Enable linger for that account if needed for the requested setup. On a declaratively configured host, use its normal service management instead of writing a second unit. Inspect service diagnostics with `journalctl --user -u wordperch-gateway.service`.

## macOS with launchd

Install a LaunchAgent at `~/Library/LaunchAgents/com.wordperch.gateway.plist` using the actual absolute paths. Use `plutil -lint` before loading it. A LaunchAgent runs in the user's logged-in session. For an existing unattended server, prefer its existing service runner, or a LaunchDaemon configured with an unprivileged `UserName` and that user's paths. Use the same Tailscale device and Serve route in either case.

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>com.wordperch.gateway</string>
    <key>ProgramArguments</key><array>
        <string>/absolute/path/to/python3</string>
        <string>/absolute/path/to/wordperch/server/flowread.py</string>
    </array>
    <key>EnvironmentVariables</key><dict>
        <key>FLOWREAD_CONFIG</key><string>/absolute/path/to/.config/wordperch/config.json</string>
    </dict>
    <key>KeepAlive</key><true/>
    <key>StandardErrorPath</key><string>/absolute/path/to/.config/wordperch/gateway.log</string>
</dict>
</plist>
```

```sh
launchctl bootstrap "gui/$(id -u)" "$HOME/Library/LaunchAgents/com.wordperch.gateway.plist"
launchctl print "gui/$(id -u)/com.wordperch.gateway"
```

When the plisted service is already loaded, use `launchctl kickstart -k "gui/$(id -u)/com.wordperch.gateway"` to restart it after a config-only change. A new plist definition may need `bootout` and `bootstrap` in that same domain. With the Mac App Store or standalone variant of Tailscale, use its documented CLI invocation if `tailscale` is missing from `PATH`. Serve's port proxy works on these variants. [Tailscale on macOS](https://tailscale.com/docs/install/mac) · [Serve platform limits](https://tailscale.com/docs/features/tailscale-serve#limitations)

## Windows with native Python and Tailscale

Use native Windows Python and Tailscale on the same host so Serve can reach Python on the host's `127.0.0.1`. Run these commands from the checkout in PowerShell. Use `python` if the Python launcher `py` is unavailable. Keep the config under the service user's profile with its private file permissions.

```powershell
$skill = '.agents/skills/wordperch-tailnet-setup'
# Set $gateway to this reader's planned HTTPS URL first.
py -3 "$skill/scripts/setup.py" config --gateway $gateway
$env:FLOWREAD_CONFIG = "$HOME/.config/wordperch/config.json"
py -3 server/flowread.py
```

To persist the gateway, create a Windows Task Scheduler task for the user's account. Set an **At log on** trigger, run the absolute Python executable with `"C:\path\to\wordperch\server\flowread.py"`, and provide `FLOWREAD_CONFIG` in that user's environment. Set it to restart if the process fails. For a host managed without an interactive login, use its existing service runner with the same account and private configuration. If packaging on Windows, use `npm ci` and `py -3 "$skill/scripts/setup.py" pack --gateway $gateway --package-id $package_id`. [Tailscale on Windows](https://tailscale.com/docs/install/windows)

## Upload to Even Hub from the terminal

The packer uses the repo's pinned CLI. The commands below use CLI 0.3.1 for the account and deployment operations. First run `self-check` with the same CLI to verify the signed-in account. If authentication is needed, have the reader run that CLI's interactive `login` command or continue in their signed-in portal session. Verify the selected package and existing **Testing group** before uploading a build containing the reader's hostname. Use `create` for the first build and `upload` for later versions. [Even Hub apps](https://hub.evenrealities.com/docs/cli/apps) · [Builds](https://hub.evenrealities.com/docs/cli/builds)

```sh
npx --yes @evenrealities/evenhub-cli@0.3.1 self-check
npx --yes @evenrealities/evenhub-cli@0.3.1 create "$package" \
  --package-id "$package_id" --name Wordperch --tagline 'Read your EPUBs on Even G2'
# For an existing project, replace create with the upload command below.
npx --yes @evenrealities/evenhub-cli@0.3.1 upload "$package" --package-id "$package_id"
npx --yes @evenrealities/evenhub-cli@0.3.1 testers --package-id "$package_id"
```

Invite just the reader's Even account if needed and authorized. Have them accept their invitation before installing. Promote the package version printed by the build and verify the `Beta` channel. Keep the project out of public distribution. [Even Hub testers](https://hub.evenrealities.com/docs/cli/testers)

```sh
# Run this only when the reader needs an invitation.
npx --yes @evenrealities/evenhub-cli@0.3.1 testers add --package-id "$package_id" "$reader_email"
npx --yes @evenrealities/evenhub-cli@0.3.1 promote "$version" --package-id "$package_id" --to beta
npx --yes @evenrealities/evenhub-cli@0.3.1 ls "$package_id"
```

## Diagnose connection failures

| Observation | Check |
| --- | --- |
| Loopback `/health` fails | Check the service, config path, local port and service-account access. Check that a different process is not using that port. |
| Loopback works but HTTPS `/health` fails | Inspect `tailscale serve status`, MagicDNS, HTTPS approval and the tailnet policy for the iPhone. Verify the host is awake and the iPhone is on the intended tailnet. A self-issued certificate or TLS bypass would fail to establish the required trust. |
| HTTPS `/health` works, `/library` returns 403 | Match the iPhone's Tailscale login to `FLOWREAD_TAILSCALE_LOGIN`. Confirm the iPhone is signed in as a user. Tailscale Serve does not send a user identity for tagged caller devices. |
| `/library` returns 400 or 502 after authentication | Check OPDS reachability, the upstream account, and that redirects and EPUB URLs stay on the configured upstream origin. Keep feed credentials out of logs and diagnostics. |
| Library and downloads work in Safari but the Even app fails | Confirm the installed version, then compare the destination HTTPS origin to the `.ehpk` whitelist. Diagnose the actual WebView CORS origin if needed. |

For CORS diagnosis, temporarily set `"FLOWREAD_LOG_DENIED_ORIGINS": "1"` in the private config and restart. Retry in the Even app. Look for `Wordperch denied Origin` in the service's stderr. If a reproducible rejection names an unexpected origin, confirm it belongs to Even's actual local WebView or the user's hosted reader, then append just that origin to `FLOWREAD_ALLOWED_ORIGINS`. Keep wildcard and opaque `null` origins disabled. If no request arrives, check Even Hub's whitelist and the phone's network path. Remove the diagnostic setting and restart after diagnosis. Verify both browsing and a download in the Even app.

## Remove a test deployment

Remove just the mount this setup added. Match the flags and port used when creating it.

```sh
tailscale serve --bg --https=443 --set-path=/wordperch off
```

Stop and disable the gateway's service if it was added for the test. Preserve the private config and database unless the reader requests their removal. Verify other Serve routes and the tailnet's settings through `tailscale serve status`.
