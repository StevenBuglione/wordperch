import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/kept_item.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/saved_copy.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/library_shelf.dart';
import 'package:wordperch_playground/reader/library_grid.dart';
import 'package:wordperch_playground/reader/library_session.dart';

import 'package:wordperch_playground/reader/wide/library.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874);

class _Saved extends Fake implements SavedBooks {
  _Saved(this.entries);
  final List<SavedEntry> entries;
  @override
  Future<List<SavedEntry>> list() async => entries;
}

class _Downloads extends Fake implements Downloads {
  _Downloads(this.books);
  @override
  final SavedBooks books;
  @override
  Future<List<KeptItem>> items() => books.list();
}

class _Server extends Fake implements Api {
  @override
  bool get isDisplay => false;
}

class _Away extends Fake implements Catalog {
  @override
  Future<ShelfPage> page({
    String? cursor,
    String? series,
    String? author,
    String? shelf,
    String? genre,
    String query = '',
    String status = 'all',
    String sort = 'added',
    int? wpm,
    bool letters = false,
    int? at,
  }) async => throw const ApiFailure(503, 'unavailable');
}

class _Offline extends Fake implements LibrarySession {
  _Offline(List<SavedEntry> entries) : downloads = _Downloads(_Saved(entries));
  @override
  final Catalog catalog = _Away();
  @override
  Downloads? downloads;
  @override
  final Api api = _Server();
}

SavedEntry _saved(String title, int date, {bool automatic = false}) =>
    SavedEntry({
      'bookId': title,
      'editionId': title,
      'title': title,
      'savedAt': date,
      'bytes': 1,
      'automatic': automatic,
    });

Future<void> _open(
  WidgetTester tester,
  FrontServer server,
  Future<void> Function(PhoneTour tour) body, {
  Size screen = _phone,
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: screen,
  textScale: textScale,
  replies: {'*': server.call},
  (tour) async {
    await tour.tap('Library');
    await body(tour);
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a phone Library shows what there is and opens it', (
    tester,
  ) async {
    final server = FrontServer(FrontServer.shelf(1200));
    await _open(tester, server, (tour) async {
      expect(find.byType(FrontLibrary), findsOneWidget);
      expect(find.bySemanticsLabel('Reading, 1 book'), findsOneWidget);
      expect(find.bySemanticsLabel('Unread, 1,198 books'), findsOneWidget);
      expect(find.bySemanticsLabel('Finished, 1 book'), findsOneWidget);
      expect(find.text('On this phone'), findsNothing);
      final series = [
        for (final name in ['The Harbour', 'The Quiet Coast'])
          tester.getTopLeft(find.text(name)).dx,
      ];
      expect(series.first, lessThan(series.last));
      await tour.tap('Series');
      expect(find.byType(FrontLibrary).hitTestable(), findsNothing);
    });
  });

  testWidgets('a section with nothing in it is left out', (tester) async {
    await _open(tester, FrontServer(FrontServer.shelf(12)), (tour) async {
      expect(find.text('Collections', skipOffstage: false), findsNothing);
      expect(find.text('All 12 books', skipOffstage: false), findsOneWidget);
    });
  });

  testWidgets('a few books are shown by name', (tester) async {
    await _open(tester, FrontServer(FrontServer.shelf(4)), (tour) async {
      expect(find.text('Tide 3'), findsWidgets);
      expect(find.bySemanticsLabel('Reading, 1 book'), findsNothing);
      expect(find.text('Series'), findsNothing);
    });
  });

  testWidgets('an empty library says so', (tester) async {
    await _open(tester, FrontServer(const []), (tour) async {
      expect(find.text('No books yet'), findsOneWidget);
    });
  });

  testWidgets('the menu shows the books as a list, by title', (tester) async {
    final server = FrontServer(FrontServer.shelf(12));
    await _open(tester, server, (tour) async {
      Future<void> choose(String choice) async {
        await tester.tap(
          find.bySemanticsLabel(RegExp('^Sort and view')).hitTestable().first,
        );
        await tour.settle();
        await tester.tap(find.text(choice).hitTestable().last);
        await tour.settle();
      }

      await choose('List');
      await tester.drag(
        find.byType(Scrollable).hitTestable().first,
        const Offset(0, -900),
      );
      await tour.settle();
      expect(
        find.bySemanticsLabel('Tide 1, Mae Linden, 37% read'),
        findsWidgets,
      );
      await choose('Title');
      expect(server.asked, contains('books title'));
    });
  });

  testWidgets('a server that is away can be tried again', (tester) async {
    final server = FrontServer(FrontServer.shelf(12), reachable: false);
    await _open(tester, server, (tour) async {
      expect(find.text('Try again'), findsOneWidget);
      server.reachable = true;
      await tour.tap('Try again');
      expect(find.bySemanticsLabel('Reading, 1 book'), findsOneWidget);
    });
  });

  test('without a server the books on this phone are still there', () async {
    final found = await LibraryShelf.load(
      _Offline([
        _saved('Older', 1),
        _saved('Kept by itself', 2, automatic: true),
        _saved('Newer', 3),
      ]),
      'added',
    );
    expect(found.away, isA<ApiFailure>());
    expect(found.newest.map((book) => book.title), ['Newer', 'Older']);
    await expectLater(
      LibraryShelf.load(_Offline([]), 'added'),
      throwsA(isA<ApiFailure>()),
    );
  });

  testWidgets('the largest text fits', (tester) async {
    await _open(
      tester,
      FrontServer(FrontServer.shelf(40)),
      textScale: 53 / 17,
      (tour) async {
        expect(tester.takeException(), isNull);
        final list = find.byType(Scrollable).hitTestable().first;
        for (var i = 0; i < 8; i++) {
          await tester.drag(list, const Offset(0, -500));
          await tour.settle(4);
          expect(tester.takeException(), isNull);
        }
      },
    );
  });

  testWidgets('a tablet and a phone on its side have the front Library', (
    tester,
  ) async {
    for (final screen in const [Size(874, 402), Size(834, 1194)]) {
      await _open(tester, FrontServer(FrontServer.shelf(12)), screen: screen, (
        tour,
      ) async {
        expect(find.byType(FrontLibrary), findsOneWidget, reason: '$screen');
        final wide = screen.shortestSide >= 600;
        expect(
          find.byType(WideLibrary),
          wide ? findsOneWidget : findsNothing,
          reason: '$screen',
        );
        expect(
          find.byType(LibraryGrid),
          wide ? findsOneWidget : findsNothing,
          reason: '$screen',
        );
      });
    }
  });
}
