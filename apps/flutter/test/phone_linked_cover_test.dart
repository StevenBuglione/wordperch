import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/book_shelf.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';

import 'support/phone_tour.dart';

final _flying = find.byElementPredicate(
  (it) =>
      (it.widget is BookCover || it.widget is SeatedCover) &&
      it.findAncestorWidgetOfExactType<Scaffold>() == null &&
      it.findAncestorWidgetOfExactType<BookDetails>() == null,
);

Future<List<Rect>> _flight(WidgetTester tester) async {
  final seen = <Rect>[];
  for (var i = 0; i < 40; i++) {
    await tester.pump(const Duration(milliseconds: 25));
    if (_flying.evaluate().isNotEmpty) seen.add(tester.getRect(_flying));
  }
  return seen;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (from, term, title) in const [
    ('a found book', 'the', 'The Orchid House'),
    ('a book of a found series', 'harbour', 'The River Gate'),
    ('a book of a found author', 'mae', 'The Last Light'),
  ]) {
    testWidgets('the cover of $from flies to its page and back', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
        await tour.visit(['search']);
        await tour.settle(20);
        await tester.tap(find.byType(TextField).hitTestable().first);
        await tour.settle();
        tester.testTextInput.enterText(term);
        await tour.settle(30);
        final row = find.byWidgetPredicate(
          (it) => it is ShelfRow && it.book.title == title,
        );
        final cover = find.descendant(
          of: row,
          matching: find.byType(SeatedCover),
        );
        final place = tester.getRect(cover);
        await tester.tap(row);
        final out = await _flight(tester);
        expect(find.byType(BookDetails), findsOneWidget);
        await tester.binding.handlePopRoute();
        final home = await _flight(tester);
        await tour.settle();
        expect(tester.getRect(cover), place);
        expect(out.length, greaterThan(4));
        expect(home.length, greaterThan(4));
        expect(out.last.height, greaterThan(place.height * 1.5));
        expect((home.last.center - place.center).distance, lessThan(40));
        expect(tester.takeException(), isNull);
      });
    });
  }
}
