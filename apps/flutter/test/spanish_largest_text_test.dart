import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/front/couch/search_field.dart';

import 'support/broken_words.dart';
import 'support/catalog_words.dart';
import 'support/couch.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _longest = 24;
const _pages = {
  'A full Library',
  'Search results',
  'A chat’s models',
  'Finished book',
  'How your notes are kept',
  'Searching the notebook',
  'A new note',
  'Highlights',
  'All chats',
  'Choose a book',
  'A book in Chats',
  'Automations',
  'AI apps',
  'Choose a model',
  'Forget a book from settings',
  'Your server',
  'Libraries',
  'Plugins',
  'A plugin without its file',
  'Your scripts',
  'Reading apps',
  'Company sign-in',
  'Custom plugins',
  'A person’s permissions',
};

void main() {
  setUpAll(PhoneTour.loadFonts);
  final catalog = CatalogWords.read();
  final cut = RegExp('^"(.*)" is cut off', dotAll: true);

  Set<String> wrong(WidgetTester tester) => {
    for (final said in brokenWords(tester, upTo: _longest))
      if (cut.firstMatch(said)?[1] case final words?
          when !catalog.inSpanish(words))
        ...const <String>{}
      else
        said,
  };

  test('Every page here is on the list of pages', () {
    expect(
      _pages.difference({for (final page in phonePages) page.name}),
      <String>{},
    );
  });

  for (final page in phonePages) {
    if (!_pages.contains(page.name)) continue;
    testWidgets('${page.name} keeps its Spanish words whole', (tester) async {
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          StyleScope.of(
            tester.element(find.byType(Text).first),
          )?.change((s) => s.setLanguage('es'));
          await tour.settle();
          final found = wrong(tester);
          final scroll = PageMeasure(tester).position;
          for (var n = 1; scroll != null && n < 9; n++) {
            if (scroll.pixels >= scroll.maxScrollExtent - 4) break;
            scroll.jumpTo(
              (scroll.pixels + scroll.viewportDimension * .72).clamp(
                0,
                scroll.maxScrollExtent,
              ),
            );
            await tour.settle(4);
            found.addAll(wrong(tester));
          }
          expect(found, isEmpty, reason: found.join('\n'));
          expect(tester.takeException(), isNull);
        },
        screen: const Size(402, 874),
        textScale: 3.1176,
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
    });
  }

  testWidgets('What is typed on the TV keeps its lower edge', (tester) async {
    await Couch.app(tester, textScale: 1.5, (couch) async {
      await couch.back();
      await couch.along(Remote.arrowUp, 'Search');
      await couch.press(Remote.select);
      await couch.settle();
      final field = find.byType(SearchField);
      final words = tester.renderObject<RenderParagraph>(
        find.descendant(of: field, matching: find.byType(RichText)).last,
      );
      expect(
        words.size.height,
        lessThanOrEqualTo(tester.getSize(field).height),
      );
    });
  });
}
