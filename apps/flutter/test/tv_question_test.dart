import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/pairing.dart';
import 'package:wordperch_playground/reader/devices/connect_tv.dart';
import 'package:wordperch_playground/reader/devices/tv_question.dart';

import 'support/phone_tour.dart';

class _Hall {
  bool asks = false, askFirst = true;
  final heard = <(String, Json)>[];
  int _version = 0;
  String _told = '';

  static http.Response _json(Object body) => http.Response(
    jsonEncode(body),
    200,
    headers: {'content-type': 'application/json'},
  );

  http.Response _hear(http.BaseRequest request) {
    final body = jsonDecode((request as http.Request).body) as Json;
    heard.add((request.url.pathSegments.last, body));
    if (request.url.path.endsWith('/turn')) asks = false;
    if (body['on'] case final bool on) askFirst = on;
    return http.Response('', 204);
  }

  Map<String, Object> get replies => {
    'GET devices/now': () {
      final facts = '$asks $askFirst';
      if (facts != _told) _version++;
      _told = facts;
      return _json({
        'version': 'v-$_version',
        'devices': [
          {
            'deviceId': 'hall',
            'device': 'Hall TV',
            'live': false,
            'asks': asks,
            'askFirst': askFirst,
            'can': <String>[],
            'updatedAt': 1,
          },
        ],
      });
    },
    'PUT devices/hall/turn': _hear,
    'PUT devices/hall/ask-first': _hear,
    'POST pairings/review': {'id': 'pair', 'name': 'Hall TV', 'expiresAt': 1},
    'POST pairings/pair/approve': _hear,
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> phone(
    WidgetTester tester,
    _Hall hall,
    Future<void> Function(PhoneTour tour) body, {
    Size screen = const Size(402, 874),
    double textScale = 1,
  }) => PhoneTour.run(
    tester,
    (tour) async {
      await tour.settle(20);
      await body(tour);
    },
    screen: screen,
    textScale: textScale,
    replies: hall.replies,
  );

  Future<void> hears(PhoneTour tour) async {
    await tour.tester.pump(const Duration(seconds: 31));
    await tour.settle(24);
  }

  testWidgets('a TV that asks is answered on the phone', (tester) async {
    for (final (yes, screen, scale) in [
      (true, const Size(402, 874), 1.0),
      (false, const Size(360, 740), 1.6),
      (true, const Size(874, 402), 1.0),
    ]) {
      final hall = _Hall();
      await phone(tester, hall, screen: screen, textScale: scale, (tour) async {
        expect(find.byType(TvTurnPage), findsNothing);
        hall.asks = true;
        await hears(tour);
        expect(find.byType(TvTurnPage), findsOneWidget);
        expect(find.textContaining('on Hall TV?'), findsOneWidget);
        await tester.tap(find.text(yes ? 'Yes, it’s me' : 'Not now'));
        await tour.settle(24);
        expect(hall.heard.single.$1, 'turn');
        expect(hall.heard.single.$2, {'yes': yes});
        expect(find.byType(TvTurnPage), findsNothing);
      });
    }
  });

  testWidgets('the question goes when it was answered somewhere else', (
    tester,
  ) async {
    final hall = _Hall()..asks = true;
    await phone(tester, hall, (tour) async {
      await hears(tour);
      expect(find.byType(TvTurnPage), findsOneWidget);
      hall.asks = false;
      await hears(tour);
      expect(find.byType(TvTurnPage), findsNothing);
      expect(hall.heard, isEmpty);
    });
  });

  testWidgets('who may switch is said once, where the TV is added', (
    tester,
  ) async {
    for (final asks in [false, true]) {
      final hall = _Hall();
      await phone(tester, hall, (tour) async {
        final context = tester.element(find.byType(Scaffold).first);
        final done = approveTv(context, Pairing(tour.api), 'ABCD2345');
        await tour.settle(24);
        expect(
          find.text('Anyone at this TV can switch to you.'),
          findsOneWidget,
        );
        if (asks) {
          await tester.tap(find.text('Ask on this phone first'));
          await tour.settle(8);
          expect(
            find.text('Anyone at this TV can switch to you.'),
            findsNothing,
          );
        }
        await tester.tap(find.text('Connect'));
        await tour.settle(24);
        expect(await done, isTrue);
        expect(hall.heard.single.$2['askFirst'], asks ? true : null);
      });
    }
  });
}
