import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/authors_list.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

Set<FontWeight> _weights(WidgetTester tester, Finder names) {
  final found = <FontWeight>{};
  for (final one in names.evaluate()) {
    final line = tester.widget<RichText>(
      find.descendant(
        of: find.byElementPredicate((e) => e == one),
        matching: find.byType(RichText),
      ),
    );
    void read(InlineSpan span, FontWeight above) {
      final weight = span.style?.fontWeight ?? above;
      if (span is! TextSpan) return;
      if (span.text?.isNotEmpty == true) found.add(weight);
      for (final child in span.children ?? const <InlineSpan>[]) {
        read(child, weight);
      }
    }

    read(line.text, FontWeight.w400);
  }
  return found;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a name is written in one weight, surname and all', (
    tester,
  ) async {
    for (final name in [
      'Mae Linden',
      'Harriet Elizabeth Beecher Stowe',
      'Ursula K. Le Guin',
      'Voltaire',
    ]) {
      await tester.pumpWidget(
        MaterialApp(home: Material(child: WrittenName(name, 22))),
      );
      expect(find.text(name), findsOneWidget);
      expect(_weights(tester, find.byType(WrittenName)), {FontWeight.w400});
    }
  });

  testWidgets('every page that names an author uses it', (tester) async {
    const names = ['Mae Linden', 'Thomas Hardy', 'Anthony Trollope'];
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {'*': FrontServer(FrontServer.shelf(12), authors: names).call},
      (tour) async {
        await tour.steps(['Library', 'Authors']);
        for (final name in names) {
          expect(
            find.ancestor(
              of: find.text(name),
              matching: find.byType(WrittenName),
            ),
            findsWidgets,
          );
        }
        expect(_weights(tester, find.byType(WrittenName)), {FontWeight.w400});
      },
    );
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      replies: {'*': FrontServer(FrontServer.shelf(12)).call},
      (tour) async {
        await tour.tap('Library');
        final shelf = tester.widget<FrontLibrary>(find.byType(FrontLibrary));
        showGroup(
          tester.element(find.byType(FrontLibrary)),
          shelf.session,
          shelf.open,
          GroupType.author,
          'Mae Linden',
        ).ignore();
        await tour.settle();
        expect(find.byType(WrittenName).hitTestable(), findsOneWidget);
        expect(_weights(tester, find.byType(WrittenName)), {FontWeight.w400});
      },
    );
  });
}
