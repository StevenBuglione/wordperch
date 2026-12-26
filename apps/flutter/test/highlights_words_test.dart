import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

import 'support/phone_tour.dart';

Json _highlights(int count, int books) => {
  'items': [
    for (var i = 0; i < count; i++)
      {
        'id': 'h$i',
        'kind': 'highlight',
        'bookId': 'b${i % books}',
        'bookTitle': 'The River Gate',
        'quote': 'The lamp went out.',
        'body': '',
        'createdAt': 1,
        'updatedAt': 1,
        'revision': 1,
      },
  ],
  'total': count,
  'books': [
    for (var i = 0; i < books; i++)
      {'id': 'b$i', 'title': 'Book $i', 'count': count ~/ books},
  ],
  'tags': <Json>[],
  'next': null,
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (language, whole, one, export, matches, none) in [
    (
      'en',
      '4 highlights in 2 books',
      '1 highlight in 1 book',
      '4 highlights',
      '4 highlights found',
      'None yet',
    ),
    (
      'es',
      '4 resaltados en 2 libros',
      '1 resaltado en 1 libro',
      '4 resaltados',
      '4 resaltados encontrados',
      'Aún ninguno',
    ),
  ]) {
    Future<void> opened(
      WidgetTester tester,
      (int, int) size,
      Future<void> Function(PhoneTour) body,
    ) => PhoneTour.run(
      tester,
      screen: const Size(422, 884),
      replies: {
        'highlights': _highlights(size.$1, size.$2),
        'GET me/preferences': {
          'values': {'ui.language': language},
        },
      },
      (tour) async {
        await tour.visit(['highlights']);
        await tour.settle(20);
        await body(tour);
      },
    );

    testWidgets('Highlights counts in $language', (tester) async {
      await opened(tester, (4, 2), (tour) async {
        expect(find.text(whole), findsOneWidget);
        await tour.tap(ReaderStrings(language).notesHighlightsExportLabel);
        expect(find.text(export), findsOneWidget);
      });
      await opened(tester, (1, 1), (_) async {
        expect(find.text(one), findsOneWidget);
      });
      await opened(tester, (0, 1), (_) async {
        expect(find.text(none), findsOneWidget);
      });
    });

    testWidgets('a search counts its matches in $language', (tester) async {
      await opened(tester, (4, 2), (tour) async {
        await tester.enterText(find.byType(EditableText).first, 'lamp');
        await tour.settle(20);
        expect(find.text(matches), findsOneWidget);
        await tour.tap(ReaderStrings(language).notesHighlightsExportLabel);
        expect(find.text(matches), findsNWidgets(2));
      });
    });
  }
}
