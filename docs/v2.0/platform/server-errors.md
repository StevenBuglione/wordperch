# Problems WordPerch can name

The command, the server's admin pages and this page take their problems from one list, [`code.rs`](../../../crates/manager-api/src/code.rs). This page is made from it. After changing the list, run the `wordperch-manager-cli` tests with `UPDATE_PUBLIC_API=1`.

`wordperch doctor` finds the ones an installed server can have, and [the server manager](server-manager.md#answers-for-people-and-programs) explains the answers. A command may give a more exact message or fix than the one here.

| Code | Likely cause | What fixes it | Safe to try again | Needs a person | Exit status |
| --- | --- | --- | --- | --- | --- |
| `bad_arguments` | The command line has a mistake. | `wordperch --help` | No | No | 2 |
| `bundle_missing` | There is no bundle at that path, or it can't be read. |  | No | No | 3 |
| `bundle_damaged` | The file isn't a whole WordPerch bundle. A download may have stopped early, or something changed it. Get it again. |  | No | No | 3 |
| `bundle_unsigned` | Nobody has signed this bundle. It is a local build, or someone removed the signature. Add --unsigned only if you built it or trust where it came from. |  | No | Yes | 3 |
| `bundle_signature_unknown` | The signature doesn't match the bundle, or it was made with a key this installation doesn't trust. |  | No | Yes | 3 |
| `bundle_for_another_computer` | The bundle was built for another system or processor. Get the one for this computer. |  | No | No | 3 |
| `bundle_too_new` | The bundle uses a format this manager doesn't know. Use the manager that comes inside the bundle. |  | No | No | 3 |
| `bundle_older` | The bundle is older than the version installed. An update only goes forward. | `wordperch rollback` | No | No | 3 |
| `bundle_cant_open_data` | Your data was last used by a version whose database this bundle can't open. |  | No | No | 3 |
| `version_blocked` | WordPerch's signed list of releases says not to use this version. Take a newer one. | `wordperch updates` | No | No | 3 |
| `release_missing` | The list of releases names no such version for this computer. Without --version, the newest one is used. |  | No | No | 3 |
| `release_list_refused` | The list isn't signed with a key this installation trusts, it was changed, or an older one was sent again. Nothing was installed. |  | Yes | Yes | 3 |
| `releases_unreachable` | The page with the releases didn't answer, or the download stopped or doesn't match the signed list. Nothing was changed. |  | Yes | No | 4 |
| `key_unreadable` | The key file isn't a cosign public key (ECDSA P-256). |  | No | No | 3 |
| `not_installed` | WordPerch isn't installed in this folder. | `wordperch install --file <bundle>` | No | No | 4 |
| `other_version_installed` | Another version is installed here already. Installing never replaces one. | `wordperch update --file <bundle>` | No | No | 4 |
| `nothing_to_go_back_to` | There is no earlier version to return to. One is kept after each update. |  | No | No | 4 |
| `no_user_services` | systemd isn't running services for this user. Sign in to the computer directly or over SSH instead of using su or sudo. | `systemctl --user status` | Yes | Yes | 4 |
| `port_in_use` | Another program is using WordPerch's port. | `wordperch install --file <bundle> --port <another port>` | Yes | No | 4 |
| `disk_space` | There isn't enough free space for the new version and a backup of your data. |  | Yes | Yes | 4 |
| `folder_refused` | The folder isn't one WordPerch may use: it must belong to you, not be a link and be empty or hold a WordPerch installation. |  | No | Yes | 4 |
| `unexpected_files` | There are files the manager didn't make, so it deleted nothing. Move them away, then try again. |  | No | Yes | 4 |
| `confirmation_needed` | Deleting the books and data can't be undone, so a person has to confirm it. |  | Yes | Yes | 4 |
| `running_as_root` | WordPerch installs for one person, without administrator rights. Run it as that person, without sudo. |  | No | No | 4 |
| `busy` | WordPerch makes one change at a time. | `wordperch status` | Yes | No | 5 |
| `rehearsal_failed` | The new version didn't work on a copy of your data, so nothing was switched. Your server never stopped. |  | No | No | 6 |
| `update_went_back` | The new version didn't become ready, so the version before is running again. | `wordperch doctor` | No | No | 6 |
| `interrupted` | The computer or the update stopped before the switch, so the update was undone. The version before is running. |  | Yes | No | 6 |
| `rollback_undone` | The version before didn't become ready, so the newer one is running again. | `wordperch doctor` | No | No | 6 |
| `server_not_ready` | The server started but didn't become ready. WordPerch can look for the reason. | `wordperch doctor` | Yes | No | 7 |
| `server_down` | Neither version became ready. Your data and its backups are complete. | `wordperch doctor` | Yes | Yes | 7 |
| `update_backup_failed` | Your data couldn't be backed up, so nothing was switched. The version before is running. |  | Yes | No | 6 |
| `version_changed` | A newer version is there, or this one is gone from the place new versions come from. Look at Updates again. | `wordperch updates` | Yes | No | 4 |
| `version_set_aside` | It didn't work here before, or someone went back from it. An admin can still start it by hand. | `wordperch updates` | No | Yes | 4 |
| `updates_elsewhere` | This server can't replace itself. Update it the way it was installed. |  | No | Yes | 4 |
| `manager_unavailable` | The part of WordPerch that replaces the server didn't answer. | `wordperch doctor --fix` | Yes | No | 7 |
| `request_refused` | A server can only ask for a version by its name. It can't pass a file, an address or a command. |  | No | No | 4 |
| `source_refused` | Name a folder on this computer that holds WordPerch bundles and is apart from WordPerch's own. | `wordperch updates --from <folder>` | No | No | 4 |
| `update_failed` | The version before is running, and everyone's books and notes are safe. Open Updates to see why. WordPerch doesn't try that version again by itself. | `wordperch status` | Yes | Yes | 6 |
| `programs_dont_start` | The bundle's programs need a standard Linux loader. NixOS has one only with programs.nix-ld.enable = true in its configuration. Nothing changed. |  | No | Yes | 4 |
| `old_server_refused` | The folder must hold a household server from before the manager, and its service must run from there. Nothing changed. |  | No | Yes | 4 |
| `old_server_not_ready` | WordPerch only takes over a server that works, so that it can compare the two. Start the old server first. | `systemctl --user start wordperch-stable.service` | Yes | No | 7 |
| `takeover_undone` | The new server couldn't take its place, so the server from before is running again. Its folder and data are as they were. |  | Yes | No | 6 |
| `nothing_taken_over` | This installation didn't take the place of another server, so there is none to give back to. | `wordperch status` | No | No | 4 |
| `give_back_undone` | The server from before didn't become ready, so the new one is running again with its data. | `wordperch doctor` | Yes | No | 6 |
| `setting_refused` | Each line of settings.env is a WORDPERCH_ setting, an equals sign and its value. WordPerch sets its own folders and port. Correct the line, then start the server. | `wordperch start` | No | No | 7 |
| `change_unfinished` | An install, update or rollback stopped before its end, for example because the power went out. WordPerch can finish or undo it. | `wordperch doctor --fix` | Yes | No | 5 |
| `program_damaged` | Files of the installed version are missing or changed. Your books and data are apart from them, and installing the same bundle again keeps them. | `wordperch uninstall && tar -xf <bundle> wordperch && ./wordperch install --file <bundle>` | No | No | 4 |
| `service_missing` | The service that runs the server was removed, changed or turned off. | `wordperch doctor --fix` | Yes | No | 7 |
| `server_stopped` | Someone stopped the server, or nobody has started it yet. | `wordperch start` | Yes | No | 7 |
| `not_with_computer` | WordPerch starts when you sign in, not with the computer. An administrator has to allow more. | `sudo loginctl enable-linger "$USER"` | Yes | Yes | 4 |
| `disk_full` | When it fills up, WordPerch can't save reading places or backups. Free some space on the server. |  | Yes | Yes | 4 |
| `database_damaged` | A failing disk or a power cut can damage the database file. Returning to a backup loses what was written since, so a person has to decide. |  | No | Yes | 7 |
| `database_newer` | A newer WordPerch used this data last. Install that version, or a newer one. | `wordperch update --file <bundle>` | No | No | 7 |
| `database_unreadable` | The database file can't be opened. It and its folder must belong to the person who runs WordPerch. |  | Yes | No | 7 |
| `key_lost` | Saved sign-ins and connections are locked with this key, so WordPerch won't make a new one. Its own backups hold a copy. Without one there, put back the copy you kept. | `wordperch doctor --fix` | No | Yes | 7 |
| `key_refused` | The key must be a plain file that only its owner can read and write, and hold a WordPerch key. | `wordperch doctor --fix` | Yes | No | 7 |
| `key_wrong` | The key file belongs to another server or an older copy, so saved sign-ins and connections stay locked. Put this server's own key back. |  | No | Yes | 7 |
| `owner_missing` | Nobody owns this server yet, so nobody can sign in. The command gives a link that a person has to open. | `wordperch connect` | Yes | Yes | 4 |
| `address_not_secure` | The phone app needs an address that starts with https. WordPerch can make one with your own Tailscale account, or use one you already have, such as a reverse proxy's. | `wordperch setup` | Yes | Yes | 4 |
| `address_unknown` | The name in the server's address doesn't lead anywhere. Check its DNS record and WORDPERCH_PUBLIC_ORIGIN in settings.env. |  | Yes | Yes | 7 |
| `address_closed` | Nothing listens at the server's own address. Check that the reverse proxy is running and leads to this server's port. |  | Yes | Yes | 7 |
| `address_silent` | The server's own address didn't answer from this computer. Some routers don't let a computer reach its own public address, so try it from a phone first. If that fails too, check the router and the reverse proxy. |  | Yes | Yes | 7 |
| `address_elsewhere` | Something other than this server answers at its address. Check where the reverse proxy leads. |  | Yes | Yes | 7 |
| `certificate_refused` | Apps and browsers refuse a certificate that is out of date or made for another name. Renew or replace it in the reverse proxy. |  | Yes | Yes | 7 |
| `certificate_untrusted` | Phones and browsers refuse it unless each of them trusts that issuer. Install the issuer's certificate on every device, or use a publicly trusted one in the reverse proxy. |  | Yes | Yes | 4 |
| `address_exists` | WordPerch never replaces an address that someone set up. To use Tailscale instead, remove WORDPERCH_PUBLIC_ORIGIN from settings.env first. Phones that use the old address then have to be connected again. |  | No | Yes | 4 |
| `address_not_offered` | This version of WordPerch, or the way it was installed, comes without the part that makes a secure address. |  | No | No | 4 |
| `address_not_kept` | The server couldn't save the change in its address folder. Check that the disk has room and that the folder belongs to the person who runs WordPerch. | `wordperch doctor` | Yes | No | 4 |
| `address_maker_stopped` | The part of WordPerch that holds the secure address isn't running. The server still works on this computer. | `wordperch start` | Yes | No | 7 |
| `tailscale_unreachable` | Tailscale didn't answer. Check this computer's internet connection. WordPerch keeps trying, and the server still works on this computer. |  | Yes | No | 7 |
| `tailscale_sign_in_ends` | Tailscale asks for a new sign-in from time to time. Sign in again before that day, and nothing stops working. You can also turn off key expiry for this server on Tailscale's Machines page. | `wordperch setup` | Yes | Yes | 4 |
| `tailscale_sign_in_ended` | Tailscale wants a person to sign in again. Until then only this computer reaches the server. | `wordperch setup` | Yes | Yes | 7 |
| `tailscale_removed` | Someone removed this server from the Tailscale account. Sign in again to put it back. | `wordperch setup` | Yes | Yes | 7 |
| `certificate_limited` | Let's Encrypt gives each name only a few certificates a week, and this one has had them. WordPerch tries again later. |  | Yes | No | 4 |
| `certificate_not_made` | Let's Encrypt didn't give this server a certificate. WordPerch tries again. If it keeps failing, check that HTTPS is still on for the Tailscale account. |  | Yes | No | 4 |
| `address_not_found` | The new address doesn't lead anywhere yet. That can take a few minutes. If it lasts, check that MagicDNS is on in the Tailscale account. |  | Yes | Yes | 7 |
| `library_missing` | No library is connected, so there is nothing to read yet. A person connects one in the app. |  | Yes | Yes | 4 |
| `library_silent` | Readers can't open books they haven't downloaded. Check that the library is running. |  | Yes | Yes | 4 |
| `sandbox_not_ready` | Only the AI programs need this. They run in Podman 4.9 or newer, which an administrator installs with the computer's package manager. Everything else works without it. |  | Yes | Yes | 4 |
| `approval_waiting` | It stays off until you look at what it asks for. |  | Yes | Yes | 4 |
| `plugin_failed` | The plugin stopped working or its file is damaged. The Plugins page says why, and can update, turn off or remove it. |  | Yes | Yes | 4 |
| `backup_failed` | New notes and reading places aren't backed up yet. Open Backups to try again. | `wordperch backup now` | Yes | No | 4 |
| `backup_missing` | New notes and reading places aren't backed up. Open Backups and choose Back up now. | `wordperch backup now` | Yes | No | 4 |
| `copy_failed` | The backups on the server are fine, but the storage you chose doesn't get them. Open Backups to see why. |  | Yes | Yes | 4 |
| `copy_gone` | WordPerch sent a new one. If you didn't delete it yourself, check who else can use that storage. |  | Yes | Yes | 4 |
| `server_update` | Open Your server to see what's new and how to update. | `wordperch update --file <bundle>` | Yes | No | 4 |
| `server_check_failed` | The installed version couldn't look at its own settings and data, or is older than this check. | `journalctl --user -u wordperch.service -n 50` | Yes | No | 7 |
| `books_refused` | Name a folder that you can read and that is apart from WordPerch's own. WordPerch only reads it. | `wordperch setup --books <folder>` | No | No | 4 |
| `address_refused` | It must start with https:// and hold only a name and perhaps a port, such as https://books.example.com. | `wordperch setup --address <https address>` | No | No | 2 |
| `agent_not_connected` | An admin of that server has to approve this agent first, in the app. | `wordperch agent connect <https address>` | No | Yes | 4 |
| `agent_unanswered` | Nobody approved the agent within ten minutes, so the link stopped working. Ask for a new one when the admin is there. | `wordperch agent connect <https address>` | Yes | Yes | 4 |
| `agent_refused` | An admin turned the agent away. Talk to them before you ask again. |  | No | Yes | 4 |
| `agent_access_ended` | Its time is over, or an admin removed it. An admin has to approve the agent again. | `wordperch agent connect <https address>` | No | Yes | 4 |
| `agent_call_refused` | The server refused the request or couldn't do it. An agent can manage the server, but never opens anyone's notes, chats or books. |  | No | No | 4 |
| `entry_missing` | The server's records have no problem with that number. They are kept for a limited time. | `wordperch logs` | No | No | 2 |
| `record_unreadable` | The installation's own records are damaged or were made by a newer manager. |  | No | Yes | 1 |
| `failed` | Something on this computer refused a step WordPerch needs. |  | Yes | No | 1 |
