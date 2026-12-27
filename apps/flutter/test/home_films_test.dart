import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/couch/home.dart';
import 'package:wordperch_playground/reader/front/home_page.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/shelves.dart';

import 'support/films.dart';
import 'support/phone_tour.dart';

const _row = 'Continue Watching';
const _phone = Size(402, 874), _wide = Size(1440, 900);
const _tv = Size(1920, 1080);

class _Late {
  _Late(this.shelf, this.going);
  Duration shelf, going;
  bool broken = false;
  final server = FilmServer();

  Future<http.Response?> answer(http.BaseRequest request) async {
    final path = request.url.path;
    final wait = path.endsWith('/me/video/continue')
        ? going
        : path.endsWith('/me/video')
        ? shelf
        : null;
    if (wait != null) {
      await Future<void>.delayed(wait);
      if (broken) return http.Response('{"code":"unavailable"}', 503);
    }
    return server.answer(request);
  }
}

class _Frames {
  _Frames(this.tester);
  final WidgetTester tester;
  final seen = <double?>[];
  bool _ended = false;

  void watch() => tester.binding.addPostFrameCallback((_) {
    if (_ended) return;
    final home = find.byWidgetPredicate(
      (one) => one is FrontHome || one is CouchHome,
    );
    if (home.evaluate().isNotEmpty) {
      final row = find.text(_row);
      seen.add(row.evaluate().isEmpty ? null : tester.getTopLeft(row).dy);
    }
    watch();
  });

  void end() => _ended = true;
}

void _home(
  String name,
  _Late Function() made,
  Future<void> Function(PhoneTour tour, _Late films, _Frames frames) body, {
  Size screen = _phone,
}) => testWidgets(name, (tester) async {
  final films = made(), tv = screen == _tv;
  final frames = _Frames(tester);
  await PhoneTour.run(
    tester,
    (tour) async {
      try {
        await tour.settle(40);
        await body(tour, films, frames);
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
    replies: {'*': films.answer},
  );
});

LibrarySession _session(WidgetTester tester) => tester
    .widget<DiscoveryView>(find.byType(DiscoveryView, skipOffstage: false))
    .session;

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen) in [
    ('phone', _phone),
    ('wide', _wide),
    ('TV', _tv),
  ]) {
    _home(
      '$name: Home comes with the films in it, and nothing moves afterwards',
      () => _Late(
        const Duration(milliseconds: 300),
        const Duration(milliseconds: 600),
      ),
      screen: screen,
      (tour, films, frames) async {
        expect(frames.seen, isNotEmpty);
        expect(frames.seen, everyElement(frames.seen.last));
        expect(frames.seen.last, isNotNull);
      },
    );

    _home(
      '$name: a film answer that takes too long waits for the next Home',
      () => _Late(const Duration(seconds: 4), Duration.zero),
      screen: screen,
      (tour, films, frames) async {
        await tour.tester.pump(const Duration(seconds: 5));
        await tour.settle();
        expect(frames.seen, isNotEmpty);
        expect(frames.seen, everyElement(isNull));
        expect(_session(tour.tester).films.going, isNotEmpty);
        films.shelf = Duration.zero;
        await _session(tour.tester).lookAgain();
        await tour.settle();
        expect(find.text(_row), findsOneWidget);
      },
    );
  }

  _home(
    'Home comes without films when they can’t be read',
    () => _Late(Duration.zero, Duration.zero)..broken = true,
    (tour, films, frames) async {
      expect(find.byType(FrontHome), findsOneWidget);
      expect(find.text(_row), findsNothing);
    },
  );

  _home(
    'a film list that could be read stays when the next answer fails',
    () => _Late(Duration.zero, Duration.zero),
    (tour, films, frames) async {
      expect(find.text(_row), findsOneWidget);
      films.broken = true;
      _session(tour.tester).refresh();
      await tour.settle();
      expect(find.text(_row), findsOneWidget);
    },
  );
}
