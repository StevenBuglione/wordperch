# A throwaway server for one sitting

`tools/dev/sitting-machine` makes a computer for the owner to try everything on in one go, with an iPhone and a TV, without touching their own server. It is a Debian 12 virtual machine. WordPerch is put on it by its own installer from a release's bundle, and it has a Podman of its own for the AI programs.

```bash
tools/dev/sitting-machine --folder FOLDER up --bundle wordperch-VERSION-BUILD-linux-x86_64.tar
tools/dev/sitting-machine --folder FOLDER status
tools/dev/sitting-machine --folder FOLDER down
```

`up` takes about a minute. It needs KVM, Nix, a systemd user session and Debian's cloud image, which it downloads unless `--image` names it. `down` deletes the machine and the folder.

## Where to run it

On a computer with KVM, Nix and room, such as the workstation with a folder on its large disk. The build machines without Nix can't make it. The defaults are 12 GB of memory, 6 processors and a disk that can grow to 60 GB. A new machine takes 2 GB of disk. A conversation with an AI program may use 2 GiB of memory, so three at once fit.

systemd runs the machine for the person who started it. It keeps running after the terminal is closed, and after they log out if `loginctl enable-linger` is on for them. The computer must not go to sleep. After a restart of the computer nothing starts by itself: `start` brings the machine back with everything in it, and `stop` turns it off and keeps it.

## What is where

| What | Where |
| --- | --- |
| The disk, the key for ssh and the machine's settings | The folder, readable only by you |
| The sign-ins | `private/sign-in.json` in the folder: the address on this computer, the https address once there is one (`phone`), and each account's name and password. Never copy it into Git, a message or an issue |
| The server on this computer | `http://127.0.0.1:18840/reader/`, or the port given with `--port` |
| WordPerch in the machine | `/home/ada/.local/share/wordperch` |
| The administrator's own sign-in there | `/home/ada/sitting-session`, a cookie file for `curl`. `approve` uses it |
| Outside the folder | Two units that systemd forgets when they stop, and nothing else |

`run -- COMMAND` runs something in the machine as `ada`, and `copy SOURCE TARGET` puts a file or folder below `/home/ada`. `up --setting WORDPERCH_NAME=VALUE` adds a line to the server's settings.

The machine reaches the internet. A firewall in it stops connections to other computers at home, to this computer and to a tailnet, so nothing on it can reach the owner's own server. UDP to the home network stays open, because a phone on the same Wi-Fi finds the short way to the server through it.

## Connecting the iPhone and the TV

Phones need https. `connect` turns on the installer's own [secure address](../v2.0/platform/server-address.md) for "Just my devices". Nothing joins the owner's tailnet before they agree in their browser. The command waits for them.

1. Run `connect`. It shows a link.
2. The owner opens the link in a browser where they are signed in to Tailscale, and taps **Connect**. The new device is named `shelf-` and six letters.
3. A second link comes only if the tailnet has no HTTPS certificates or MagicDNS yet. The owner turns them on there.
4. `connect` ends with the address, `https://shelf-xxxxxx.THEIR-TAILNET.ts.net/reader/`, and keeps it in the private file.
5. On the iPhone and the TV, Tailscale has to be on and signed in to the same account.
6. On the iPhone, open the address and sign in as the administrator. On the TV, enter the address, then approve the code it shows on the iPhone.
7. For **Your server** on the iPhone, ask for approval from another device there, then run `approve`. The machine is that other device.

Agreeing also accepts the terms of Let's Encrypt, which makes the certificate.

**The app remembers one server.** Connecting the owner's WordPerch app to this one signs it out of their own server on that device, and they have to sign in there again afterwards. To leave the app alone, use Safari on the iPhone and WordPerch Preview on the TV.

Only port 443 of that name answers, and only for devices in the tailnet. No port is opened on the router or on this computer's network.

## What stays behind in Tailscale

`disconnect`, and `down` by itself, sign the server out of the tailnet. After that:

- **The device stays in the owner's list**, as expired. They remove it at [login.tailscale.com/admin/machines](https://login.tailscale.com/admin/machines): the menu beside `shelf-xxxxxx`, then **Remove**.
- **HTTPS certificates and MagicDNS stay on** if the second link turned them on. They are on the [DNS page](https://login.tailscale.com/admin/dns). Leave them on if another server uses them.
- **The name stays in the public certificate logs** for good, with the name of the tailnet. Nobody can remove it. It leads nowhere.

`down` refuses while the machine is off and still signed in, because it couldn't sign out. `start` it first. `down --leave-signed-in` deletes it anyway, and then the owner has to remove a device that still counts as signed in.

## The rehearsal

```bash
python3 tests/integration/sitting_machine.py --bundle BUNDLE [--image IMAGE]
```

It does all of this in under three minutes in a network that leads nowhere. `programs/address/rehearsal` stands for Tailscale's service, its relay and Let's Encrypt, and joins a phone and a TV. The machine, the server and the address program are the real ones from the bundle, unchanged. Only the machine's hosts file and the list of trusted certificates are different. The rehearsal checks that

- a stand-in AI program is installed in the machine's Podman and answers from its sandbox
- nothing joins before the owner's tap, and both links are shown in turn
- the phone and the TV load the reader at the https name, the owner signs in, lets the TV in and opens administration, and the TV's long request survives
- after a power cut the address and the AI program with its sign-in are back without a tap
- signing out ends the address, and `down` leaves no unit, process, port or file.

It doesn't show what a real iPhone or TV does, how the way through a home's router behaves, or that a provider's own program works. A real account was tried once, on [December 25, 2026](../v2.0/platform/server-address.md#checking-and-updating-it), with a browser and no phone.
