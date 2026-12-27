# Settings

Phones have one short Settings page ([#318](https://github.com/StevenBuglione/wordperch/issues/318)). Tablets and wide browser windows have the same rows, with the list on one side and the page on the other. TV has its own pages. This page says where each thing is on a phone, and **Your server** has the same pages at every size.

Tapping your picture at the top of a page opens it. A red dot on the picture means the Inbox has something new, or that an AI request needs you. The Inbox count comes from the last time the app read it, and the AI count from the activity feed already open, so the dot adds no requests of its own.

An admin sees twelve rows. Everyone else sees eleven, without Your server. AI activity shows only for someone who can ask, and Helpers only while the phone is online and the server has helpers.

Every page keeps the grey surface of the sheet it was opened from, Your server included. A page you go into has back at the left. A sheet has close at the right.

| Row | What it holds |
| --- | --- |
| Account | Profile, sign-in, password, passkeys, [App lock](app-lock.md), **Your data**, sign out. **Advanced** has the reader's own automations and scripts. |
| Inbox | New books, guides, replies and sign-in notices, with the number not read yet. |
| Reading activity | Time read, streaks, finished books and goals. |
| AI activity | AI work that needs you, is running, is waiting or ended in the last week. Stop a request, open its chat or fix what stopped it. **Requests and costs** and AI accounts are linked at the end. |
| Helpers | The reader's own helpers: what each one does, when it does it next, and helpers to try. |
| Theme & text | App theme, text size, font, the reader's own fonts, language, and switches for what the device can't tell us. |
| AI & voice | AI accounts, one model, live voice and its voice, what AI has read, other AI apps. **Look for books I add** shows only to someone who can add books, on a server with a place to look them up, and is off until they agree. Setting up voice shows only while there is no voice agent, and speaking a question only when this phone can’t do it. Listen’s own controls set its voice and speed. The model here is for recaps, quizzes, X-Ray and word help; a new chat starts with the model last chosen in a chat. |
| Devices | Phones, browsers and TVs signed in to this account. [Those unused for 90 days](devices.md#devices-not-used-lately) are folded away. |
| Notifications | On or off for each kind of news, a daily reminder and alerts on this phone. |
| Library & downloads | The server's address, connected libraries, saved books, reading apps. **Plugin access** shows once the admin allows a plugin. |
| Your server | Admins only. See below. |
| I run this server | Only while the server has no admin account. Opens the page that takes a server code. Once somebody is the admin it moves to the end of Help. |
| Help | Contact the admin, the version, licenses. |

Spacing, margins and alignment are in the book's **Aa** menu only.

## Who sees Your server

The row shows when this phone has administration open, or when the account signed in is the server's admin. It stays after administration closes, and Face ID opens it again. `ServerStanding` in `settings_map.dart` decides, from the administration session and from `GET me/admin`. **I run this server** grants nothing. It leads to the same code page as before.

After the code, the phone asks **Make Sam the admin of this server?** One tap links the account signed in on the phone, even when you can’t give its password. A reader from before WordPerch accounts [makes one first](devices.md#becoming-the-admin-with-a-new-account). A phone without Face ID or a fingerprint, on an account without a WordPerch password, can't keep the access. It says so, stays open until the owner's sign-in ends, and takes a new code after that. [Signed-in devices and administration](devices.md#opening-your-server) has the rules.

## Your server

The first line says **Everything's running**, or a card names each problem the server found, with the fix and **Not now**. **Not now** puts a card away for three days; until then the page says **1 thing set aside**, which opens it again. What setup left comes next, with **I'm done**. Below it are People, Libraries, Plugins, [Special days](home-rows.md#special-days), Backups, Updates, the server's name and Advanced. **Updates** is about WordPerch on the server; plugins have their own **Plugin updates** page, inside Plugins.

No page here has a refresh button on a phone. A page looks again when it opens, when you return to it, when the app comes back and every 30 seconds while it's shown. Pulling down does the same. `FreshScope` in `settings/fresh.dart` runs it, and a part of a page takes part through `KeepsFresh`.

**Backups** also has **Copies elsewhere**: [encrypted copies in S3 storage](backup-storage.md#on-the-phone).

| Before | On a phone now |
| --- | --- |
| Readers and devices | **People**. Each person has a switch for AI. |
| Home → your own dates | **Special days**, with one switch for holidays |
| Feedback | **People → Messages from readers** |
| Server settings → Readers can lend books | **Libraries** |
| Jobs → Back up now | **Backups**, which also restores and deletes them |
| Plugins → Install plugin, registries, developer switch | **Advanced → Custom plugins**. Once allowed, a custom plugin is listed under Plugins |
| AI programs: install, update, go back, turn off | **Plugins**, on the AI's own page and under Plugin updates |
| Sign-in, group permissions | **Advanced → Company sign-in and groups** |
| AI and X-Ray | **Advanced → AI programs and services** |
| AI and X-Ray → preparation jobs | Gone. The app no longer starts such jobs and the server no longer runs them, so the page was always empty. The server still answers the operations for these jobs, because an older app that shows the page calls them |
| Jobs | **Advanced → Activity** |
| API keys | **Advanced → API keys** |
| Server settings, system health, owner recovery | **Advanced → Server details** |

## What left Settings

These are gone from the phone. A saved value stays saved and still applies. What belonged to **Your server** is gone at every size.

- The Home row switches, arranging tabs and the way a book opens. If any of them differ from the usual, Theme & text shows **Use the usual layout**.
- A model for each feature, favorite models and their ranking. If a feature has its own model, AI & voice offers to use one model for everything.
- Freezing Home, pinning a row, turning off a single theme and tomorrow's preview. If any of them is saved, Advanced shows **Go back to the usual Home**.
- The size of the [offline store](offline.md#on-the-server). The API still has it.
- Quiet hours. The phone's own settings decide. A saved choice other than 10 PM to 7 AM shows a switch that turns it off.
- Reading speed for time estimates.
- Listen's voice sample and speed. Listen has both.

Old links such as `#/settings/privacy` and `#/admin/home` open the page that has the setting now.

## Adding a setting or an admin task

[settings_map.dart](../../../apps/flutter/lib/domain/settings_map.dart) lists the rows, every phone setting and the old links. [owner_place.dart](../../../apps/flutter/lib/domain/owner_place.dart) lists the admin pages and which requests each admin task makes. `test/phone_settings_test.dart` fails when:

- the menu isn't twelve rows for an admin and eleven for everyone else, or has a row that the table above doesn't;
- a setting is missing, or is on two pages;
- a page under `lib/reader/admin` makes an admin request that no phone task lists, or a task's page can't make its request;
- a technical word such as "registry" or "webhook" appears outside Advanced.

Pages that other work fills in are named in two small files: [slots.dart](../../../apps/flutter/lib/reader/slots.dart) for readers and [admin/slots.dart](../../../apps/flutter/lib/reader/admin/slots.dart) for admins. They are separate because the web loads the admin code only when it's opened.
