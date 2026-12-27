import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/devices.dart';
import 'package:wordperch_playground/data/pairing.dart';
import 'package:wordperch_playground/reader/devices/connect_tv.dart';
import 'package:wordperch_playground/reader/devices/phone_device.dart';
import 'package:wordperch_playground/reader/devices/phone_devices.dart';
import 'package:wordperch_playground/reader/devices/tv_question.dart';
import 'package:wordperch_playground/reader/settings/fresh.dart';
import 'package:wordperch_playground/reader/settings/item.dart';

import 'support/phone_tour.dart';

class _Hall {
  bool asks = false, askFirst = true, live = false;
  bool? ai = true, startsOn, byUse, startsByUse;
  List<String> tvs = ['Hall TV'];
  int lists = 0;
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
    if (body['on'] case final bool on) {
      request.url.path.endsWith('/ai') ? ai = on : askFirst = on;
      if (body['byUse'] case final bool also) byUse = also;
    }
    return http.Response('', 204);
  }

  Map<String, Object> get replies => {
    'GET devices/now': () {
      final facts = '$asks $askFirst $ai $byUse $live ${tvs.isEmpty}';
      if (facts != _told) _version++;
      _told = facts;
      return _json({
        'version': 'v-$_version',
        'devices': [
          if (tvs.isNotEmpty)
            {
              'deviceId': 'hall',
              'device': 'Hall TV',
              'live': live,
              'asks': asks,
              'askFirst': askFirst,
              'ai': ?ai,
              'aiByUse': ?byUse,
              'can': <String>[],
              'updatedAt': 1,
            },
        ],
      });
    },
    'GET me/devices': () {
      lists++;
      return _json({
        'passwordToSignOutOthers': false,
        'devices': [
          for (final (at, name) in tvs.indexed)
            {
              'id': 'tv-$at',
              'name': name,
              'kind': 'tv',
              'lastActiveAt': DateTime.now().millisecondsSinceEpoch ~/ 1000,
              'current': false,
            },
        ],
      });
    },
    'PUT devices/hall/turn': _hear,
    'PUT devices/hall/ask-first': _hear,
    'PUT devices/hall/ai': _hear,
    'POST pairings/review': {
      'id': 'pair',
      'name': 'Hall TV',
      'expiresAt': 1,
      'ai': ?startsOn,
      'aiByUse': ?startsByUse,
    },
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

  testWidgets('an open list of devices follows the TVs by itself', (
    tester,
  ) async {
    final hall = _Hall()..tvs = ['Hall TV', 'Attic TV'];
    await phone(tester, hall, (tour) async {
      final session = tour.session;
      final page = MaterialPageRoute<void>(
        builder: (_) => PhoneDevices(session),
      );
      final context = tester.element(find.byType(Scaffold).first);
      unawaited(Navigator.of(context, rootNavigator: true).push(page));
      await tour.settle(24);
      expect(find.text('Attic TV'), findsOneWidget);

      hall
        ..tvs = ['Hall TV']
        ..live = true;
      final before = hall.lists;
      await tester.pump(const Duration(seconds: 16));
      await tour.settle(12);
      expect(find.text('Attic TV'), findsNothing);
      expect(find.text('Hall TV'), findsOneWidget);
      expect(hall.lists, before + 1, reason: 'the TV said so, not the clock');

      hall.tvs = ['Hall TV', 'Den TV'];
      await tester.pump(FreshScope.pause);
      await tour.settle(12);
      expect(find.text('Den TV'), findsOneWidget);
    });
  });

  testWidgets('a reader’s first TV is listed at once and can ask them', (
    tester,
  ) async {
    final hall = _Hall()..tvs = [];
    await phone(tester, hall, (tour) async {
      final session = tour.session;
      final context = tester.element(find.byType(Scaffold).first);
      await tester.pump(const Duration(seconds: 16));
      unawaited(
        Navigator.of(context, rootNavigator: true).push(
          MaterialPageRoute<void>(
            builder: (_) => PhoneDevices(session, initialCode: 'ABCD2345'),
          ),
        ),
      );
      await tour.settle(30);
      await tester.tap(find.text('Connect'));
      hall.live = true;
      await tour.settle(6);
      hall.tvs = ['Hall TV'];
      await tour.settle(40);
      expect(find.text('Hall TV'), findsOneWidget);

      hall.asks = true;
      await hears(tour);
      expect(find.byType(TvTurnPage), findsOneWidget);
    });
  });

  testWidgets('an open phone is asked by a first TV added somewhere else', (
    tester,
  ) async {
    final hall = _Hall()..tvs = [];
    await phone(tester, hall, (tour) async {
      await tester.pump(const Duration(minutes: 2));
      await tour.settle(8);
      expect(find.byType(TvTurnPage), findsNothing);
      hall
        ..tvs = ['Hall TV']
        ..asks = true;
      await hears(tour);
      expect(find.byType(TvTurnPage), findsOneWidget);
      await tester.tap(find.text('Yes, it’s me'));
      await tour.settle(24);
      expect(hall.heard.single.$2, {'yes': true});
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

  testWidgets('a yes to a TV says whether it may use your AI', (tester) async {
    const off =
        'This TV can’t use your AI account. You can turn this on later under Devices.';
    for (final (start, flips, sent) in [
      (true, false, true),
      (true, true, false),
      (false, false, false),
      (false, true, true),
      (null, false, null),
    ]) {
      final hall = _Hall()..startsOn = start;
      await phone(tester, hall, (tour) async {
        final context = tester.element(find.byType(Scaffold).first);
        final done = approveTv(context, Pairing(tour.api), 'ABCD2345');
        await tour.settle(24);
        final shown = start == null ? findsNothing : findsOneWidget;
        expect(find.text('Use my AI on this TV'), shown);
        expect(find.text(off), start == false ? findsOneWidget : findsNothing);
        if (flips) {
          await tester.tap(find.text('Use my AI on this TV'));
          await tour.settle(8);
          expect(find.text(off), start! ? findsOneWidget : findsNothing);
        }
        await tester.ensureVisible(find.text('Connect'));
        await tester.tap(find.text('Connect'));
        await tour.settle(24);
        expect(await done, isTrue);
        final said = hall.heard.single.$2;
        expect(said['ai'], sent);
        expect(said.containsKey('ai'), start != null, reason: 'older server');
      });
    }
  });

  testWidgets('a TV’s page turns your AI on and off there', (tester) async {
    const label = 'Use my AI on this TV';
    for (final ai in [true, false, null]) {
      final hall = _Hall()
        ..live = true
        ..ai = ai;
      await phone(tester, hall, (tour) async {
        final context = tester.element(find.byType(Scaffold).first);
        unawaited(
          Navigator.of(context, rootNavigator: true).push(
            MaterialPageRoute<void>(
              builder: (_) => PhoneDevice(
                tour.session,
                const SignedInDevice(
                  id: 'hall',
                  name_: 'Hall TV',
                  kind: SignedInDeviceKind.tv,
                  current: false,
                ),
              ),
            ),
          ),
        );
        await tour.settle(24);
        if (ai == null) return expect(find.text(label), findsNothing);
        bool on() => tester
            .widget<SettingsSwitch>(find.widgetWithText(SettingsSwitch, label))
            .value;
        expect(on(), ai);
        await tester.tap(find.text(label));
        await tour.settle(24);
        expect(hall.heard.single.$1, 'ai');
        expect(hall.heard.single.$2, {'on': !ai});
        expect(on(), !ai);
      });
    }
  });

  testWidgets('what costs money takes a second yes, on the sheet and later', (
    tester,
  ) async {
    const first = 'Use my AI on this TV', second = 'Also what I pay for by use';
    final costs = find.textContaining('costs you money');
    final hall = _Hall()
      ..live = true
      ..startsOn = false
      ..startsByUse = false;
    await phone(tester, hall, (tour) async {
      final context = tester.element(find.byType(Scaffold).first);
      final done = approveTv(context, Pairing(tour.api), 'ABCD2345');
      await tour.settle(24);
      expect(find.text(second), findsNothing, reason: 'the first one is off');
      await tester.tap(find.text(first));
      await tour.settle(8);
      bool on(String label) => tester
          .widget<SettingsSwitch>(find.widgetWithText(SettingsSwitch, label))
          .value;
      expect(on(second), isFalse);
      expect(costs, findsOneWidget);
      await tester.ensureVisible(find.text('Connect'));
      await tester.tap(find.text('Connect'));
      await tour.settle(24);
      expect(await done, isTrue);
      final said = hall.heard.single.$2;
      expect((said['ai'], said['aiByUse']), (true, false));

      hall
        ..byUse = false
        ..heard.clear();
      await hears(tour);
      unawaited(
        Navigator.of(context, rootNavigator: true).push(
          MaterialPageRoute<void>(
            builder: (_) => PhoneDevice(
              tour.session,
              const SignedInDevice(
                id: 'hall',
                name_: 'Hall TV',
                kind: SignedInDeviceKind.tv,
                current: false,
              ),
            ),
          ),
        ),
      );
      await tour.settle(24);
      expect((on(first), on(second)), (true, false));
      expect(costs, findsOneWidget);
      await tester.tap(find.text(second));
      await tour.settle(24);
      expect(hall.heard.single.$2, {'on': true, 'byUse': true});
      expect(on(second), isTrue);
      await tester.tap(find.text(first));
      await tour.settle(24);
      expect(hall.heard.last.$2, {'on': false});
      expect(find.text(second), findsNothing);
    });
  });
}
