import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/couch/home.dart';
import 'package:wordperch_playground/reader/front/home_page.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/shelves.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _own = 'Winter evenings';
const _phone = Size(402, 874), _wide = Size(1440, 900);
const _tablet = Size(834, 1194), _tv = Size(1920, 1080);

Map<String, Object?> _book(int id, {int percent = 0}) => {
  ...FrontServer.book(
    id,
    words: 50000,
    percent: percent,
    status: percent > 0 ? 'reading' : 'unread',
  ),
  'coverPath': '/x',
};

List<Map<String, Object?>> _books(int from, int count) => [
  for (var i = from; i < from + count; i++) _book(i),
];

class _Late {
  _Late(this.shelves, this.week);
  Duration shelves, week;
  bool broken = false;
  final server = FrontServer(
    FrontServer.shelf(40),
    minutes: const [0, 22, 48, 74, 0, 18, 31],
    home: {
      'featured': _book(1, percent: 37),
      'reading': [_book(1, percent: 37)],
      'books': _books(1, 40),
      'upNext': _books(22, 6),
      'shelves': [
        for (final (i, id) in const ['short', 'authors', 'because'].indexed)
          {
            'id': id,
            'title': 'Row $id',
            'why': '',
            'lead': false,
            'books': _books(4 + i * 6, 6),
          },
      ],
    },
  );

  http.Response _json(Object value) => http.Response(
    jsonEncode(value),
    200,
    headers: {'content-type': 'application/json'},
  );

  Future<http.Response?> answer(http.BaseRequest request) async {
    final url = request.url;
    final path = url.path.replaceFirst('/api/v2/display/', '/api/v2/');
    final asked = http.Request(request.method, url.replace(path: path));
    final shelf = path.endsWith('/me/shelves/winter/books');
    final wait = path.endsWith('/me/shelves') || shelf
        ? shelves
        : path.endsWith('/me/stats')
        ? week
        : null;
    if (wait == null) return server.call(asked);
    await Future<void>.delayed(wait);
    if (broken) return http.Response('{"code":"unavailable"}', 503);
    if (shelf) return _json({'books': _books(30, 6), 'total': 6});
    return path.endsWith('/me/shelves')
        ? _json({
            'mine': [
              {'id': 'winter', 'name': _own, 'home': true, 'books': 6},
            ],
            'shared': <Object>[],
          })
        : server.call(asked);
  }
}

class _Frames {
  _Frames(this.tester, this.screen);
  final WidgetTester tester;
  final Size screen;
  final moved = <String>{};
  Map<String, double> _before = {};
  double? _at;
  bool _ended = false, resting = true;

  static const _headings = [
    _own,
    'Up next',
    'Row authors',
    'Row because',
    'Finish one tonight',
  ];

  Map<String, double> _seen() => {
    for (final heading in _headings)
      if (find.text(heading).evaluate().isNotEmpty)
        if (tester.getTopLeft(find.text(heading).first).dy case final top
            when top < screen.height)
          heading: top,
  };

  void watch() => tester.binding.addPostFrameCallback((_) {
    if (_ended) return;
    if (_page(tester) case final scroll?) {
      final now = _seen(), at = scroll.position.pixels;
      if (at == _at) {
        for (final MapEntry(:key, :value) in now.entries) {
          final before = _before[key];
          if (before == null || (before - value).abs() > .5) {
            moved.add('$key from $before to $value');
          }
        }
      }
      _before = now;
      _at = at;
    }
    watch();
  });

  void end() => _ended = true;
}

ScrollableState? _page(WidgetTester tester) {
  final home = find.byWidgetPredicate(
    (one) => one is FrontHome || one is CouchHome,
  );
  if (home.evaluate().isEmpty) return null;
  final down = find.descendant(
    of: home,
    matching: find.byWidgetPredicate(
      (one) => one is Scrollable && one.axis == Axis.vertical,
    ),
  );
  return down.evaluate().isEmpty
      ? null
      : tester.state<ScrollableState>(down.first);
}

void _home(
  String name,
  _Late Function() made,
  Size screen,
  Future<void> Function(PhoneTour tour, _Late late, _Frames frames) body,
) => testWidgets(name, (tester) async {
  final late = made(), tv = screen == _tv;
  final frames = _Frames(tester, screen);
  await PhoneTour.run(
    tester,
    (tour) async {
      try {
        await tour.settle(40);
        await body(tour, late, frames);
      } finally {
        frames.end();
      }
    },
    screen: screen,
    edges: tv ? FakeViewPadding.zero : null,
    tv: tv,
    around: (app, _) {
      frames.watch();
      return app;
    },
    replies: {'*': late.answer},
  );
});

LibrarySession _session(WidgetTester tester) => tester
    .widget<DiscoveryView>(find.byType(DiscoveryView, skipOffstage: false))
    .session;

Future<void> _to(PhoneTour tour, double at) async {
  _page(tour.tester)!.position.jumpTo(at);
  await tour.settle(6);
}

Future<double> _find(PhoneTour tour, Finder what) async {
  final scroll = _page(tour.tester)!.position;
  for (var at = 0.0; ; at += 200) {
    await _to(tour, at.clamp(0, scroll.maxScrollExtent));
    if (what.evaluate().isNotEmpty) return scroll.pixels;
    if (at > scroll.maxScrollExtent) fail('not on Home: $what');
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen, below) in [
    ('phone', _phone, true),
    ('tablet', _tablet, false),
    ('wide', _wide, false),
    ('TV', _tv, true),
  ]) {
    _home(
      '$name: Home comes with the reader’s own shelves and the week',
      () => _Late(
        const Duration(milliseconds: 200),
        const Duration(milliseconds: 600),
      ),
      screen,
      (tour, late, frames) async {
        expect(frames.moved, isEmpty);
        await _find(tour, find.text(_own));
        await _find(tour, find.textContaining('3 h 13 min'));
        expect(frames.moved, isEmpty);
      },
    );

    _home(
      '$name: a shelf that comes late goes in ${below ? 'below the screen' : 'with the next Home'}',
      () => _Late(const Duration(seconds: 3), const Duration(seconds: 3)),
      screen,
      (tour, late, frames) async {
        await tour.tester.pump(const Duration(seconds: 8));
        await tour.settle(10);
        expect(frames.moved, isEmpty);
        if (!below) {
          expect(find.text(_own), findsNothing);
          late
            ..shelves = Duration.zero
            ..week = Duration.zero;
          tour.start(_session(tour.tester).lookAgain());
          await tour.settle(20);
          frames.moved.clear();
        }
        await _find(tour, find.text(_own));
        await _find(tour, find.textContaining('3 h 13 min'));
        expect(frames.moved, isEmpty);
      },
    );
  }

  _home(
    'a shelf doesn’t push in where someone is reading',
    () => _Late(const Duration(seconds: 15), const Duration(seconds: 15)),
    _phone,
    (tour, late, frames) async {
      final row = find.text('Finish one tonight');
      final at = await _find(tour, row);
      await _to(tour, at + tour.tester.getTopLeft(row).dy - 300);
      await tour.tester.pump(const Duration(seconds: 32));
      await tour.settle(10);
      expect(frames.moved, isEmpty);
      expect(find.text(_own), findsNothing);
      expect(tour.tester.getTopLeft(row).dy, closeTo(300, 1));
      await _to(tour, 0);
      await _find(tour, find.text(_own));
    },
  );

  _home(
    'Home comes without them when they can’t be read',
    () => _Late(Duration.zero, Duration.zero)..broken = true,
    _phone,
    (tour, late, frames) async {
      expect(find.byType(FrontHome), findsOneWidget);
      await _to(tour, _page(tour.tester)!.position.maxScrollExtent);
      expect(find.text(_own), findsNothing);
    },
  );
}
