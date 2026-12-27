import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/wide/book_series.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

Map<String, Object?> _volume(int id, num? number) => {
  ...FrontServer.book(id),
  'number': number,
};

Future<void> _series(
  WidgetTester tester,
  List<num?> numbers,
  Map<String, int> shown,
) {
  final books = [
    for (final (i, number) in numbers.indexed) _volume(i + 1, number),
  ];
  return PhoneTour.run(
    tester,
    screen: const Size(1440, 900),
    replies: {
      '*': FrontServer(books).call,
      'books/1/detail': {
        'canRead': true,
        'book': books.first,
        'about': <String, Object>{},
        'series': {'id': 'The Harbour', 'name': 'The Harbour', 'books': books},
        'sections': <Object>[],
        'notes': <Object>[],
        'contents': <Object>[],
      },
    },
    (tour) async {
      await tour.visit(['library']);
      await tour.settle(20);
      final cover = find.byWidgetPredicate(
        (widget) => widget is CoverPress && widget.book.id == '1',
      );
      await tester.tap(cover.hitTestable().first);
      await tour.settle(40);
      final list = find.byType(BookSeries);
      expect(list, findsOneWidget);
      for (final MapEntry(key: number, value: times) in shown.entries) {
        expect(
          find.descendant(of: list, matching: find.text(number)),
          findsNWidgets(times),
          reason: number,
        );
      }
    },
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'a book without a number gets none beside numbered ones',
    (tester) => _series(tester, [1, 2, 4, null], {'1': 1, '2': 1, '4': 1}),
  );

  testWidgets(
    'a series without any numbers is counted from its first book',
    (tester) => _series(tester, [null, null, null], {'1': 1, '2': 1, '3': 1}),
  );
}
