import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/front/found_row.dart';
import 'package:wordperch_playground/reader/library_grid.dart';
import 'package:wordperch_playground/reader/wide/find_field.dart';
import 'package:wordperch_playground/reader/wide/library.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/adding_door.dart';
import 'support/adding_visit.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

class _Asked {
  final sought = <Uri>[];
  final server = FrontServer(
    [for (var id = 1; id < 60; id++) FrontServer.book(id)],
    found: {
      'authors': [
        {'id': 'Mae Linden', 'name': 'Mae Linden', 'books': 3},
      ],
      'series': [
        {'id': 'The Harbour', 'name': 'The Harbour', 'books': 3},
      ],
    },
  );

  http.Response? call(http.BaseRequest request) {
    if (request.url.path.endsWith('/books') &&
        (request.url.queryParameters['query'] ?? '').isNotEmpty) {
      sought.add(request.url);
    }
    return server.call(request);
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Finder line(String name) =>
      find.byWidgetPredicate((one) => one is FoundRow && one.name == name);

  for (final width in const [700.0, 712.0, 744.0, 768.0, 800.0, 834.0]) {
    testWidgets('the tabs stay clear of add and sort at $width', (tester) {
      return visitAdding(tester, AddingStandIn(), screen: Size(width, 1194), (
        visit,
      ) async {
        await visit.tour.visit(['library']);
        await visit.tour.settle(20);
        final tabs = tester.getRect(find.byType(WideTabs).last);
        final add = tester.getRect(
          find.bySemanticsLabel('Add books').hitTestable().first,
        );
        expect(add.top < tabs.bottom, width >= 744, reason: '$tabs $add');
        if (width >= 744) {
          expect(add.left - tabs.right, greaterThanOrEqualTo(12));
        }
        expect(tester.takeException(), isNull);
      });
    });
  }

  for (final window in const [
    Size(700, 1000),
    Size(834, 1194),
    Size(1024, 768),
    Size(1194, 834),
    Size(1440, 900),
    Size(1920, 1080),
  ]) {
    testWidgets('the library is searched from its own page at $window', (
      tester,
    ) async {
      final asked = _Asked();
      await PhoneTour.run(tester, screen: window, replies: {'*': asked.call}, (
        tour,
      ) async {
        await tour.visit(['library']);
        await tour.settle(20);
        expect(find.byType(WideLibrary), findsOneWidget);
        final field = tester.getRect(find.byType(FindField));
        expect(field.right, greaterThan(window.width * .75));
        expect(field.bottom, lessThan(180));
        expect(
          field.overlaps(tester.getRect(find.byType(WideTabs).last)),
          isFalse,
        );

        final grid = tester.state<LibraryGridState>(find.byType(LibraryGrid));
        grid.scroll.jumpTo(420);
        await tour.settle();
        await tester.sendKeyEvent(LogicalKeyboardKey.slash);
        await tour.settle();
        tester.testTextInput.enterText('lin');
        await tour.settle(30);
        expect(asked.sought.last.queryParameters['query'], 'lin');
        final words = find.semantics
            .byLabel(RegExp('Search your library'))
            .evaluate()
            .where((one) => one.value.isNotEmpty)
            .single;
        expect(words.value, 'lin');
        expect(line('Mae Linden'), findsOneWidget);
        expect(line('The Harbour'), findsOneWidget);
        expect(
          tester.getRect(line('Mae Linden')).bottom,
          lessThan(tester.getRect(find.byType(BookCover).first).top + 1),
        );
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle(20);
        expect(line('Mae Linden'), findsNothing);
        expect(grid.scroll.offset, moreOrLessEquals(420, epsilon: 1));

        grid.scroll.jumpTo(0);
        await tour.settle();
        await tester.tap(find.text('Unread'));
        await tour.settle(20);
        await tester.sendKeyEvent(LogicalKeyboardKey.slash);
        await tour.settle();
        tester.testTextInput.enterText('tide');
        await tour.settle(30);
        expect(asked.sought.last.queryParameters['status'], 'unread');
        expect(line('Mae Linden'), findsNothing);
        expect(tester.takeException(), isNull);
      });
    });
  }
}
