import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/author_page.dart';
import 'package:wordperch_playground/reader/front/author_shelf.dart';
import 'package:wordperch_playground/reader/front/fact_strip.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/reading_button.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';
import 'support/whole_labels.dart';

const _source = {
  'kind': 'source',
  'name': 'Wikipedia',
  'link': 'https://example.org/',
  'licence': 'CC BY-SA 4.0',
};

Map<String, Object?> _book(
  int id, {
  String status = 'unread',
  String? series,
  num? number,
  int? words,
}) => {
  ...FrontServer.book(id, status: status, words: words),
  if (series != null) ...{'series': series, 'seriesId': series},
  'number': ?number,
};

AuthorShelf _shelf(List<Map<String, Object?>> books) => AuthorShelf(
  CollectionDetail.author(
    wire.AuthorDetail.fromJson({
      'id': '1',
      'name': 'Mae Linden',
      'books': books,
    }),
  ),
);

(NextWhy, String)? _next(List<Map<String, Object?>> books) =>
    switch (_shelf(books).next((book) => book.words)) {
      (:final why, :final book, series: _) => (why, book.id),
      null => null,
    };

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
      GroupType.author,
      'Mae Linden',
    ).ignore();
    await tour.settle();
    await body(tour);
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  test(
    'the next book is the one being read, then a series, then a short one',
    () {
      expect(_next([_book(1, words: 9), _book(2, status: 'reading')]), (
        NextWhy.reading,
        '2',
      ));
      expect(
        _next([
          _book(1, series: 'Quiet', number: 1),
          _book(2, series: 'Harbour', number: 1, status: 'finished'),
          _book(3, series: 'Harbour', number: 2),
        ]),
        (NextWhy.continues, '3'),
      );
      expect(
        _next([
          _book(4, series: 'Quiet', number: 2),
          _book(5, series: 'Quiet', number: 1),
        ]),
        (NextWhy.begins, '5'),
      );
      expect(_next([_book(1, words: 90), _book(2, words: 20)]), (
        NextWhy.shortest,
        '2',
      ));
    },
  );

  test('nothing is suggested when the library can’t tell', () {
    expect(_next([_book(1, words: 90), _book(2)]), isNull);
    expect(
      _next([_book(1, series: 'Quiet'), _book(2, series: 'Quiet')]),
      isNull,
    );
    expect(
      _next([_book(1, status: 'finished'), _book(2, status: 'finished')]),
      isNull,
    );
  });

  testWidgets('an author with nothing known still looks finished', (
    tester,
  ) async {
    final server = FrontServer([
      FrontServer.book(1),
      FrontServer.book(2, status: 'finished', percent: 100),
    ]);
    await _open(tester, server, (tour) async {
      expect(find.byType(AuthorFace), findsOneWidget);
      expect(find.text('2 books, 1 finished'), findsOneWidget);
      expect(find.byType(FactStrip), findsNothing);
      expect(find.byType(ReadingButton), findsNothing);
      expect(find.textContaining('Picture'), findsNothing);
    });
  });

  testWidgets('a biography opens with its source and licence', (tester) async {
    final server = FrontServer(
      FrontServer.shelf(5),
      people: {
        'Mae Linden': {
          'biography': {
            'text': List.filled(
              30,
              'She kept the harbour lamps lit.',
            ).join(' '),
            'source': _source,
          },
          'years': {'born': 1961, 'source': _source},
        },
      },
    );
    await _open(tester, server, (tour) async {
      expect(find.text('Born'), findsNothing);
      await tour.tapStarting('About Mae Linden');
      expect(find.text('CC BY-SA 4.0\nWikipedia'), findsOneWidget);
      expect(find.text('1961'), findsOneWidget);
    });
  });

  testWidgets('resuming opens the book', (tester) async {
    await _open(tester, FrontServer(FrontServer.shelf(5)), (tour) async {
      expect(find.text('Reading now'), findsOneWidget);
      await tester.tap(find.byType(ReadingButton));
      await tour.settle();
      expect(find.byType(ReadingPage), findsOneWidget);
    });
  });

  for (final (name, people) in [
    ('its button', const <String, Map<String, Object?>>{}),
    (
      'the button beside a biography',
      {
        'Mae Linden': {
          'biography': {
            'text': 'She kept the harbour lamps lit.',
            'source': _source,
          },
        },
      },
    ),
  ]) {
    for (final scale in everyTextSize) {
      testWidgets('$name keeps its words whole at $scale', (tester) async {
        await _open(
          tester,
          FrontServer(FrontServer.shelf(5), people: people),
          textScale: scale,
          (tour) async => expectWholeLabels(tester),
        );
      });
    }
  }

  testWidgets('the largest text fits every width', (tester) async {
    await _open(
      tester,
      FrontServer(FrontServer.shelf(16)),
      textScale: 53 / 17,
      (tour) async {
        final view = find.byType(ListView).hitTestable().first;
        for (var i = 0; i < 5; i++) {
          await tester.drag(view, const Offset(0, -600));
          await tour.settle(4);
          expect(tester.takeException(), isNull);
        }
      },
    );
  });
}
