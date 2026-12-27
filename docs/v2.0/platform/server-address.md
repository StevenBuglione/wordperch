# A secure address through the owner's own Tailscale

[#345](https://github.com/StevenBuglione/wordperch/issues/345), part of [#342](https://github.com/StevenBuglione/wordperch/issues/342). Phones need HTTPS. A server that has no address of its own can get one from the owner's Tailscale account, with a certificate from Let's Encrypt. Nothing goes through WordPerch: there is no shared registration, no relay of ours and no Tailscale program to install by hand.

## The parts

| Part | Where | What it does |
| --- | --- | --- |
| The choice and its state | `crates/address-api`, `crates/address` | Keeps the choice, reports the steps, seals the Tailscale sign-in and gives the server its new address |
| `wordperch-address` | `programs/address` | Signs in to Tailscale, holds the address, ends the encryption and passes each visitor's bytes on. Written in Go with Tailscale's own library, `tsnet` |
| The setup step and the services | `crates/manager` | Asks, follows the steps, starts the program and removes it. [The server manager](server-manager.md#setup) |
| The two endpoints | `GET` and `PUT /api/v2/admin/server-address` | Shows the steps and takes the choice. The choice needs a signed-in session, never an API key |

The program runs beside the server as the same user. They meet at two private sockets in the address folder:

- `program.sock` carries one JSON object a line. The program says hello, reports each step and hands over whatever Tailscale's library wants kept. The server seals that with the installation key in `program.sealed`. The program writes no sign-in to the disk.
- `visitors.sock` carries the visitors. Each connection starts with a length and a short JSON introduction, then the visitor's own bytes. The program never reads a request.

An introduction says `internet` for a visitor through Funnel. For a device in the tailnet it names the device and, unless the device is tagged or shared in, the person who owns it.

## The steps

`starting`, `signIn`, `approve`, `approvePublic`, `certificate`, `checking`, `ready`. Each look asks Tailscale what is true now, so the program goes on from wherever it is after a restart, an approval or a lost connection. A person is only ever sent to `https://login.tailscale.com`. Both the program and the server refuse any other link.

The program checks the address before it says `ready`: the certificate has to be trusted for that name, and a public name has to be known on the internet. The server then restarts itself with the new address. The program stays up meanwhile and asks visitors to wait a moment.

## What can go wrong

| Trouble | When | What passes it |
| --- | --- | --- |
| `serviceUnreachable` | Tailscale hasn't answered for 45 seconds | Passes by itself |
| `signInEnded` | The sign-in ran out, after 180 days unless the owner changed that | Choosing the same address again shows a new sign-in link. That also works in the last 14 days, and the old sign-in holds the address until the new one is done |
| `deviceRemoved` | The server was removed from the tailnet before its sign-in ran out | The same |
| `certificateLimited` | Let's Encrypt has had too many requests | The program asks again after the time Let's Encrypt named, and never sooner than an hour |
| `certificateFailed` | The certificate wasn't made within three minutes | The program tries again every five minutes |
| `nameNotFound` | A public name isn't known on the internet after eleven minutes | Passes by itself |
| `notKept` | The server couldn't save the sign-in | Free space, then the program saves it again |

The server's own address on the home network keeps working in every case. An address the owner set up themselves is never replaced: the server answers `address_exists` and the program isn't started.

## When the server is renamed or moved

- **Renaming the device in Tailscale** gives it another address. The program reports it, the server saves it and restarts with it. Phones have to be connected again.
- **Passkeys belong to the address they were made at.** After any change of address people sign in with their password and add a new passkey. This also goes for a server that moves from its own address to this one.
- **A restored backup** on another computer has no Tailscale sign-in, because `address/` isn't in backups. It starts without a secure address and makes a new name when someone turns it on.
- **Turning it off and on again** keeps the name but asks for a new sign-in.
- **Copying the whole WordPerch folder** to a second computer isn't supported while the first one runs. Both would claim the same Tailscale device.

## In the app

**Your server → Secure address**, on the phone. It asks one question, "Who will use this server?", with "Just my devices" chosen. "Family too" first says that anyone on the internet can then reach the sign-in page. One progress bar follows the steps, and **Open Tailscale** opens the link of the step that needs a person. The page keeps looking while the server restarts.

Once the address works, the page shows it, when the sign-in ends and who may connect. Changing that or turning the address off asks first. After turning it off, the page says that Tailscale still lists the server as expired and opens that list. An address the owner set up is shown and can't be changed there. The row is hidden on a server that has neither.

**Your server** itself warns from 14 days before the sign-in ends, and when the address has stopped working. Both warnings lead to the page. `test/server_address_test.dart` covers all of this. Tablets, the web on a computer and TVs have no design of their own for it yet.

## What is private and what isn't

- Certificates are public. The name of the server and of the tailnet appear in the public certificate logs. The name is `shelf-` and six random letters, so it doesn't say what runs there.
- The program is built without Tailscale's log upload.
- Tailscale's library accepts the Let's Encrypt terms when it asks for the first certificate. The setup says so before anyone chooses.
- The TLS key and the Let's Encrypt account key are files in `address/tailscale`, readable only by the server's user. They aren't in backups. Turning the address off signs the device out of the tailnet and deletes them. Tailscale keeps the device in its list as expired until the owner removes it there, and `wordperch` says so with a link.
- With "Family too", anyone on the internet can reach the sign-in page.

## Building it

[build.nix](../../../programs/address/build.nix) builds the program for both processors from fixed files: Go itself ([go.json](../../../programs/address/go.json)) and each module ([modules.json](../../../programs/address/modules.json)), all by SHA-256. A machine that has them needs no network. `programs/address/carry FOLDER [ssh-destination]` puts them in a machine's Nix store from a folder, and checks each one.

`build-tags` lists the parts of Tailscale's library that are left out, such as log upload, SSH, file sharing and self-updates. Tailnet Lock stays in.

The licences of Go and of every module inside the program are in the bundle, in `share/wordperch/licences/wordperch-address.txt`. The build fails when one is missing, and compares that list with what the finished program says it contains.

## Checking and updating it

`tools/dev/rust-gate` runs two steps:

- `address-advisories` reads Go's vulnerability database for Go, Tailscale and every module in the program, as `cargo deny` does for Rust. It names the version that fixes a problem.
- `address` runs the program's own tests inside a Nix build, against stand-ins for Tailscale's service, its relay, Let's Encrypt and the server.

To move to a newer Tailscale, run `programs/address/pin tailscale.com@vX.Y.Z` with the pinned Go. For Go itself, change the version and hash in `go.json`. Once nixpkgs has a Go without known problems, use it and delete `go.json`.

`tests/integration/server_manager.py` runs the program from a real bundle under its real unit on Debian 12, Ubuntu 24.04 and Fedora 45, without the internet. It checks that the unit confines it, that the server keeps working when Tailscale can't be reached, and that the program follows a stop, a start, a kill, an update, a rollback, a power cut and an uninstall. All three passed on December 24, 2026, on x86-64.

A real Tailscale account was tried on December 25, 2026, on a clean Debian 12 virtual machine (x86-64):

- The sign-in link came 6 seconds after setup started. The certificate and address were ready within a minute of one approval in the browser.
- The private name had no public DNS record. After "Family too" had been on and off, the public relay didn't answer for it.
- "Family too" took about 10 seconds to turn on. The sign-in page loaded from the internet. Books, covers, details and the address page answered 401 or 403 without a sign-in, and forged identity headers changed nothing.
- Through the public relay, a 10.8 MB file arrived at about 3 MB a second, and one connection held for 81 seconds.
- After a restart of the computer the address was back in 15 seconds, without a new sign-in.

The whole way was walked on December 27, 2026, with stand-ins for Tailscale and Let's Encrypt and an Android emulator: the one command in a terminal, both approvals, the setup link in the app, the first account, and a book open on the phone, all over the secure address. The person typed only `Enter` and the number of the book folder. A two-way connection like a voice conversation passed 4,200 pieces of 50 ms each way unchanged, with two silent minutes in between.

Not tried on a real tailnet yet: a phone, music or a live voice conversation through the public relay, shared and tagged devices on a real tailnet, and an ARM computer. Recognising a person ("Continue as …") isn't built. The program tells the server whose device connects, and nothing uses it yet.
