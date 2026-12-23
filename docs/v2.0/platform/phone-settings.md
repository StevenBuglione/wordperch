# Settings on a phone

Phones have one short Settings page ([#318](https://github.com/StevenBuglione/wordperch/issues/318)). Tablets, the web and TV keep their earlier pages until they get their own review, so instructions elsewhere in these documents that name those pages still hold there. This page says where each thing is on a phone.

An admin sees eight rows. Everyone else sees seven, without Your server.

| Row | What it holds |
| --- | --- |
| Account | Profile, sign-in, passkeys, [App lock](app-lock.md), **Your data**, sign out. **Advanced** has the reader's own automations and scripts. |
| Theme & text | App theme, text size, font, the reader's own fonts, Focus theme, language, and switches for what the device can't tell us. |
| AI & voice | AI accounts, one model, live voice and its voice, what AI has read, other AI apps. Setting up voice shows only while there is no voice agent, and speaking a question only when this phone can’t do it. Listen’s own controls set its voice and speed. |
| Devices | Phones, browsers and TVs signed in to this account. |
| Notifications | On or off for each kind of news, a daily reminder and alerts on this phone. |
| Library & downloads | The server's address, connected libraries, saved books, reading apps. **Plugin access** shows once the admin allows a plugin. |
| Your server | Admins only. See below. |
| Help | Contact the admin, the version, licenses. |

Spacing, margins and alignment are in the book's **Aa** menu only.

## Your server

The first line says **Everything's running**, or a card names each problem the server found, with the fix and **Not now**. **Not now** puts a card away for three days; until then the page says **1 thing set aside**, which opens it again. What setup left comes next, with **I'm done**. Below it are People, Libraries, Plugins, Backups, Updates, the server's name and Advanced. **Updates** is about WordPerch on the server; plugins have their own **Plugin updates** page, inside Plugins.

**Backups** also has **Copies elsewhere**: [encrypted copies in S3 storage](backup-storage.md#on-the-phone).

| Before | On a phone now |
| --- | --- |
| Readers and devices | **People**. Each person has a switch for AI. |
| Feedback | **People → Messages from readers** |
| Server settings → Readers can lend books | **Libraries** |
| Jobs → Back up now | **Backups**, which also restores and deletes them |
| Plugins → Install plugin, registries, developer switch | **Advanced → Custom plugins**. Once allowed, a custom plugin is listed under Plugins |
| AI programs: install, update, go back, turn off | **Plugins**, on the AI's own page and under Plugin updates |
| Sign-in, group permissions | **Advanced → Company sign-in and groups** |
| AI and X-Ray | **Advanced → AI programs and services** |
| AI and X-Ray → preparation jobs | **Advanced → Automatic tasks** |
| Jobs | **Advanced → Activity** |
| API keys | **Advanced → API keys** |
| Server settings, system health, owner recovery | **Advanced → Server details** |

## What left the phone

These are gone from the phone. A saved value stays saved and still applies, because the other displays share it.

- The Home row switches, arranging tabs and the way a book opens. If any of them differ from the usual, Theme & text shows **Use the usual layout**.
- A model for each feature, favorite models and their ranking. If a feature has its own model, AI & voice offers to use one model for everything.
- Home themes and dates. If Home is frozen or a theme is pinned, Advanced shows **Go back to the usual Home**.
- The size of the offline store.
- Quiet hours. The phone's own settings decide. A saved choice other than 10 PM to 7 AM shows a switch that turns it off.
- Reading speed for time estimates.
- Listen's voice sample and speed. Listen has both.

Old links such as `#/settings/privacy` and `#/admin/home` open the page that has the setting now.

## Adding a setting or an admin task

[settings_map.dart](../../../apps/flutter/lib/domain/settings_map.dart) lists the rows, every phone setting and the old links. [owner_place.dart](../../../apps/flutter/lib/domain/owner_place.dart) lists the admin pages and which requests each admin task makes. `test/phone_settings_test.dart` fails when:

- the menu isn't eight rows for an admin and seven for everyone else;
- a setting is missing, or is on two pages;
- a page under `lib/reader/admin` makes an admin request that no phone task lists, or a task's page can't make its request;
- a technical word such as "registry" or "webhook" appears outside Advanced.

Pages that other work fills in are named in two small files: [slots.dart](../../../apps/flutter/lib/reader/slots.dart) for readers and [admin/slots.dart](../../../apps/flutter/lib/reader/admin/slots.dart) for admins. They are separate because the web loads the admin code only when it's opened.
