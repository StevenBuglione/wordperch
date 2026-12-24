# Plugin UI as data

**Decision record for [#107](https://github.com/StevenBuglione/wordperch/issues/107). December 14, 2026.**

A plugin can add a little UI to WordPerch: a settings page, a card on a book's Details, or an entry in the reader's More
menu. It sends that UI as **data**: a tree of parts from a small, closed catalog. The Flutter app draws the
tree with its own widgets and WordPerch's design tokens on the web, Android phones, tablets and TVs, and iPhone and iPad. Every
button, switch and choice sends its action to the plugin **on the server**. No plugin code, script or web page ever
reaches a device.

## Decision

| Question | Answer |
|---|---|
| What can a plugin show? | Parts from the catalog in [`tools/plugin-kit/view.schema.json`](../../../tools/plugin-kit/view.schema.json): `section`, `text`, `row`, `chips`, `link`, `progress`, `button`, `action`, `toggle` and `choice`. Never code, HTML or a web view. |
| How does it react? | Each view declares its actions (`view.actions` in the manifest). An `action`, `toggle` or `choice` names one. When the reader uses it, the app posts to `POST /api/v2/plugin-views/{plugin}/{view}/actions`, the server calls the plugin's `act` (the `views` interface in `plugins/wit/plugin.wit`) and returns the view's new tree. |
| Where does it appear? | `settings`: Settings → Library and server → Plugin settings, one page for each view. `book-detail`: a card on a book's Details (under the chapters on a TV). `reader`: an entry in the reader's More menu that opens a sheet (a panel on a TV). `home`: a row on the TV's Home. |
| Who sees it? | Readers, unless the view's access is `owner`. A view only appears once the owner has approved the plugin and, for registry plugins, the reader has turned it on (#95). |
| What does it learn? | The caller: the person's reader ID and whether they have administration open. An admin is the same person with it open or closed. With only the server computer's code there is no person, and the caller is `owner`. Also the book id and, in the reader, the open chapter's href. The book's title only with `library:read`. Nothing about other readers. |
| How is it kept honest? | `ViewNode::problems` in `wordperch_plugins::view` is the one rule book, and the plugin SDK runs the same rules. The host checks view and action ids at install. The server checks **every** tree, on render and after each action, and drops or refuses one with any problem. The kit's `view.schema.json` states the same rules for plugin authors and agents. |
| Accessibility | Every part is read by VoiceOver and TalkBack: its `accessibilityLabel` when the plugin gives one, otherwise its visible words. Switches expose their state. |
| Older apps | A part an app doesn't know is skipped. New parts are new types, not new fields on old ones. |

### Why data, not code

Apple's App Review Guideline 2.5.2 and Google Play's policy on executable code both refuse apps that download and run
code that changes their features. A tree of fixed parts, drawn by code that ships in the app, changes nothing the app
can do: every part is one the store already reviewed. An action is a request to the reader's own server, the same as
any other WordPerch request. That keeps plugins usable on the iPhone, iPad and Android TV builds without a separate
review for each plugin. The wider rules and checklist are in [App store compliance](store-compliance.md) (#105).

### Alternatives considered

| Option | Why not |
|---|---|
| Web views with plugin HTML | Downloaded code in the store builds; plugin styling that fights the reader's theme, type size and TV focus; a second security boundary to audit. |
| Server-rendered HTML fragments | The same store and theming problems without the script, plus an HTML sanitizer to maintain on every platform. |
| A general UI language (OpenUI, Adaptive Cards) | More parts than WordPerch needs, each to draw well at couch distance and on a phone; layout control that lets a plugin look unlike WordPerch. The closed catalog can grow a part at a time with a plugin API minor. |
| Plugin-owned screens | A plugin could rebuild the reader around itself. Whole screens stay with the app. |

## Limits

| Limit | Value |
|---|---|
| Parts in one tree | 200 |
| Section nesting | 3 levels |
| Children in a section | 50 |
| Text, a footnote, a switch's description | 2,000 characters |
| A label, a row's value, an accessibility label | 120 characters |
| A choice | 2 to 12 options, distinct values of up to 200 characters, `selected` one of them |
| Chips | 20 |
| Links | `https` only, up to 2,000 characters. Not shown on a TV. |
| View and action ids | `[a-z0-9-]{1,40}`, up to 50 actions a view, no two views of a plugin with one id |
| An action's request | 16 KiB, a choice's value up to 200 characters, an href up to 512 |
| Time | The plugin call's usual timeout; past it the app gets `plugin_timeout` and shows the earlier state. |

## Actions

```
POST /api/v2/plugin-views/{plugin}/{view}/actions
{"slot":"settings","action":"summaries","on":true}
{"slot":"reader","action":"review","book":"…","href":"chapter-7.xhtml"}
```

| Answer | When |
|---|---|
| 200 with the view's new tree | The plugin answered with a tree within the limits. |
| 204 | The plugin answered with nothing: the view is gone. |
| 403 `owner_required` | An owner-only view, asked by a reader. A request without the app's origin is refused too. |
| 404 `plugin_view_not_found` | No such view in that slot, or the plugin is off for this reader. |
| 422 `invalid_view_action` / `undeclared_view_action` | A malformed request, or an action the view never declared. |
| 502 `plugin_failed` / 504 `plugin_timeout` | The plugin threw, answered with a tree that breaks the rules, or took too long. |

The apps show a switch's or choice's new state at once and put it back, with a notice, if the action fails.

## Proof

| Check | Where |
|---|---|
| The sample assistant has all three kinds of view, and each reader's choices stay theirs | `plugins/samples/hello-assistant/src/views.rs` |
| The samples load in the host and act | `crates/plugins/tests/samples.rs` |
| Every tree reads, writes and is judged as `tests/fixtures/plugins/views.json` says | the tests in `crates/plugins/src/view.rs` |
| Actions round-trip per reader; undeclared actions, rule-breaking trees, owner-only views, wrong slots and missing origins are refused; the reader slot gets the chapter but not the title | "a plugin's views keep to the catalog" in `crates/conformance/src/suite/plugins.rs`, with the `plugins/fixtures/view-lab` fixture |
| The schema names the API's parts, fields and limits | `crates/plugins/tests/kit_schema.rs` |
| Unknown parts are skipped; actions post the right body; what is read aloud | `apps/flutter/test/reader_plugin_views_test.dart` |

## Not in this decision

- Text fields and forms. A plugin that needs typed input uses its manifest settings, which the owner fills in.
- Plugin rows on Home outside the TV, actions on a text selection, whole screens, charts and media.
- Pushing a new tree to an open view. A view changes when the reader acts or opens it again.
