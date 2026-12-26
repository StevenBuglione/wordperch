import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/reader/changes_elsewhere.dart';
import 'package:wordperch_playground/reader/front/couch/home.dart';
import 'package:wordperch_playground/reader/library_session.dart';

import 'support/couch.dart';
import 'support/front_library.dart';

Map<String, Object?> _book(int id) => {
  ...FrontServer.book(id),
  'coverPath': '',
};

Map<String, Object?> _read(int id, int percent) => {
  ...FrontServer.book(id, status: 'reading', percent: percent),
  'coverPath': '',
  'percent': percent,
};

Map<String, Object?> _home(List<(int, int)> reading) => {
  'featured': _read(reading.first.$1, reading.first.$2),
  'reading': [for (final (id, percent) in reading) _read(id, percent)],
  'books': [for (var id = 20; id < 32; id++) _book(id)],
};

Future<void> _tv(
  WidgetTester tester,
  FrontServer server,
  Future<void> Function(Couch couch, LibrarySession session) body,
) => Couch.app(
  tester,
  replies: {
    '*': (http.BaseRequest asked) => server.call(
      http.Request(
        asked.method,
        Uri.parse('${asked.url}'.replaceFirst('/display/', '/')),
      ),
    ),
  },
  (couch) async =>
      body(couch, tester.widget<CouchHome>(find.byType(CouchHome)).session),
);

Future<void> _news(WidgetTester tester, LibrarySession session) async {
  _count++;
  session.elsewhere.heard('boot-$_count-0');
  await tester.pump(const Duration(seconds: 5));
  await tester.pump(const Duration(seconds: 1));
}

int _count = 0;

(int, int, int, int) _whole(Rect at) =>
    (at.left.round(), at.top.round(), at.right.round(), at.bottom.round());

void main() {
  final books = FrontServer.shelf(40);
  setUp(() => _count = 0);

  void onTv(
    String name,
    FrontServer Function() serves,
    Future<void> Function(Couch couch, LibrarySession session, FrontServer)
    body,
  ) => testWidgets(name, (tester) async {
    ChangesElsewhere.stopwatch = tester.binding.clock.stopwatch;
    addTearDown(() => ChangesElsewhere.stopwatch = Stopwatch.new);
    final server = serves();
    await _tv(tester, server, (couch, session) async {
      await _news(tester, session);
      await body(couch, session, server);
    });
  });

  FrontServer atHome() =>
      FrontServer(books, home: _home([(4, 40), (5, 50), (6, 60), (7, 70)]));
  final later = _home([(7, 71), (4, 40), (5, 50), (6, 60)]);

  onTv('a TV left on Home shows the book read elsewhere', atHome, (
    couch,
    session,
    server,
  ) async {
    final light = (couch.focused, _whole(couch.place));
    server.home = later;
    await _news(couch.tester, session);
    expect((await session.home).featured?.id, '7');
    expect((couch.focused, _whole(couch.place)), light);
  });

  onTv('the book under the light never becomes another one', atHome, (
    couch,
    session,
    server,
  ) async {
    await couch.press(Remote.arrowDown);
    await couch.press(Remote.arrowRight);
    final light = (couch.focused, _whole(couch.place));
    expect(light.$1, startsWith('Tide 5'));
    server.home = later;
    await _news(couch.tester, session);
    await couch.tester.pump(const Duration(minutes: 1));
    expect((couch.focused, _whole(couch.place)), light);
    expect((await session.home).featured?.id, '4');
    await couch.press(Remote.arrowUp);
    await couch.tester.pump(const Duration(seconds: 4));
    expect((await session.home).featured?.id, '7');
  });

  onTv('a page out of sight is read again only when it is shown', atHome, (
    couch,
    session,
    server,
  ) async {
    await couch.menu('Library');
    await couch.menu('Home');
    await couch.tester.pump(const Duration(seconds: 2));
    server.asked.clear();
    await _news(couch.tester, session);
    expect(server.asked, contains('home'));
    expect(server.asked, isNot(contains(startsWith('books added'))));
    expect(server.asked, isNot(contains('series')));
    await couch.menu('Library');
    expect(server.asked, contains('series'));
  });
}
