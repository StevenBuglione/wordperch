import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/front/book_shelf.dart';
import 'package:wordperch_playground/reader/front/home_opening.dart';
import 'package:wordperch_playground/reader/front/parts.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

Map<String, Object?> _book(int id, Map<String, Object?> more) => {
  ...FrontServer.book(id, status: 'reading', percent: 16),
  'coverPath': '/x',
  ...more,
};

final _started = _book(1, {'startedIn': 'Kavita'});
final _estimated = _book(2, {'estimate': true, 'chapterWordsLeft': 2400});

Future<void> _phone(
  WidgetTester tester,
  FrontServer server,
  Future<void> Function(PhoneTour tour) body,
) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  replies: {'*': server.call},
  body,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Home names the library until the book is opened here', (
    tester,
  ) async {
    final server = FrontServer(
      FrontServer.shelf(4),
      home: {'featured': _started},
    );
    await _phone(tester, server, (tour) async {
      final opening = find.byType(HomeOpening);
      Finder inside(Finder what) =>
          find.descendant(of: opening, matching: what);
      expect(inside(find.text('Started in Kavita')), findsOneWidget);
      expect(inside(find.byType(PlaceLine)), findsNothing);
      expect(inside(find.textContaining('16')), findsNothing);
    });
  });

  testWidgets('Home calls the place of an opened book about right', (
    tester,
  ) async {
    final server = FrontServer(
      FrontServer.shelf(4),
      home: {'featured': _estimated},
    );
    await _phone(tester, server, (tour) async {
      expect(find.text('About 16% read'), findsWidgets);
      expect(find.textContaining('to go'), findsNothing);
      expect(find.byType(PlaceLine), findsWidgets);
    });
  });

  testWidgets('A shelf says it in a cell and in a row, without a number', (
    tester,
  ) async {
    await _phone(tester, FrontServer(FrontServer.shelf(4)), (tour) async {
      final session = tour.session;
      Future<void> row(Map<String, Object?> book) => tour.show(
        Material(
          child: Center(
            child: ShelfRow(session, CatalogBook.fromJson(book), (_) {}),
          ),
        ),
      );
      await row(_started);
      expect(find.text('Started in Kavita'), findsOneWidget);
      expect(find.textContaining('16'), findsNothing);
      await row(_estimated);
      expect(find.text('About 16%'), findsOneWidget);
    });
  });
}
