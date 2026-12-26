import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/front/home_opening.dart';
import 'package:wordperch_playground/reader/remote_screen.dart';
import 'package:wordperch_playground/reader/wide/opening.dart';

import 'support/phone_tour.dart';

class _Den {
  Json? tv;
  bool reachable = true;
  int version = 0;
  final sent = <String>[];

  void reads(String book, {bool playing = true, String mode = 'focus'}) =>
      _set({
        'deviceId': 'den',
        'device': 'Den TV',
        'live': true,
        'mode': mode,
        'bookId': book,
        'title': 'On the TV',
        'chapter': 'Chapter 4',
        'percent': 40,
        'playing': playing,
        'href': 'chapter-1',
        'offset': 12,
        'can': ['open', 'back', 'forward', 'mode'],
      });
  void off() => _set({'deviceId': 'den', 'device': 'Den TV', 'live': false});
  void _set(Json next) {
    tv = next;
    version++;
  }

  Map<String, Object> get replies => {
    'GET devices/now': () {
      if (!reachable) throw http.ClientException('no network');
      return http.Response(
        jsonEncode({
          'version': 'v-$version',
          'devices': [?tv],
        }),
        200,
        headers: {'content-type': 'application/json'},
      );
    },
    'POST devices/den/commands': (http.BaseRequest request) {
      final body = jsonDecode((request as http.Request).body) as Json;
      sent.add('${body['action']}');
      return http.Response('', 202);
    },
  };
}

const _windows = [Size(402, 874), Size(834, 1194), Size(1440, 900)];

final Finder _opening = find.byWidgetPredicate(
  (part) => part is HomeOpening || part is WideOpening,
);

String _book(WidgetTester tester) => switch (tester.widget(_opening)) {
  HomeOpening(:final book) || WideOpening(:final book) => book.id,
  _ => throw StateError('Home has no book'),
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  void home(
    String name,
    Future<void> Function(PhoneTour tour, _Den den, String book) body, {
    double textScale = 1,
  }) {
    for (final window in _windows) {
      testWidgets('$name at $window', (tester) async {
        final den = _Den()..off();
        await PhoneTour.run(
          tester,
          (tour) async {
            final book = _book(tester);
            expect(find.text('Continue here'), findsNothing);
            den.reads(book);
            await tester.pump(const Duration(seconds: 16));
            await tour.settle();
            await body(tour, den, book);
          },
          screen: window,
          textScale: textScale,
          replies: den.replies,
        );
      });
    }
  }

  Finder remote() => find.bySemanticsLabel('Remote for Den TV');

  home('Home says the book is on the TV and offers the remote', (
    tour,
    den,
    book,
  ) async {
    expect(find.text('Reading on Den TV'), findsOneWidget);
    expect(find.text('Continue here'), findsOneWidget);
    for (final (playing, mode, said) in [
      (true, 'listen', 'Listening on Den TV'),
      (false, 'listen', 'Paused on Den TV'),
      (false, 'focus', 'Paused on Den TV'),
    ]) {
      den.reads(book, playing: playing, mode: mode);
      await tour.tester.pump(const Duration(seconds: 16));
      await tour.settle();
      expect(find.text(said), findsOneWidget, reason: '$mode $playing');
    }
    await tour.tester.tap(remote());
    await tour.settle(20);
    expect(find.byType(RemoteScreen), findsOneWidget);
  });

  home('going on here pauses the TV and opens the book', (
    tour,
    den,
    book,
  ) async {
    await tour.tester.tap(find.text('Continue here'));
    await tour.settle(20);
    expect(den.sent, ['pause']);
    expect(_opening.hitTestable(), findsNothing);
  });

  home('a TV that went off leaves Home as it was', (tour, den, book) async {
    den.off();
    await tour.tester.pump(const Duration(seconds: 16));
    await tour.settle();
    expect(find.text('Reading on Den TV'), findsNothing);
    expect(remote(), findsNothing);
  });

  home('no word from the server within one wait: no remote either', (
    tour,
    den,
    book,
  ) async {
    den.reachable = false;
    await tour.tester.pump(const Duration(seconds: 16));
    await tour.tester.pump(const Duration(seconds: 9));
    await tour.settle();
    expect(find.text('Continue here'), findsNothing);
    expect(remote(), findsNothing);
    den
      ..reachable = true
      ..reads(book);
    await tour.tester.pump(const Duration(seconds: 16));
    await tour.settle();
    expect(find.text('Continue here'), findsOneWidget);
  });

  home('very large text keeps both, one under the other', textScale: 3, (
    tour,
    den,
    book,
  ) async {
    expect(find.text('Continue here'), findsOneWidget);
    expect(remote(), findsOneWidget);
    expect(tour.tester.takeException(), isNull);
  });
}
