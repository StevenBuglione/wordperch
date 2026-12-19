# Archived design experiments

This is a record of interactions from the synthetic Flutter Playground. New designs belong in [Studio](../../README.md). Do not add a second version of a reader screen here. Neither Studio nor the shipping reader can import this directory.

The old Playground remains runnable as a standalone Flutter target for comparisons with prototype-only behavior. From apps/flutter use `flutter run -d chrome --target=lib/experiments/playground.dart --no-web-resources-cdn`. The previous route identifiers are recorded in [the historical inventory](../../../../tests/fixtures/flutter/routes.json). The experiments use a separate session, scripted responses, sample media and simulated private handoffs. They have no release status. Run `flutter test --no-pub tool/playground_semantics_test.dart` to inspect the archived tap labels.

## Notebook reference

The experiments contain 40 Notebook and 55 Ask stops. They preserve richer document concepts for later product decisions.

| Task | Manual route |
| --- | --- |
| Write | Start a new Inbox page, enter a title and text, use Format for cross-paragraph selection, then Insert to add a passage, a link and a table. Open the outline to jump or reorder. |
| Edit together | Use Ask in the editor toolbar. Try a section, a question and a link. Review each change while typing in the document. Interrupt or apply selected changes. Undo last edit removes unchanged suggestions. The voice surface accepts simulated instructions and typed dictation only. |
| Organize | Search for “hour after the bell”. Save a search, combine topic and book filters, select several pages, tag them or put them in a collection. Collections share the originals. |
| Research | Use the research view to compare sources, switch to a timeline or an idea map, annotate and edit connections. In Ask, save a study guide with its comparison and reopen the thread from page options. |
| Remember | In page options make a card. Review, reveal, inspect the source and rate it. The TV uses a separate sample deck. Private stops move to a simulated phone. |
