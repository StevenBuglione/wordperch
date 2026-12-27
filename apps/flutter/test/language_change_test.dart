import 'package:collection/collection.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/device_style.dart';

import 'support/catalog_words.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _open = {
  'Add to a collection',
  'An album',
  'Choose a model',
  'Choose a paragraph',
  'Finish a draft',
  'Forget a book',
  'Libraries',
  'Lists for a book',
  'Note history',
  'Open the sign-in page to the internet',
  'Remove a plugin',
  'Theme and text',
  'Turn off a plugin',
  'Updates, asking first',
  'Updates, going back asks first',
};

const _samples = [
  'Reader',
  'Read the books on your Kavita server',
  'Your Kavita library beside your other books',
  'It works with Kavita',
  'Add the library under Libraries once this is installed.',
  'The books, covers and reading lists on the Kavita server you connect',
  'Its books won’t open until it’s back',
  'She had drawn the coastline',
  'Jory sat down beside Mara',
  'He pushed the brass catch',
];

bool _sample(String said) => _samples.any(said.startsWith);

const _written = {'Move down', 'Move to the end', 'Delete line'};

Set<String> _shown(WidgetTester tester) {
  final all = <String>{};
  void visit(Element e) {
    if (hidden(e)) return;
    if (e.renderObject case final RenderParagraph drawn
        when e is RenderObjectElement) {
      all.add(drawn.text.toPlainText().trim());
    }
    if (e.widget case Semantics(
      :final properties,
    ) when properties.label != null) {
      all.add(properties.label!);
    }
    e.visitChildren(visit);
  }

  tester.binding.rootElement!.visitChildren(visit);
  return all;
}

Future<void> _turnSpanish(WidgetTester tester, PhoneTour tour) async {
  StyleScope.of(
    tester.element(find.byType(Text).first),
  )?.change((s) => s.setLanguage('es'));
  await tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);
  final catalog = CatalogWords.read();
  PhonePage named(String name) => phonePages.singleWhere((p) => p.name == name);

  Future<void> run(
    WidgetTester tester,
    PhonePage page,
    Future<void> Function(PhoneTour tour) check,
  ) => PhoneTour.run(
    tester,
    (tour) async {
      await page.open(tour);
      await _turnSpanish(tester, tour);
      await check(tour);
    },
    screen: const Size(402, 874),
    state: page.state,
    signedOut: page.signedOut,
    welcomed: page.welcomed,
    path: page.path,
    layout: page.layout,
    replies: page.replies,
    music: page.sampleMusic,
  );

  for (final name in _open) {
    testWidgets('$name changes its language while it is open', (tester) async {
      await run(tester, named(name), (tour) async {
        final shown = _shown(tester);
        expect(shown.where(catalog.leftInEnglish).whereNot(_sample), isEmpty);
        expect(shown.where(catalog.inSpanish), isNotEmpty);
      });
    });
  }

  testWidgets('an open menu closes when the language changes', (tester) async {
    await run(tester, named('Moving a line'), (tour) async {
      expect(_shown(tester).intersection(_written), isEmpty);
    });
  });
}
