import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

http.Response? _answer(http.BaseRequest request) =>
    request.url.path.endsWith('/me/shelves')
    ? http.Response(
        jsonEncode({
          'mine': [
            for (final name in ['Autumn', 'Winter'])
              {'id': name, 'name': name, 'kind': 'collection', 'books': 4},
          ],
          'shared': [
            {'id': 'x', 'name': 'By the sea', 'kind': 'collection', 'books': 2},
          ],
        }),
        200,
        headers: {'content-type': 'application/json'},
      )
    : FrontServer(FrontServer.shelf(12)).call(request);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, letters) in const [
    (Size(768, 1024), 1.0),
    (Size(1179, 820), 1.0),
    (Size(1179, 820), 1.6),
    (Size(1440, 900), 1.0),
  ]) {
    testWidgets('collections keep the page’s column at $window, $letters', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: window,
        textScale: letters,
        replies: {'*': _answer},
        (tour) async {
          await tour.visit(['library', 'shelves']);
          await tour.settle(20);
          final edge = tester
              .getRect(find.bySemanticsLabel('Back').hitTestable().first)
              .left;
          double left(Finder one) => tester.getRect(one).left;
          expect(
            left(find.bySemanticsLabel('New collection').first),
            moreOrLessEquals(edge, epsilon: 1),
          );
          for (final words in ['Autumn', 'Winter', 'Shared with you']) {
            expect(
              left(find.text(words).hitTestable()),
              moreOrLessEquals(edge, epsilon: 1),
              reason: words,
            );
          }
          final row = tester.getRect(find.widgetWithText(ListTile, 'Autumn'));
          expect(row.width, lessThanOrEqualTo(720 * letters));
          expect(row.right, lessThanOrEqualTo(window.width));
        },
      );
    });
  }

  for (final window in const [Size(768, 1024), Size(1440, 900)]) {
    testWidgets('series found line up, whatever their covers, at $window', (
      tester,
    ) async {
      final server = FrontServer(
        FrontServer.shelf(12),
        found: {
          'books': [for (var i = 3; i < 9; i++) FrontServer.book(i)],
          'series': [
            for (final (i, name) in const ['Harbour', 'Lamps', 'Tides'].indexed)
              {
                'id': name,
                'name': name,
                'books': i + 1,
                'covers': [
                  for (var n = 0; n <= i; n++) FrontServer.book(3 + n),
                ],
              },
          ],
        },
      );
      await PhoneTour.run(tester, screen: window, replies: {'*': server.call}, (
        tour,
      ) async {
        await tour.visit(['search', 'tide']);
        await tour.settle(30);
        final edges = {
          for (final name in ['Harbour', 'Lamps', 'Tides'])
            tester.getRect(find.text(name).hitTestable()).left.round(),
        };
        expect(edges, hasLength(1));
      });
    });
  }
}
