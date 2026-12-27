import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/last_film.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/watch/film_strip.dart';
import 'package:wordperch_playground/reader/watch/open.dart';
import 'package:wordperch_playground/reader/watch/phone_player.dart';

import 'support/films.dart';
import 'support/phone_tour.dart';

const _phone = Size(393, 852), _wide = Size(1179, 820);

int _ago(Duration away) =>
    DateTime.now().subtract(away).millisecondsSinceEpoch ~/ 1000;

typedef Scene = ({
  PhoneTour tour,
  FilmServer server,
  List<PretendPlayer> players,
  LibrarySession session,
});

void _visit(
  String name,
  Future<void> Function(Scene scene) body, {
  Size screen = _phone,
  double textScale = 1,
  int? watched,
  String? last,
}) => testWidgets(name, (tester) async {
  final server = FilmServer()
    ..remembers = true
    ..lastWatched = watched;
  if (last != null) {
    server.places.removeWhere((work, _) => work != last);
  }
  await PhoneTour.run(
    tester,
    (tour) async {
      final players = <PretendPlayer>[];
      final session = tester
          .widget<DiscoveryView>(
            find.byType(DiscoveryView, skipOffstage: false),
          )
          .session;
      session.films.player = () {
        final player = PretendPlayer();
        players.add(player);
        return player;
      };
      await tour.settle();
      await tour.tap('Library');
      await body((
        tour: tour,
        server: server,
        players: players,
        session: session,
      ));
    },
    screen: screen,
    textScale: textScale,
    replies: server.replies,
  );
});

final _film = find.byType(FilmStrip).hitTestable();
final _book = find.byType(ResumeStrip).hitTestable();

extension on Scene {
  WidgetTester get tester => tour.tester;
  PretendPlayer get player => players.last;

  Future<void> play(String work) async {
    playFilm(
      tour.context,
      session,
      VideoCard.fromJson(server.card(work)),
      (_) {},
    ).ignore();
    await tour.settle();
  }

  Future<void> hold() async {
    await tester.longPressAt(tester.getCenter(_film).translate(-20, 0));
    await tour.settle();
  }

  String get told => tester
      .widgetList<Text>(find.descendant(of: _film, matching: find.byType(Text)))
      .map((one) => one.data)
      .join(' / ');
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  _visit('without a film watched the bar is the book', (scene) async {
    expect(_film, findsNothing);
    expect(_book, findsOneWidget);
  });

  _visit('a film watched after the book is in the bar after a start', (
    scene,
  ) async {
    expect(scene.told, 'The Lamp Room / 48 min left');
    expect(_book, findsNothing);
    expect(scene.server.asked.where((one) => one == 'GET continue').length, 1);
  }, watched: _ago(const Duration(hours: 1)));

  _visit('a book read after the film is in the bar', (scene) async {
    scene.session.lastFilm.bookReadAt(_ago(const Duration(minutes: 5)));
    await scene.tour.settle();
    expect(_film, findsNothing);
    expect(_book, findsOneWidget);
    scene.session.lastFilm.bookReadAt(_ago(const Duration(hours: 3)));
    await scene.tour.settle();
    expect(_film, findsOneWidget);
  }, watched: _ago(const Duration(hours: 1)));

  _visit('leaving a film puts it in the bar at once, and a tap goes on', (
    scene,
  ) async {
    expect(_book, findsOneWidget);
    await scene.play('lamp');
    scene.player.becomes(FilmState.playing, at: const Duration(minutes: 70));
    await scene.tour.settle(2);
    await scene.tour.tap('Close');
    expect(find.byType(PhonePlayer), findsNothing);
    expect(scene.told, 'The Lamp Room / 42 min left');
    await scene.tour.settle(30);
    expect(scene.told, 'The Lamp Room / 42 min left');
    await scene.tester.tap(_film);
    await scene.tour.settle();
    expect(find.byType(PhonePlayer), findsOneWidget);
    expect(scene.player.at, const Duration(minutes: 70));
  });

  _visit('the player comes out of the bar and goes back into it', (
    scene,
  ) async {
    final seat = scene.session.filmSeats;
    final home = seat.place!;
    expect(home.height, 35);
    expect(home.width, closeTo(35 * 16 / 9, .1));
    await scene.tester.tap(_film);
    await scene.tester.pump();
    await scene.tester.pump(const Duration(milliseconds: 16));
    expect(seat.aloft.value, isTrue);
    await scene.tour.settle();
    await scene.tour.tap('Close');
    expect(seat.aloft.value, isFalse);
    expect(seat.place, home);
  }, watched: _ago(const Duration(hours: 1)));

  _visit(
    'an episode says its series and which one it is',
    (scene) async {
      expect(scene.told, 'The Brass Hour / S1, E3 · 29 min left');
    },
    watched: _ago(const Duration(hours: 1)),
    last: 'brass-3',
  );

  _visit('a finished episode hands over to the next one', (scene) async {
    await scene.play('brass-3');
    scene.player.length = const Duration(minutes: 48);
    scene.player.becomes(FilmState.playing, at: const Duration(minutes: 47));
    await scene.tour.settle(2);
    await scene.tour.tap('Close');
    expect(scene.told, 'The Brass Hour / S1, E4 · 50 min');
  });

  _visit(
    'a finished film leaves the bar to the book',
    (scene) async {
      expect(_film, findsOneWidget);
      await scene.play('lamp');
      scene.player.becomes(FilmState.ended, at: const Duration(minutes: 112));
      await scene.tour.settle();
      expect(find.byType(PhonePlayer), findsNothing);
      expect(_film, findsNothing);
      expect(_book, findsOneWidget);
    },
    watched: _ago(const Duration(hours: 1)),
    last: 'lamp',
  );

  _visit('a film no longer allowed leaves the bar to the book', (scene) async {
    expect(_film, findsOneWidget);
    scene.server
      ..films = false
      ..series = false
      ..lastWatched = null;
    await scene.session.films.look(again: true);
    await scene.tour.settle();
    expect(_film, findsNothing);
    expect(_book, findsOneWidget);
  }, watched: _ago(const Duration(hours: 1)));

  _visit('opening a book brings the book back', (scene) async {
    expect(_film, findsOneWidget);
    scene.session.readBook!(scene.tour.book);
    await scene.tour.settle(20);
    await scene.tester.binding.handlePopRoute();
    await scene.tour.settle(20);
    expect(_film, findsNothing);
    expect(_book, findsOneWidget);
    scene.server.lastWatched = _ago(Duration.zero) + 60;
    await scene.session.films.look(again: true);
    await scene.tour.settle();
    expect(_film, findsOneWidget);
  }, watched: _ago(const Duration(hours: 1)));

  _visit('holding the bar opens the same card', (scene) async {
    await scene.hold();
    for (final name in [
      'Resume',
      'Go to Film',
      'Start Over',
      'Mark as Watched',
      'Show My Book Instead',
    ]) {
      expect(find.text(name).hitTestable(), findsOneWidget, reason: name);
    }
    await scene.tour.tap('Show My Book Instead');
    expect(_film, findsNothing);
    expect(_book, findsOneWidget);
    await scene.session.films.look(again: true);
    await scene.tour.settle();
    expect(_film, findsNothing);
  }, watched: _ago(const Duration(hours: 1)));

  _visit('the card starts over and marks as watched', (scene) async {
    await scene.hold();
    await scene.tour.tap('Start Over');
    expect(scene.player.at, Duration.zero);
    await scene.tour.tap('Close');
    await scene.hold();
    await scene.tour.tap('Mark as Watched');
    expect(scene.server.asked, contains('PUT works/lamp/watched'));
  }, watched: _ago(const Duration(hours: 1)));

  for (final (screen, scale) in const [
    (_phone, 1.0),
    (_phone, 2.0),
    (_wide, 1.0),
    (_wide, 2.0),
  ]) {
    _visit(
      'the bar fits at ${screen.width.round()} with text x$scale',
      (scene) async {
        expect(_film, findsOneWidget);
        expect(scene.tester.takeException(), isNull);
        final place = scene.session.filmSeats.place!;
        final bar = scene.tester.getRect(_film);
        expect(bar.contains(place.topLeft), isTrue);
        expect(bar.contains(place.bottomRight), isTrue);
        await scene.hold();
        expect(scene.tester.takeException(), isNull);
        expect(find.text('Start Over').hitTestable(), findsOneWidget);
      },
      screen: screen,
      textScale: scale,
      watched: _ago(const Duration(hours: 1)),
    );
  }

  test('what was put aside is kept for this reader only', () {
    expect(LastFilm.recall('a\n12', 'a'), 12);
    expect(LastFilm.recall('b\n12', 'a'), isNull);
    expect(LastFilm.recall(null, 'a'), isNull);
  });
}
