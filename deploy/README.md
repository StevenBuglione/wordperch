# WordPerch 2.0 development install

This checkout builds a development image with the browser owner-setup page. See the [implementation status](../docs/v2.0/IMPLEMENTATION_STATUS.md) before using it with a library you depend on.

## Start and claim

From the repository root with Docker Engine and Compose v2 available:

```sh
docker compose up --build -d --wait
docker compose exec wordperch wordperch admin claim
```

Open `http://127.0.0.1:8785` on the Docker host or forward its loopback port from a headless host. Enter the claim code in the browser form. The code expires after 15 minutes, can be used once, and accepts ten failed guesses before requiring a new code. Keep it on the host or copy it directly into the form. After establishing the owner, use `docker compose exec wordperch wordperch admin recover` to recover the existing owner session. Using that recovery code revokes prior owner sessions. It preserves the owner's identity.

The application uses distinct named volumes for state and assets. Use local disk for the SQLite volume. If you change the host port, update `WORDPERCH_HOST_PORT` before starting Compose and open that port in the browser. The readiness endpoint is `/health/ready`. For a setup problem, check `docker compose ps` and `docker compose logs wordperch`.

## Managed Kavita

Set `KAVITA_BOOKS` to an existing EPUB directory and start `docker compose --profile kavita up --build -d --wait`. Open Kavita at `http://127.0.0.1:8786` on the host. Give Kavita the media path `/books` when creating a library and wait for its initial scan. Kavita has its own volume and stock account setup. Turn off **Send Data** in Kavita's admin settings for a local-only installation. The WordPerch server can reach this Compose service at `http://kavita:5000`. To try the reader shelf, initialize the encryption key once while the core is running:

```sh
docker compose exec wordperch wordperch admin init-key
```

Enable `WORDPERCH_ALLOW_PRIVATE_HTTP=true` in the Compose environment if using HTTP on the private managed network. Keep invitation-only admission for a private household. Set `WORDPERCH_ALLOW_READER_ADMISSION=true` to allow any verified user from the connected Kavita to join. Recreate the WordPerch container after changing those policy settings.

While signed in as the instance owner, open **Connect Kavita**. Enter `http://kavita:5000` for the private managed profile or a trusted HTTPS URL including the subpath for an external Kavita. Provide a verification Auth Key from a stock Kavita account. WordPerch verifies the reported version and reachable API without saving that key. After setup, open **Invite a reader**, enter the exact Kavita username, and share the one-time code privately. The reader selects **Use an invitation** and enters the code with their own Kavita Auth Key. The code expires after an hour. Creating another code for that username replaces the old one. Returning readers use their own Kavita key. An explicit environment URL remains available for automation. The browser owner claim remains available if the library is down. The key file is separate from database storage. Retain it independently in a protected backup. [Kavita Docker layout](https://wiki.kavitareader.com/installation/docker/) · [Kavita privacy settings](https://wiki.kavitareader.com/troubleshooting/faq/)

## External Kavita with a private CA

For an upstream Kavita signed by a household CA, set `KAVITA_CA_PEM` to the absolute path of the CA's public PEM bundle and use the Compose override. The container needs read access to that public file. Use the DNS hostname listed on the upstream certificate, including the Kavita path if it has one. Keep the CA private key and server private key on their respective hosts.

```sh
docker compose -f compose.yaml -f deploy/compose.kavita-ca.yaml up -d --build
```

The mounted trust bundle applies to WordPerch's Kavita client and replaces that client's default roots. The browser's inbound WordPerch HTTPS trust is separate. A native JVM installation can set `WORDPERCH_KAVITA_CA_FILE` directly. After replacing a CA bundle, recreate the service so it reloads the trust configuration. [Ktor TLS configuration](https://ktor.io/docs/client-ssl.html)

## Private proxy and Tailscale

A reverse proxy needs to preserve the configured base path and provide trusted HTTPS. Set `WORDPERCH_PUBLIC_ORIGIN` to the browser's exact HTTPS origin without a path. Optionally set `WORDPERCH_BASE_PATH=/wordperch` and forward that path to WordPerch unchanged. Recreate WordPerch after changing either value.

An existing private Tailscale Serve configuration can proxy host loopback. The optional `compose.tailnet.yaml` uses a distinct node in the WordPerch container's network namespace and maps port 443 to the core server. Render it with:

```sh
docker compose -f compose.yaml -f compose.tailnet.yaml config
```

For that mode, enroll the sidecar in an operator-authorized tailnet, enable tailnet HTTPS, set the resulting HTTPS origin and check reachability from a second enrolled device. Sidecar and real second-device acceptance are still open. The core needs neither Tailscale nor model access for local recovery. [Tailscale container parameters](https://tailscale.com/docs/features/containers/docker/docker-params) · [Tailnet HTTPS certificates](https://tailscale.com/docs/how-to/set-up-https-certificates)

## Reproduce the local development evidence

After `npm ci`, build the image with `docker compose -p wordperch-v2-build build wordperch`. Run each of these with Chromium available, or set `CHROME_BIN`.

```sh
./ops/verify install --library external --ingress loopback
./ops/verify install --library managed --ingress loopback
```

The checks create unique disposable projects and volumes, and test the real browser setup/recovery and container restart. The external case keeps Kavita absent to verify local recovery. The managed case checks Kavita opens alongside WordPerch. The managed read test opens, downloads and bookmarks EPUBs using two readers with different grants. Add `WORDPERCH_TEST_EXTERNAL_STOCK=1` to the external case to check the same workflow against a separately started stock Kavita container. Set `WORDPERCH_TEST_BUNDLE_DIR` to the extracted, verified install bundle after loading its image. Use `--ingress private-https` to check the same workflows through a disposable TLS proxy with a fixture certificate. [Verify a qualification bundle](../docs/v2.0/WP-10-OPERATIONS.md#verify-and-install-a-qualification-bundle)
