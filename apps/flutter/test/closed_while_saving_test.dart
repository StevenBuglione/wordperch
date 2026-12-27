import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;

import 'support/phone_tour.dart';

const _phone = Size(402, 874), _tablet = Size(834, 1194);

class _Slow {
  final answered = Completer<void>();
  bool removed = false;

  http.Response _home() => http.Response(
    jsonEncode({
      'ai': false,
      'aiAvailable': false,
      'pinned': null,
      'holidays': true,
      'themes': <Object>[],
      'dates': [
        if (!removed)
          {
            'id': 'date-0000abcd',
            'title': 'Mystery club',
            'starts': '2026-10-24',
            'ends': '2026-10-24',
            'words': ['mystery'],
            'yearly': false,
            'off': false,
          },
      ],
    }),
    200,
    headers: {'content-type': 'application/json; charset=utf-8'},
  );

  Future<http.Response?> _remove(http.BaseRequest request) async {
    await answered.future;
    removed = true;
    return _home();
  }

  Map<String, Object> get replies => {
    'admin/home': _home,
    'admin/home/dates/date-0000abcd': _remove,
  };
}

typedef _Way = Future<void> Function(WidgetTester tester);

Future<void> _escape(WidgetTester tester) async {
  await tester.sendKeyEvent(LogicalKeyboardKey.escape);
}

Future<void> _back(WidgetTester tester) async {
  await tester.binding.handlePopRoute();
}

Future<void> _swipe(WidgetTester tester) async {
  await tester.fling(find.text('Change this day'), const Offset(0, 500), 1800);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen, way) in <(String, Size, _Way)>[
    ('Escape', _phone, _escape),
    ('Back', _phone, _back),
    ('a swipe', _phone, _swipe),
    ('Escape on an iPad', _tablet, _escape),
    ('Back on an iPad', _tablet, _back),
  ]) {
    for (final (moment, wait) in const [
      ('at once', Duration(milliseconds: 40)),
      ('later', Duration(seconds: 2)),
    ]) {
      testWidgets('$name while a day is removed, answered $moment', (
        tester,
      ) async {
        final slow = _Slow();
        await PhoneTour.run(tester, screen: screen, replies: slow.replies, (
          tour,
        ) async {
          await tour.visit(['admin', 'special-days']);
          await tour.tap('Mystery club');
          await tour.tap('Remove');
          await tour.tap('Remove');
          expect(find.text('Change this day'), findsOneWidget);
          await way(tester);
          await tester.pump();
          await tester.pump(wait);
          slow.answered.complete();
          await tour.settle(20);
          expect(find.text('Change this day'), findsNothing);
          expect(find.text('Mystery club'), findsNothing);
          expect(find.text('Add a day'), findsOneWidget);
        });
      });
    }
  }
}
