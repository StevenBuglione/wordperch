import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/library_grid.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

String? _focused() => primaryFocus?.context
    ?.findAncestorWidgetOfExactType<CoverPress>()
    ?.book
    .title;

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, arriving) in const [
    (Size(1194, 834), 1),
    (Size(834, 1194), 1),
    (Size(1440, 900), 1),
    (Size(1194, 834), 12),
    (Size(1440, 900), 40),
  ]) {
    testWidgets(
      '$arriving books arriving at $window leave the keyboard on its cover',
      (tester) async {
        final server = FrontServer(FrontServer.shelf(50));
        await PhoneTour.run(
          tester,
          screen: window,
          replies: {'*': server.call},
          (tour) async {
            await tour.visit(['library']);
            await tour.settle(20);
            for (var i = 0; i < 60 && _focused() != 'Tide 9'; i++) {
              await tester.sendKeyEvent(LogicalKeyboardKey.tab);
              await tour.settle(2);
            }
            expect(_focused(), 'Tide 9');

            server.books = [
              for (var i = 0; i < arriving; i++)
                FrontServer.book(900 + i, title: 'Arrived $i'),
              ...server.books,
            ];
            tester
                .state<LibraryGridState>(find.byType(LibraryGrid))
                .source
                .refresh();
            await tour.settle(30);
            final grid = tester.state<LibraryGridState>(
              find.byType(LibraryGrid),
            );
            expect(grid.books.first.title, 'Arrived 0');
            expect(_focused(), 'Tide 9');

            await tester.sendKeyEvent(LogicalKeyboardKey.tab);
            await tour.settle(20);
            expect(_focused(), 'Tide 10');
          },
        );
      },
    );
  }

  testWidgets('a book arriving on Home leaves the keyboard on its cover', (
    tester,
  ) async {
    Map<String, Object?> book(int id) => {
      ...FrontServer.book(id),
      'coverPath': '/x',
    };
    Map<String, Object?> home(List<int> ids) => {
      'featured': book(1),
      'reading': <Object>[],
      'books': [for (final id in ids) book(id)],
      'shelves': <Object>[],
    };
    final server = FrontServer(
      FrontServer.shelf(12),
      home: home([3, 4, 5, 6, 7]),
    );
    await PhoneTour.run(
      tester,
      screen: const Size(1194, 834),
      replies: {'*': server.call},
      (tour) async {
        await tour.settle(20);
        for (var i = 0; i < 60 && _focused() != 'Tide 5'; i++) {
          await tester.sendKeyEvent(LogicalKeyboardKey.tab);
          await tour.settle(2);
        }
        expect(_focused(), 'Tide 5');

        server.home = home([9, 3, 4, 5, 6, 7]);
        tour.session.refresh();
        await tour.settle(30);
        expect(find.bySemanticsLabel(RegExp('^Tide 9')), findsOneWidget);
        expect(_focused(), 'Tide 5');
      },
    );
  });
}
