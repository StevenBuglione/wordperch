import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/ui/couch/big_letter.dart';

import 'support/couch.dart';
import 'support/front_library.dart';

class _Titles {
  _Titles({this.letters = true, this.refuses = false})
    : books = [
        for (final (i, letter) in _marks.indexed)
          for (var n = 0; n < 315; n++)
            FrontServer.book(
              i * 315 + n + 1,
              title: '$letter${'$n'.padLeft(3, '0')}de',
            ),
      ];
  static const _marks = [
    ...['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J'],
    ...['K', 'L', 'M', 'N', 'O', 'P', 'R', 'S', 'T', 'W'],
  ];
  static const _size = 60;

  final bool letters, refuses;
  final List<Map<String, Object?>> books;
  final asked = <Map<String, String>>[];
  late final _front = FrontServer(books);

  http.Response? call(http.BaseRequest request) {
    final query = request.url.queryParameters;
    if (!request.url.path.endsWith('/books') || query['sort'] != 'title') {
      return _front.call(request);
    }
    asked.add(query);
    if (refuses && query.containsKey('letters')) {
      return http.Response(jsonEncode({'code': 'invalid_query'}), 400);
    }
    final from = int.parse(query['cursor'] ?? query['at'] ?? '0');
    final to = (from + _size).clamp(0, books.length);
    return http.Response(
      jsonEncode({
        'books': books.sublist(from, to),
        'libraries': ['Books'],
        'total': books.length,
        'counts': {
          'all': books.length,
          'reading': 0,
          'unread': books.length,
          'finished': 0,
        },
        if (to < books.length) 'nextCursor': '$to',
        if (letters && query['letters'] == 'true')
          'letters': [
            for (final (i, letter) in _marks.indexed)
              {'letter': letter, 'at': i * 315},
          ],
      }),
      200,
      headers: {'content-type': 'application/json'},
    );
  }
}

Future<void> _all(
  WidgetTester tester,
  _Titles server,
  Future<void> Function(Couch couch) body,
) => Couch.app(tester, replies: {'*': server.call}, (couch) async {
  await couch.back();
  await couch.along(Remote.arrowDown, 'Library');
  await couch.press(Remote.select);
  await couch.settle();
  await couch.along(Remote.arrowDown, 'All Books');
  await couch.press(Remote.arrowRight);
  await couch.settle();
  await body(couch);
});

Future<void> _hold(WidgetTester tester, Remote key, int milliseconds) async {
  await tester.sendKeyDownEvent(key, platform: 'android');
  for (var gone = 0; gone < milliseconds; gone += 50) {
    await tester.pump(const Duration(milliseconds: 50));
    await tester.sendKeyRepeatEvent(key, platform: 'android');
  }
  await tester.pump();
}

String? _letter(WidgetTester tester) =>
    tester.widget<CouchBigLetter>(find.byType(CouchBigLetter)).letter.value;

void main() {
  testWidgets('a long hold in All Books lands on a letter far away', (
    tester,
  ) async {
    final server = _Titles();
    await _all(tester, server, (couch) async {
      expect(couch.focused, startsWith('A000de'));
      final before = server.asked.length;
      await _hold(tester, Remote.arrowDown, 3600);
      expect(server.asked.length - before, lessThanOrEqualTo(1));
      final letter = _letter(tester)!;
      expect(_Titles._marks.indexOf(letter), greaterThan(8));
      await tester.sendKeyUpEvent(Remote.arrowDown, platform: 'android');
      await couch.settle();
      expect(couch.focused, startsWith('${letter}000de'));
      expect(server.asked.length - before, lessThanOrEqualTo(6));
      await couch.press(Remote.arrowUp);
      await couch.settle();
      final above = _Titles._marks[_Titles._marks.indexOf(letter) - 1];
      expect(couch.focused, startsWith('${above}3'));
    });
  });

  testWidgets('channel down goes letter by letter in All Books', (
    tester,
  ) async {
    await _all(tester, _Titles(), (couch) async {
      await couch.press(Remote.channelDown);
      expect(_letter(tester), 'B');
      await couch.press(Remote.channelDown);
      await couch.settle();
      expect(couch.focused, startsWith('C000de'));
      await couch.press(Remote.channelUp);
      await couch.settle();
      expect(couch.focused, startsWith('B000de'));
    });
  });

  for (final (what, server) in [
    ('has no letters yet', _Titles(letters: false)),
    ('does not know letters', _Titles(refuses: true)),
  ]) {
    testWidgets('a server that $what still shows and scrolls the books', (
      tester,
    ) async {
      await _all(tester, server, (couch) async {
        expect(couch.focused, startsWith('A000de'));
        await _hold(tester, Remote.arrowDown, 2500);
        expect(_letter(tester), isNull);
        expect(couch.lit, hasLength(1));
        await tester.sendKeyUpEvent(Remote.arrowDown, platform: 'android');
        await couch.settle();
        expect(couch.focused, startsWith('A'));
        expect(couch.focused, isNot(startsWith('A000de')));
        expect(server.asked.where((q) => q.containsKey('at')), isEmpty);
      });
    });
  }
}
