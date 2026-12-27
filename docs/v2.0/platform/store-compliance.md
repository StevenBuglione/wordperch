# App store compliance for plugins

**Decision record for [#105](https://github.com/StevenBuglione/wordperch/issues/105). December 14, 2026.**

WordPerch has to stay publishable on the App Store and Google Play while its server accepts plugins. It does that the
way Nextcloud, Plex, Jellyfin and Home Assistant do: the phone, tablet and TV apps are clients of the reader's own
server. Plugins run on that server. The apps draw what a plugin sends as data with their own reviewed components, and
send the reader's taps back to the server. This record states the rules, how the code meets each one today, and the checklist every new extension point has to
pass.

## Store builds

| Build | Store | Made from |
|---|---|---|
| Android phone, tablet and TV | Google Play | `apps/flutter` with the Android host in `apps/flutter/android` |
| iPhone and iPad | App Store | `apps/flutter` with the iOS host in `apps/flutter/ios` |

The web reader (`apps/flutter/web_reader`, served by the reader's server at `/reader/`) is not a store build. It has all
of **Your server**, where plugins, registries and the developer plugins setting live. Only an admin sees that. An app that
isn't a store build has the same pages, and [a new server](household-setup.md) can be set up from either.

## The store build

A build for a store is made with `--dart-define=WORDPERCH_STORE_BUILD=true`. That is the only setting, read by one constant (`storeBuild` in [`store_build.dart`](../../../apps/flutter/lib/domain/store_build.dart)). In such a build:

- Plugins lists what is installed, and an admin can still turn one off or remove it;
- there is no list of plugins to install, no Get, Update, Go back, Allow or upload, and no developer switch. No page offers a registry, for plugins or for AI programs, and Settings → AI & voice offers no AI to install;
- **Open in browser** opens the Plugins page of the owner's own server. It names no plugin and no price;
- the app's connection to the server refuses every request in [`store_rules.dart`](../../../apps/flutter/lib/data/store_rules.dart) before sending anything. The list covers installing, updating, approving, registries and the developer switch.

These rules are about plugins and AI programs. An admin can still [update the server itself](server-manager.md#from-the-app) from a store build, and go back: the app only asks the owner's own server to change its version, and nothing on the device changes. `store_build_test.dart` allows the words Update and Go back on those two questions and nowhere else.

Every other build, such as one the owner installs on their own phone, has all of it. `WORDPERCH_STORE_BUILD=true tools/dev/flutter-native android` (or `iphone`) passes the setting. Nothing sets it by default, because no store build has been made. **Whoever makes one must set it.**

## The rules

| # | Rule | How the code meets it | Store guideline |
|---|---|---|---|
| 1 | **Plugins run only on the server.** No plugin code, Wasm, JavaScript or native library is downloaded to or run on a device. | Plugins load into the server's WebAssembly host (`crates/plugins`). No store build depends on `plugins/*`, `crates/*`, a Wasm runtime, a JavaScript engine or a web view. | Apple 2.5.2; Google Play Device and Network Abuse |
| 2 | **Plugin UI is data.** A plugin describes UI with the closed catalog of [Plugin UI as data](plugin-ui.md), and the apps render it with their own widgets. No web views, no markup, no expressions. | A view node (`apps/flutter/lib/reader/plugins/node.dart`) holds only text, numbers, switches, lists and https links that open in the browser. A part the app doesn't know is skipped. | Apple 2.5.2 and 4.7; Google Play Device and Network Abuse |
| 3 | **Actions are requests to the reader's server.** A button, switch or choice posts to `/api/v2/plugin-views/…/actions`; the plugin runs there and answers with data. | [Plugin UI as data, Actions](plugin-ui.md#actions). | Apple 2.5.2 |
| 4 | **No plugin store in the store apps.** The apps never browse, rank, recommend, price or install plugins. Registries, installs and the owner's approval of each version's permissions happen in the browser, or in an app the owner installed without a store ([marketplace](plugin-marketplace.md), #316). | [The store build](#the-store-build) leaves them out, and `store_build_test.dart` proves it. Admin is offered only to the server's owner. A reader's own list, in Settings → Library & downloads, has only registry plugins the owner already installed, to turn on or off for themselves. | Apple 3.2.2(i) and 4.7.4 |
| 5 | **Nothing is sold in the apps.** WordPerch sells nothing. AI accounts (#101) are the reader's own, created and paid for on the provider's site; the apps sign in to them or hold a key, and the server keeps the secrets ([credential vault](credential-vault.md)). Plugins can't take payments or unlock app features. | No purchase, plan or checkout surface exists in `apps/flutter/lib`. Links to providers go to sign-in, key or usage settings, never to pricing, plans or checkout. | Apple 3.1.1 and 3.1.3; Google Play Payments |
| 6 | **Your own content.** Listings and onboarding describe connecting to your own server and library. WordPerch supplies no books and promotes no source of them. | Setup asks for the address of the reader's own server. | Apple 5.2; Google Play Intellectual Property |
| 7 | **The owner answers for what they install.** Plugins come from WordPerch, or from anyone else once the owner turns on [developer plugins](wasm-runtime.md#developer-plugins) in the browser or in an app without a store. The store apps don't show that switch. Readers see each contribution under its plugin's name. | `PluginViewOut.pluginName` heads every card and sheet. | Apple 4.7 |

### How firm each guideline is

| Guideline | Firm | Room to interpret | Our position |
|---|---|---|---|
| Apple 2.5.2, Google Play dynamic code | No downloaded code that adds or changes features. Google names dex, JAR and `.so` files. | Whether server-sent UI "changes features". | The catalog's parts ship in the reviewed app. A plugin can only arrange them and fill in their text. Nothing on the device evaluates logic from the server. |
| Apple 4.7 (plug-ins, chatbots) | The developer answers for software offered in the app; 4.7.2 to 4.7.4 add consent, native API and index duties. | Whether JSON that isn't executed is "software" at all. The rule is written for HTML5 and JavaScript mini apps. | No plugin software is offered in the app. If review disagrees, the reader's Plugins page is already the per-reader index and consent switch 4.7 asks for. |
| Apple 3.2.2(i) | No App-Store-like interface for third-party plug-ins. | An installed-plugins list is not a store. | Store apps show installed plugins only, with no browse, rank or install. |
| Apple 3.1.1, 3.1.3; Google Play Payments | Unlocks need in-app purchase; no steering to outside payment. | Whether a provider subscription the developer doesn't sell is an "unlock". | WordPerch unlocks nothing and sells nothing. Provider links stay on sign-in, key and usage settings. |
| Apple 5.2; Google Play IP | No content the developer has no rights to. | Covers fetched from metadata sources. | The reader brings the library. Cover and metadata suggestions are picked by the owner. |

### What the store apps may show about plugins

- **May:** each installed plugin's contributions in Settings → Library & downloads, a book's
  Details and the reader's More menu; the reader's own list of plugins there with each plugin's name, publisher,
  description, permissions and an on or off switch; a plugin's name on its cards.
- **May not:** a catalog of plugins that aren't installed, an install or update button, prices, ratings,
  recommendations, links to a registry or a plugin's sales page, or any web view of plugin content. The one link is to the
  owner's own server in the browser.
- **Developer plugins:** a plugin the owner uploaded directly serves every reader, once the owner allows plugins
  WordPerch hasn't reviewed. Its contributions show under its name, like any other. It does not appear in the reader's
  Plugins list, which holds registry plugins only.

## Alternatives considered

| Option | Why not |
|---|---|
| Plugins as web views in the apps | Downloaded code (2.5.2, Device and Network Abuse), 4.7's duties for every plugin, and a second security boundary. |
| A plugin store in the apps | 3.2.2(i), and it would make WordPerch answer for third-party plugins it doesn't host. |
| Store apps without plugin UI | Readers on phones and TVs would lose what plugins add. Data-only UI keeps it at no store cost. |
| Selling AI access in the apps | In-app purchase for a service WordPerch doesn't run; readers already hold their own accounts. |

### Microphone and voice

Talk sends the reader's voice, questions and the passage on screen to the [voice agent](voice-agents.md) they picked. The apps:

- ask for the microphone on the first Speak, never before, and show when it is on;
- name the agent and where the audio goes before a talk opens, and ask the reader to agree when it is the owner's
  service or a plugin;
- keep no audio.

Store privacy answers must say that audio leaves the device when the reader uses Talk. The recipient is the reader's own server, which passes it
to that agent.

## The check

[`store_build_test.dart`](../../../apps/flutter/test/store_build_test.dart) checks a store build in three ways:

- It opens every phone page in `test/support/phone_pages.dart`, shared out over the three files `test/store_pages_*_test.dart`, and every administration page at tablet size, unfolds what is folded, and fails if a page offers to browse, install, update or add a registry. A new page has to join that list, or `page_tops_test.dart` fails.
- Every admin request about plugins or AI programs must be marked as allowed or left out, and the ones left out are never sent. A new request fails the test until someone decides.
- Only the files it names may ask for something a store build leaves out.

Run it with and without the setting. Nothing checks a finished store package yet. Before a store submission, check that a store build:

- doesn't depend on a plugin, the plugin host or the server's crates;
- declares no Wasm runtime, JavaScript engine, web view, script host or compiler;
- contains no code that loads libraries, opens a web view, imports the plugin API or installs packages;
- links no provider's pricing, plans, billing or checkout page;
- renders no plugin part outside the approved catalog, and no part with a field that carries code or markup.

Adding a part to the catalog brings the change to this record.

## Checklist for a new extension point

Every new extension point ([Extension points](extension-points.md#how-to-add-an-extension-point)) answers these before
it ships, and the release review checks them again:

1. Does its code run only on the server?
2. Does anything it sends to a device stay within the view catalog, or another inert data type with the same review?
3. Does it add a way to buy, unlock or steer to payment in the apps? It must not.
4. Does it make the store apps list or offer plugins that aren't installed? It must not.
5. Can the reader see which plugin a contribution comes from, and turn a registry plugin off for themselves?
6. Is any new part added to this record?

## Not in this decision

- Store listing text and screenshots: they follow these rules when the store builds are submitted.
- The Wasm host (#94) changes nothing here: it runs on the server.
- Listing plugins the owner uploaded in a reader's Plugins page with a label of their own.
