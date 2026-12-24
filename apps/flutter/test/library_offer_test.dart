import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/corners/view_button.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/phone_tour.dart';

const _where = 'In Kavita you’re at The far bank, about 71%';
const _take = 'Continue from Kavita';
const _taken = 'Now at your place from Kavita';

class _Places {
  _Places(this.reply);
  Json? reply;
  final saved = <(String, int)>[];

  http.Response? call(http.BaseRequest request) {
    if (request.method == 'GET') {
      return reply == null ? http.Response('', 204) : _json(reply!);
    }
    final body = jsonDecode((request as http.Request).body) as Json;
    saved.add((body['href'] as String, body['offset'] as int));
    return _json({
      'href': body['href'],
      'offset': body['offset'],
      'revision': 3 + saved.length,
    });
  }

  http.Response _json(Json value) => http.Response(
    jsonEncode(value),
    200,
    headers: {'content-type': 'application/json'},
  );
}

Json _library({int readAt = 2000, String? chapter = 'The far bank'}) => {
  'name': 'Kavita',
  'href': 'c',
  'offset': 0,
  'progressPercent': 71,
  'chapterTitle': ?chapter,
  'readAt': readAt,
};

Json _here([Json? library]) => {
  'href': 'a',
  'offset': 0,
  'revision': 3,
  'savedAt': 1000,
  'library': ?library,
};

Future<void> _tour(
  WidgetTester tester,
  _Places places,
  Future<void> Function(PhoneTour tour) body,
) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  replies: {'editions/test/progress': places.call},
  body,
);

Future<void> _open(PhoneTour tour, {String? href}) async {
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, href));
  await tour.settle(40);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A newer place in the library is offered once', (tester) async {
    final places = _Places(_here(_library()));
    await _tour(tester, places, (tour) async {
      await _open(tour);
      expect(find.text(_where), findsOneWidget);
      expect(find.text(_take), findsOneWidget);
      await tour.settle(400);
      expect(find.text(_where), findsOneWidget);
      expect(places.saved, isEmpty);

      Navigator.of(tester.element(find.byType(ReadingPage))).pop();
      await tour.settle(40);
      expect(find.text(_where), findsNothing);
      await _open(tour);
      expect(find.text(_where), findsNothing);
      Navigator.of(tester.element(find.byType(ReadingPage))).pop();
      await tour.settle(40);

      places.reply = _here(_library(readAt: 2500, chapter: null));
      await _open(tour);
      expect(find.text('In Kavita you’re about 71% in'), findsOneWidget);
      expect(places.saved, isEmpty);
    });
  });

  testWidgets('The words and the button sit evenly in the notice', (
    tester,
  ) async {
    await _tour(tester, _Places(_here(_library())), (tour) async {
      await _open(tour);
      final notice = tester.getRect(
        find.ancestor(
          of: find.text(_where),
          matching: find.byWidgetPredicate((w) => w is GlassSurface && w.heavy),
        ),
      );
      final words = tester.getRect(find.text(_where));
      final button = tester.getRect(find.text(_take));
      expect(button.top, greaterThan(words.bottom));
      expect(
        words.top - notice.top,
        moreOrLessEquals(notice.bottom - button.bottom, epsilon: 5),
      );
      for (final row in [words, button]) {
        expect(row.center.dx, moreOrLessEquals(notice.center.dx, epsilon: 1));
      }
    });
  });

  testWidgets('Taking the offer moves the place, and Undo brings it back', (
    tester,
  ) async {
    final places = _Places(_here(_library()));
    await _tour(tester, places, (tour) async {
      await _open(tour);
      await tester.tap(find.text(_take));
      await tour.settle(40);
      expect(find.text(_where), findsNothing);
      expect(find.text(_taken), findsOneWidget);
      expect(places.saved, [('c', 0)]);
      await tester.tap(find.text('Undo'));
      await tour.settle(40);
      expect(find.text(_taken), findsNothing);
      expect(places.saved, [('c', 0), ('a', 0)]);
    });
  });

  testWidgets('The offer goes when the reader turns on', (tester) async {
    final places = _Places(_here(_library()));
    await _tour(tester, places, (tour) async {
      await _open(tour);
      expect(find.text(_where), findsOneWidget);
      await tester.dragFrom(const Offset(340, 380), const Offset(-280, 0));
      await tour.settle(40);
      expect(find.text(_where), findsNothing);
      expect(find.byType(ViewButton), findsOneWidget);
    });
  });

  testWidgets('A passage, an estimate and a first opening offer nothing', (
    tester,
  ) async {
    final places = _Places(_here(_library()));
    await _tour(tester, places, (tour) async {
      await _open(tour, href: 'b');
      expect(find.text(_where), findsNothing);
      Navigator.of(tester.element(find.byType(ReadingPage))).pop();
      await tour.settle(40);
      places.reply = {
        'href': 'b',
        'offset': 0,
        'revision': 0,
        'estimate': true,
      };
      await _open(tour);
      expect(find.text(_take), findsNothing);
      expect(places.saved, isEmpty);
    });
  });
}
