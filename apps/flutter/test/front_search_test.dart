import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/author_page.dart';
import 'package:wordperch_playground/reader/front/authors_list.dart';
import 'package:wordperch_playground/reader/front/book_shelf.dart';
import 'package:wordperch_playground/reader/front/empty_shelf.dart';
import 'package:wordperch_playground/reader/front/search_found.dart';
import 'package:wordperch_playground/reader/front/search_start.dart';
import 'package:wordperch_playground/reader/front/series_page.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';
import 'support/whole_labels.dart';

Map<String, Object?> _group(String name, {int read = 0}) => {
  'id': name,
  'name': name,
  'books': 3,
  'read': read,
  'covers': [FrontServer.book(3), FrontServer.book(4)],
};

Future<void> _search(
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
    await tour.tap('Search');
    await body(tour);
  },
);

Future<void> _type(WidgetTester tester, PhoneTour tour, String words) async {
  await tester.enterText(find.byType(TextField).hitTestable(), words);
  await tour.settle();
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('browsing opens an author or a series', (tester) async {
    await _search(tester, FrontServer(FrontServer.shelf(12)), (tour) async {
      expect(find.text('Browse your library'), findsOneWidget);
      expect(find.text('Recent'), findsNothing);
      await tour.tapStarting('The Harbour, ');
      expect(find.byType(SeriesFace), findsOneWidget);
    });
  });

  testWidgets('a small library shows its books, an empty one says so', (
    tester,
  ) async {
    await _search(tester, FrontServer(FrontServer.shelf(3)), (tour) async {
      expect(find.text('On your shelf'), findsOneWidget);
      expect(find.text('Browse your library'), findsNothing);
      expect(find.text('Tide 3'), findsWidgets);
    });
    await _search(tester, FrontServer(const []), (tour) async {
      expect(find.byType(EmptyShelf).hitTestable(), findsOneWidget);
    });
  });

  testWidgets('results lead with the best match', (tester) async {
    final server = FrontServer(
      FrontServer.shelf(12),
      found: {
        'top': FrontServer.book(3),
        'books': [for (var i = 3; i < 12; i++) FrontServer.book(i)],
        'series': [_group('The Harbour', read: 1)],
        'authors': [_group('Ada Wren')],
      },
    );
    await _search(tester, server, (tour) async {
      await _type(tester, tour, 'tide');
      expect(find.byType(SearchFound), findsOneWidget);
      expect(find.bySemanticsLabel('Tide 3, best match'), findsOneWidget);
      expect(find.text('Also matching'), findsOneWidget);
      expect(find.text('Tide 9'), findsNothing);
      await Scrollable.ensureVisible(
        tester.element(find.text('Show all 8')),
        alignment: .5,
      );
      await tour.settle();
      await tester.tap(find.text('Show all 8'));
      await tour.settle();
      expect(find.text('Tide 11'), findsWidgets);
      expect(find.text('Series  ·  1 of 3 finished'), findsOneWidget);
      expect(find.byType(WriterRow), findsOneWidget);
    });
  });

  testWidgets('a name leads to its author, and is remembered with a cover', (
    tester,
  ) async {
    final server = FrontServer(
      FrontServer.shelf(12),
      found: {
        'books': [FrontServer.book(3)],
        'authors': [_group('Mae Linden')],
      },
    );
    await _search(tester, server, (tour) async {
      await _type(tester, tour, 'mae linden');
      await tour.tapStarting('Mae Linden, 3 books, best match');
      expect(find.byType(AuthorFace), findsOneWidget);
      await tour.tap('Back');
      await _type(tester, tour, '');
      expect(find.byType(SearchStart), findsOneWidget);
      expect(find.text('Recent'), findsOneWidget);
      expect(find.bySemanticsLabel('Mae Linden, Author'), findsOneWidget);
      await tester.longPress(find.bySemanticsLabel('Mae Linden, Author'));
      await tour.settle();
      await tour.tap('Clear recent');
      expect(find.text('Recent'), findsNothing);
    });
  });

  testWidgets('nothing found offers the nearest word', (tester) async {
    final server = FrontServer(
      FrontServer.shelf(12),
      found: {'suggestion': 'zephyrs'},
    );
    await _search(tester, server, (tour) async {
      await _type(tester, tour, 'zephrs');
      expect(find.text('No matches for “zephrs”'), findsOneWidget);
      await tour.tap('Search “zephyrs”');
      expect(find.text('No matches for “zephyrs”'), findsOneWidget);
    });
  });

  for (final scale in everyTextSize) {
    testWidgets('the best match keeps its button whole at $scale', (
      tester,
    ) async {
      final server = FrontServer(
        FrontServer.shelf(12),
        found: {
          'top': FrontServer.book(3),
          'books': [FrontServer.book(3)],
        },
      );
      await _search(tester, server, textScale: scale, (tour) async {
        await _type(tester, tour, 'tide');
        expectWholeLabels(tester);
      });
    });
  }

  testWidgets('the largest text fits every width', (tester) async {
    final server = FrontServer(
      FrontServer.shelf(12),
      found: {
        'top': FrontServer.book(3),
        'books': [for (var i = 3; i < 12; i++) FrontServer.book(i)],
        'series': [_group('The Harbour', read: 1)],
        'authors': [_group('Harriet Elizabeth Beecher Stowe')],
      },
    );
    await _search(tester, server, textScale: 53 / 17, (tour) async {
      for (final words in ['', 'tide']) {
        await _type(tester, tour, words);
        final view = find.byType(CustomScrollView).hitTestable().first;
        for (var i = 0; i < 6; i++) {
          await tester.drag(view, const Offset(0, -500));
          await tour.settle(4);
          expect(tester.takeException(), isNull);
        }
      }
    });
  });

  testWidgets('a found author shows the books, the open one first', (
    tester,
  ) async {
    final shelf = [
      for (var i = 1; i <= 8; i++)
        FrontServer.book(
          i,
          status: i == 1
              ? 'finished'
              : i == 5
              ? 'reading'
              : 'unread',
          percent: i == 5 ? 30 : 0,
        ),
    ];
    final server = FrontServer(
      shelf,
      found: {
        'books': <Object>[],
        'series': <Object>[],
        'authors': [_group('Mae Linden', read: 1)],
      },
    );
    await _search(tester, server, (tour) async {
      await _type(tester, tour, 'mae linden');
      final titles = tester
          .widgetList<ShelfRow>(find.byType(ShelfRow))
          .map((row) => row.book.id);
      expect(titles, ['5', '2', '3', '4', '6', '7']);
      await tour.tap('All 8 books');
      expect(find.byType(AuthorFace), findsOneWidget);
    });
  });

  testWidgets('a book under its author is not listed again below', (
    tester,
  ) async {
    final other = {...FrontServer.book(9), 'author': 'Ada Wren'};
    final server = FrontServer(
      FrontServer.shelf(3),
      found: {
        'books': [FrontServer.book(1), FrontServer.book(2), other],
        'series': <Object>[],
        'authors': [_group('Mae Linden')],
      },
    );
    await _search(tester, server, (tour) async {
      await _type(tester, tour, 'mae linden');
      final titles = tester
          .widgetList<ShelfRow>(find.byType(ShelfRow))
          .map((row) => row.book.id)
          .toList();
      expect(titles.toSet(), hasLength(titles.length));
      expect(find.text('Also matching'), findsOneWidget);
      expect(titles.last, '9');
    });
  });

  testWidgets('a found series shows its next book first', (tester) async {
    final server = FrontServer(
      [
        for (var i = 1; i <= 3; i++)
          {
            ...FrontServer.book(i, status: i == 1 ? 'finished' : 'unread'),
            'number': i,
          },
      ],
      found: {
        'books': <Object>[],
        'series': [_group('The Harbour', read: 1)],
        'authors': <Object>[],
      },
    );
    await _search(tester, server, (tour) async {
      await _type(tester, tour, 'the harbour');
      final titles = tester
          .widgetList<ShelfRow>(find.byType(ShelfRow))
          .map((row) => row.book.id);
      expect(titles, ['2', '3', '1']);
      expect(find.textContaining('All '), findsNothing);
    });
  });
}
