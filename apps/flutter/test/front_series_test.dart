import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show ShelfBook;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/author_page.dart';
import 'package:wordperch_playground/reader/front/fact_strip.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/reading_button.dart';
import 'package:wordperch_playground/reader/front/reading_steps.dart';
import 'package:wordperch_playground/reader/front/series_order.dart';
import 'package:wordperch_playground/reader/front/series_page.dart';
import 'package:wordperch_playground/reader/front/series_place.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';
import 'support/whole_labels.dart';

Map<String, Object?> _book(
  int id, {
  num? number,
  String status = 'unread',
  int percent = 0,
}) => {
  ...FrontServer.book(id, status: status, percent: percent),
  'number': ?number,
};

SeriesOrder _order(
  List<Map<String, Object?>> books, {
  List<int> missing = const [],
  String? next,
}) => SeriesOrder.among(
  [for (final book in books) CatalogBook.shelf(ShelfBook.fromJson(book))],
  missing: missing,
  nextId: next,
);

Future<void> _open(
  WidgetTester tester,
  FrontServer server,
  Future<void> Function(PhoneTour tour) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {'*': server.call},
  (tour) async {
    await tour.tap('Library');
    final shelf = tester.widget<FrontLibrary>(find.byType(FrontLibrary));
    showGroup(
      tester.element(find.byType(FrontLibrary)),
      shelf.session,
      shelf.open,
      GroupType.series,
      'The Harbour',
    ).ignore();
    await tour.settle();
    expect(find.byType(SeriesFace), findsOneWidget);
    await body(tour);
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('books are read by number, with the unnumbered ones after', () {
    final order = _order(
      [
        _book(5),
        _book(3, number: 2.5),
        _book(1, number: 1, status: 'finished'),
        _book(4, number: 10),
      ],
      missing: [2],
    );
    expect(order.ordered.map((v) => v.spoken), ['1', '2', '2.5', '10']);
    expect(order.beside.single.book!.id, '5');
    expect(order.next!.book!.id, '3');
    expect(order.skipped, '2');
  });

  test('a description counts as reached only up to the reader’s place', () {
    final order = _order([
      _book(1, number: 1, status: 'finished'),
      _book(2, number: 2, status: 'reading', percent: 10),
      _book(3, number: 3),
    ]);
    expect(order.reached('1'), isTrue);
    expect(order.reached('2'), isTrue);
    expect(order.reached('3'), isFalse);
    expect(order.reached('9'), isFalse);
  });

  testWidgets('the button resumes the book being read', (tester) async {
    final server = FrontServer(
      [
        _book(1, number: 1, status: 'finished', percent: 100),
        _book(2, number: 2, status: 'reading', percent: 41),
        _book(4, number: 4),
      ],
      saga: {
        'missing': [3],
        'next': '2',
      },
    );
    await _open(tester, server, (tour) async {
      expect(find.text('Resume Book 2'), findsOneWidget);
      expect(find.text('3 on your shelf'), findsNothing);
      await tester.tap(find.byType(ReadingButton));
      await tour.settle();
      expect(find.byType(ReadingPage), findsOneWidget);
    });
  });

  testWidgets('a description past the reader’s place stays hidden', (
    tester,
  ) async {
    final server = FrontServer(
      [_book(1, number: 1, status: 'reading', percent: 5), _book(2, number: 2)],
      saga: {
        'summary': 'The keeper did it.',
        'summaryOf': 'book',
        'summaryBook': '2',
        'next': '1',
      },
    );
    await _open(tester, server, (tour) async {
      expect(find.textContaining('The keeper did it'), findsNothing);
      expect(find.textContaining('About Book'), findsNothing);
    });
  });

  testWidgets('a description names the book it is about', (tester) async {
    final server = FrontServer(
      [_book(1, number: 1, status: 'reading', percent: 5), _book(2, number: 2)],
      saga: {
        'summary': 'The lamp went out.',
        'summaryOf': 'book',
        'summaryBook': '1',
        'next': '1',
        'nextSummary': 'The lamp went out.',
      },
    );
    await _open(tester, server, (tour) async {
      expect(find.text('About Book 1'), findsOneWidget);
      expect(find.textContaining('The lamp went out'), findsOneWidget);
    });
  });

  testWidgets('books without numbers get no made-up order', (tester) async {
    final server = FrontServer([_book(1), _book(2)]);
    await _open(tester, server, (tour) async {
      expect(find.byType(ReadingButton), findsNothing);
      expect(
        find.text('Your library doesn’t say which comes first.'),
        findsOneWidget,
      );
      expect(find.byType(FactStrip), findsNothing);
      expect(find.text('Books'), findsOneWidget);
    });
  });

  testWidgets('a missing first book is said out loud', (tester) async {
    final server = FrontServer(
      [_book(2, number: 2)],
      saga: {
        'missing': [1],
        'next': '2',
      },
    );
    await _open(tester, server, (tour) async {
      expect(find.text('Start Book 2'), findsOneWidget);
      expect(find.text('Book 1 isn’t on your shelf.'), findsOneWidget);
      expect(find.text('Not on your shelf'), findsOneWidget);
      final page = tester.element(find.byType(SeriesFace));
      expect(
        SeriesPlace.onScreen(page, number: 1)!.top,
        lessThan(SeriesPlace.onScreen(page, book: '2')!.top),
      );
      expect(SeriesPlace.onScreen(page, book: '9'), isNull);
    });
  });

  testWidgets('a finished book says when, and what you thought', (
    tester,
  ) async {
    final day = DateTime(2024, 3, 9, 12);
    final server = FrontServer([
      {
        ..._book(1, number: 1, status: 'finished', percent: 100),
        'finishedAt': day.millisecondsSinceEpoch ~/ 1000,
        'rating': 'loved',
      },
      _book(2, number: 2),
    ]);
    await _open(tester, server, (tour) async {
      expect(find.text('Finished March 2024  ·  Loved it'), findsOneWidget);
      expect(find.text('Your rating'), findsOneWidget);
    });
  });

  testWidgets('a finished series asks for nothing', (tester) async {
    final server = FrontServer([
      _book(1, number: 1, status: 'finished', percent: 100),
      _book(2, number: 2, status: 'finished', percent: 100),
    ]);
    await _open(tester, server, (tour) async {
      expect(find.text('You’ve finished every one.'), findsOneWidget);
      expect(find.byType(ReadingButton), findsNothing);
    });
  });

  testWidgets('the author’s name opens the author', (tester) async {
    final server = FrontServer([_book(1, number: 1)]);
    await _open(tester, server, (tour) async {
      await tester.tap(find.bySemanticsLabel('Mae Linden').hitTestable());
      await tour.settle();
      expect(find.byType(AuthorFace), findsOneWidget);
    });
  });

  for (final scale in everyTextSize) {
    testWidgets('its button keeps its words whole at $scale', (tester) async {
      final server = FrontServer([
        _book(1, number: 1, status: 'finished', percent: 100),
        _book(2, number: 2, status: 'reading', percent: 41),
      ]);
      await _open(
        tester,
        server,
        textScale: scale,
        (tour) async => expectWholeLabels(tester),
      );
    });
  }

  testWidgets('the largest text fits every width', (tester) async {
    final server = FrontServer(
      [
        _book(1, number: 1, status: 'finished', percent: 100),
        _book(2, number: 2, status: 'reading', percent: 41),
        for (var i = 4; i < 9; i++) _book(i, number: i),
        _book(20),
      ],
      saga: {
        'missing': [3],
      },
    );
    await _open(tester, server, textScale: 53 / 17, (tour) async {
      final view = find.byType(ListView).hitTestable().first;
      for (var i = 0; i < 8; i++) {
        await tester.drag(view, const Offset(0, -600));
        await tour.settle(4);
        expect(tester.takeException(), isNull);
      }
      expect(find.byType(ReadingSteps), findsWidgets);
    });
  });
}
