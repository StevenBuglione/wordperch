import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/remote/offer_card.dart';
import 'package:wordperch_playground/reader/remote/pad.dart';
import 'package:wordperch_playground/reader/remote/where.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';

import 'support/phone_tour.dart';

const _able = ['open', 'show', 'key'];

Json _tv({
  String id = 'den',
  String name = 'Den TV',
  bool reads = false,
  Json extra = const {},
}) => {
  'deviceId': id,
  'device': name,
  'live': true,
  'mode': reads ? 'focus' : 'home',
  'bookId': reads ? '1' : null,
  'title': reads ? 'Salt Roads' : null,
  'chapter': reads ? 'Chapter 4' : null,
  'playing': reads,
  'can': [
    ..._able,
    if (reads) ...['settle', 'back', 'forward', 'mode', 'bookmark'],
  ],
  ...extra,
};

class _House {
  _House(this.tvs);
  List<Json> tvs;
  final sent = <String>[];
  int _version = 0;
  List<Json>? _told;

  Map<String, Object> get replies => {
    'GET devices/now': () {
      if (!identical(_told, tvs)) _version++;
      _told = tvs;
      return http.Response(
        jsonEncode({'version': 'v-$_version', 'devices': tvs}),
        200,
        headers: {'content-type': 'application/json'},
      );
    },
    for (final id in ['den', 'attic'])
      'POST devices/$id/commands': (http.BaseRequest request) {
        final body = jsonDecode((request as http.Request).body) as Json;
        sent.add('$id ${body['action']}');
        return http.Response('', 202);
      },
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> phone(
    WidgetTester tester,
    _House house,
    Future<void> Function(PhoneTour tour) body, {
    double textScale = 1,
  }) => PhoneTour.run(
    tester,
    body,
    screen: const Size(402, 874),
    textScale: textScale,
    replies: house.replies,
  );

  Future<void> ask(PhoneTour tour, String words) async {
    final field = find.descendant(
      of: find.byType(Composer),
      matching: find.byType(TextField),
    );
    await tour.tester.tap(field.first);
    await tour.settle(6);
    await tour.tester.enterText(field.first, words);
    await tour.settle(6);
    await tour.tester.tap(find.bySemanticsLabel('Send').first);
    await tour.settle(20);
  }

  testWidgets('the bar says its book is on the TV, plays and pauses it there', (
    tester,
  ) async {
    final house = _House([_tv(reads: true)]);
    await phone(tester, house, (tour) async {
      final strip = find.byType(ResumeStrip);
      expect(strip, findsOneWidget);
      expect(find.text('Den TV · Chapter 4'), findsOneWidget);
      await tester.tap(
        find.descendant(
          of: strip,
          matching: find.bySemanticsLabel('Pause on Den TV'),
        ),
      );
      await tour.settle(6);
      expect(house.sent, ['den pause']);
      await tester.tap(find.text('Salt Roads').hitTestable().last);
      await tour.settle(20);
      expect(find.byType(RemoteScreen), findsOneWidget);
    });
  });

  testWidgets('a TV that is only on is a quiet sign in the bar', (
    tester,
  ) async {
    final house = _House([_tv()]);
    await phone(tester, house, (tour) async {
      await tour.tap('Library');
      await tour.settle(20);
      expect(find.byType(ResumeStrip), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('With your TV').hitTestable());
      await tour.settle(20);
      expect(find.byType(RemoteScreen), findsOneWidget);
      expect(find.byType(RemotePad), findsOneWidget);
      await tester.ensureVisible(find.bySemanticsLabel('Down'));
      await tester.tap(find.bySemanticsLabel('Down'));
      await tour.settle(6);
      expect(house.sent, ['den key:down']);
    });
  });

  testWidgets('large text keeps the sign of the TV in the bar', (tester) async {
    await phone(tester, _House([_tv(reads: true)]), textScale: 2, (tour) async {
      await tour.tap('Library');
      await tour.settle(20);
      final strip = find.byType(ResumeStrip);
      Finder sign(IconData icon) => find.descendant(
        of: strip,
        matching: find.byWidgetPredicate(
          (it) => it is WpGlyph && it.icon == icon,
        ),
      );
      expect(sign(Icons.tv), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });

  testWidgets('no TV leaves the bar as it was', (tester) async {
    await phone(tester, _House([]), (tour) async {
      await tour.tap('Library');
      await tour.settle(20);
      expect(find.bySemanticsLabel('With your TV'), findsNothing);
      expect(find.byType(OfferCard), findsNothing);
    });
  });

  testWidgets('a question goes to the TV, and one tap keeps the next here', (
    tester,
  ) async {
    final house = _House([_tv(reads: true)]);
    await phone(tester, house, (tour) async {
      await tester.tap(find.text('Salt Roads').hitTestable().last);
      await tour.settle(24);
      expect(find.byType(AnswerWhere), findsOneWidget);
      await ask(tour, 'Who keeps the lamp?');
      expect(house.sent, [startsWith('den show:')]);
      expect(find.byType(RemoteScreen), findsOneWidget);
      house.sent.clear();
      await tester.tap(find.bySemanticsLabel('Only on this phone'));
      await tour.settle(6);
      expect(house.sent, ['den show:none']);
      house.sent.clear();
      await tour.settle(40);
      await ask(tour, 'And who took it?');
      expect(house.sent, isNot(contains(startsWith('den show:'))));
      expect(house.sent, contains('den pause'));
    });
  });

  testWidgets(
    'what the TV hands over floats above the book and can be put off',
    (tester) async {
      final house = _House([
        _tv(
          extra: {
            'handoff': {
              'id': 'h-1',
              'kind': 'list',
              'bookId': '1',
              'title': 'Salt Roads',
            },
          },
        ),
      ]);
      await phone(tester, house, (tour) async {
        expect(find.text('Add to list'), findsOneWidget);
        await tester.tap(find.bySemanticsLabel('Not now'));
        await tour.settle(10);
        expect(find.text('Add to list'), findsNothing);
        expect(house.sent, isEmpty);
      });
      await phone(tester, house, (tour) async {
        await tester.tap(find.text('Add to list'));
        await tour.settle(24);
        expect(house.sent, ['den took:h-1']);
        expect(find.byType(OfferCard), findsNothing);
      });
    },
  );

  testWidgets('with two TVs each command goes to the one that is chosen', (
    tester,
  ) async {
    final house = _House([
      _tv(),
      _tv(id: 'attic', name: 'Attic TV', reads: true),
    ]);
    await phone(tester, house, (tour) async {
      expect(find.text('Attic TV · Chapter 4'), findsOneWidget);
      await tester.tap(find.text('Salt Roads').hitTestable().last);
      await tour.settle(20);
      await tester.tap(find.bySemanticsLabel('Pause').hitTestable());
      await tour.settle(6);
      expect(house.sent, ['attic pause']);
      await tester.tap(find.text('Attic TV').hitTestable().first);
      await tour.settle(20);
      await tester.tap(find.text('Den TV').hitTestable().last);
      await tour.settle(20);
      expect(find.text('No book open'), findsOneWidget);
      await tester.tap(find.bySemanticsLabel('Down').hitTestable());
      await tour.settle(6);
      expect(house.sent, ['attic pause', 'den key:down']);
    });
  });

  testWidgets('a chat chosen on the TV makes the phone its input', (
    tester,
  ) async {
    Json offers(String id) => _tv(
      extra: {
        'handoff': {'id': id, 'kind': 'chat', 'bookId': '1'},
      },
    );
    final house = _House([offers('h-1')]);
    await phone(tester, house, (tour) async {
      expect(find.byType(RemoteScreen), findsNothing);
      await tester.tap(find.text('Talk or type here'));
      await tour.settle(24);
      expect(find.byType(RemoteScreen), findsOneWidget);
      expect(find.text('Talk or type here'), findsNothing);
      expect(house.sent, ['den took:h-1']);
      await ask(tour, 'Who keeps the lamp?');
      expect(house.sent.last, startsWith('den show:'));
      await tester.tap(find.bySemanticsLabel('Only on this phone'));
      await tour.settle(6);
      house
        ..sent.clear()
        ..tvs = [offers('h-2')];
      await tester.pump(const Duration(seconds: 16));
      await tour.settle(24);
      expect(house.sent, ['den took:h-2']);
      await ask(tour, 'And who took it?');
      expect(house.sent.last, startsWith('den show:'));
    });
  });

  testWidgets('an older server or TV keeps the page as it was', (tester) async {
    final house = _House([
      _tv(
        reads: true,
        extra: {
          'can': <String>['open', 'settle', 'back'],
        },
      ),
    ]);
    await phone(tester, house, (tour) async {
      await tester.tap(find.text('Salt Roads').hitTestable().last);
      await tour.settle(24);
      expect(find.byType(RemoteScreen), findsOneWidget);
      expect(find.byType(AnswerWhere), findsNothing);
      expect(find.bySemanticsLabel('Remote'), findsNothing);
    });
  });

  testWidgets('large text fits on the page with a TV that is on', (
    tester,
  ) async {
    final house = _House([_tv(name: 'The long living room television')]);
    await phone(tester, house, textScale: 2, (tour) async {
      await tour.tap('Library');
      await tour.settle(20);
      await tester.tap(find.bySemanticsLabel('With your TV').hitTestable());
      await tour.settle(20);
      expect(find.byType(RemoteScreen), findsOneWidget);
      expect(tester.takeException(), isNull);
    });
  });
}
