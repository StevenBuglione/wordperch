import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/search/find_field.dart' as phone;
import 'package:wordperch_playground/reader/wide/find_field.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

http.Response _json(Object value) => http.Response(
  jsonEncode(value),
  200,
  headers: {'content-type': 'application/json'},
);

class _Winter {
  final shelf = FrontServer([
    FrontServer.book(1, title: 'Harbour Lights'),
    FrontServer.book(2, title: 'A Lamp in January'),
  ]);
  final whole = FrontServer([
    FrontServer.book(1, title: 'Harbour Lights'),
    FrontServer.book(2, title: 'A Lamp in January'),
    FrontServer.book(3, title: 'The Harbour Wall'),
  ]);
  final asked = <Map<String, String>>[];

  http.Response? call(http.BaseRequest request) {
    final path = request.url.path.split('/api/v2/').last;
    final query = request.url.queryParameters;
    if (path == 'books' && query.containsKey('query')) asked.add(query);
    return switch (path) {
      'me/shelves/winter' => _json({
        'id': 'winter',
        'name': 'Winter reading',
        'kind': 'collection',
        'mine': true,
        'books': 2,
      }),
      _ => (query['shelf'] == 'winter' ? shelf : whole).call(request),
    };
  }
}

Set<String> _titles() => {
  for (final grid in find.byType(CoverGrid).evaluate())
    for (final book in (grid.widget as CoverGrid).books) book.title,
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [Size(834, 1194), Size(1440, 900)]) {
    testWidgets('a collection is searched for its own books at $window', (
      tester,
    ) async {
      final winter = _Winter();
      await PhoneTour.run(tester, screen: window, replies: {'*': winter.call}, (
        tour,
      ) async {
        Future<void> seek(String words) async {
          await tester.sendKeyEvent(LogicalKeyboardKey.slash);
          await tour.settle();
          tester.testTextInput.enterText(words);
          await tour.settle(30);
        }

        await tour.visit(['shelf', 'shelf', 'winter', 'Winter reading']);
        await tour.settle(20);
        expect(find.byType(FindField).hitTestable(), findsOneWidget);
        expect(_titles(), {'Harbour Lights', 'A Lamp in January'});

        await seek('harbour');
        expect(winter.asked.first['shelf'], 'winter');
        expect(_titles(), {'Harbour Lights'});

        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle(20);
        expect(_titles(), {'Harbour Lights', 'A Lamp in January'});

        await seek('wall');
        expect(_titles(), isEmpty);
        expect(find.text('1 in your whole library'), findsOneWidget);
      });
    });
  }

  for (final scale in const [1.0, 2.0]) {
    testWidgets('the phone searches a collection as Library does at $scale', (
      tester,
    ) async {
      final winter = _Winter();
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        textScale: scale,
        replies: {'*': winter.call},
        (tour) async {
          final field = find.descendant(
            of: find.byType(phone.FindField),
            matching: find.byType(TextField),
          );
          Future<void> seek(String words) async {
            await tester.enterText(field.hitTestable(), words);
            await tour.settle(30);
          }

          await tour.visit(['shelf', 'shelf', 'winter', 'Winter reading']);
          await tour.settle(20);
          expect(find.text('Search these books'), findsOneWidget);
          final box = tester.getRect(field);
          expect(box.left, greaterThanOrEqualTo(20));
          expect(box.right, lessThanOrEqualTo(382));
          expect(
            box.bottom,
            lessThan(tester.getRect(find.text('2 books')).top),
          );

          await seek('harbour');
          expect(winter.asked.first['shelf'], 'winter');
          expect(_titles(), {'Harbour Lights'});
          expect(find.text('2 books'), findsNothing);
          expect(find.text('Edit'), findsNothing);
          expect(
            find.text('Look for “harbour” in books, notes and chats'),
            findsOneWidget,
          );

          await seek('wall');
          expect(_titles(), isEmpty);
          expect(find.text('Nothing here for “wall”.'), findsOneWidget);
          await tour.tap('1 in your whole library');
          await tour.settle(20);
          expect(_titles(), {'The Harbour Wall'});

          await tester.binding.handlePopRoute();
          await tour.settle(20);
          expect(find.text('2 books'), findsOneWidget);
          expect(_titles(), {'Harbour Lights', 'A Lamp in January'});
          expect(tester.takeException(), isNull);
        },
      );
    });
  }
}
