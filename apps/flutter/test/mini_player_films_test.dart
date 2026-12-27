import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/last_film.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/watch/film_strip.dart';
import 'package:wordperch_playground/reader/watch/phone_player.dart';
import 'package:wordperch_playground/ui/phone_transport.dart';

import 'support/film_scene.dart';
import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  filmVisit('without a film watched the bar is the book', (scene) async {
    expect(filmBar, findsNothing);
    expect(bookBar, findsOneWidget);
  });

  filmVisit('a film watched after the book is in the bar after a start', (
    scene,
  ) async {
    expect(scene.told, 'The Lamp Room / 48 min left');
    expect(bookBar, findsNothing);
    expect(scene.server.asked.where((one) => one == 'GET continue').length, 1);
  }, watched: agoSeconds(const Duration(hours: 1)));

  filmVisit('a book read after the film is in the bar', (scene) async {
    scene.session.lastFilm.bookReadAt(agoSeconds(const Duration(minutes: 5)));
    await scene.tour.settle();
    expect(filmBar, findsNothing);
    expect(bookBar, findsOneWidget);
    scene.session.lastFilm.bookReadAt(agoSeconds(const Duration(hours: 3)));
    await scene.tour.settle();
    expect(filmBar, findsOneWidget);
  }, watched: agoSeconds(const Duration(hours: 1)));

  filmVisit(
    'leaving a film puts it in the bar at once, and a tap opens it paused',
    (scene) async {
      expect(bookBar, findsOneWidget);
      await scene.play('lamp');
      scene.player.becomes(FilmState.playing, at: const Duration(minutes: 70));
      await scene.tour.settle(2);
      await scene.tour.tap('Close');
      expect(find.byType(PhonePlayer), findsNothing);
      expect(scene.told, 'The Lamp Room / 42 min left');
      await scene.tour.settle(30);
      expect(scene.told, 'The Lamp Room / 42 min left');
      await scene.tester.tap(filmBar);
      await scene.tour.settle();
      expect(find.byType(PhonePlayer), findsOneWidget);
      expect(scene.player.at, const Duration(minutes: 70));
      expect(scene.player.state, FilmState.paused);
      await scene.tour.tap('Play');
      expect(scene.player.state, FilmState.playing);
      await scene.tour.tap('Close');
      final play = find.descendant(
        of: find.byType(FilmStrip),
        matching: find.byType(PhoneTransport),
      );
      await scene.tester.tap(play.hitTestable());
      await scene.tour.settle();
      expect(scene.player.state, FilmState.playing);
    },
  );

  filmVisit('a film opened to rest stays quiet when the server drops out', (
    scene,
  ) async {
    await scene.tester.tap(filmBar);
    await scene.tour.settle();
    expect(scene.player.state, FilmState.paused);
    scene.player.becomes(FilmState.failed);
    for (var i = 0; i < 4; i++) {
      await scene.tester.pump(const Duration(seconds: 4));
    }
    await scene.tour.settle();
    expect(scene.player.opened, hasLength(2));
    expect(scene.player.state, FilmState.paused);
    await scene.tour.tap('Play');
    expect(scene.player.state, FilmState.playing);
    await scene.tour.tap('Close');
  }, watched: agoSeconds(const Duration(hours: 1)));

  filmVisit('the player comes out of the bar and goes back into it', (
    scene,
  ) async {
    final seat = scene.session.filmSeats;
    final home = seat.place!;
    expect(home.height, 35);
    expect(home.width, closeTo(35 * 16 / 9, .1));
    await scene.tester.tap(filmBar);
    expect(
      seat.aloft.value,
      isFalse,
      reason: 'the bar keeps its picture until the player can show it',
    );
    await scene.tester.pump();
    expect(seat.aloft.value, isTrue);
    await scene.tester.pump(const Duration(milliseconds: 16));
    expect(seat.aloft.value, isTrue);
    await scene.tour.settle();
    await scene.tour.tap('Close');
    expect(seat.aloft.value, isFalse);
    expect(seat.place, home);
  }, watched: agoSeconds(const Duration(hours: 1)));

  filmVisit(
    'an episode says its series and which one it is',
    (scene) async {
      expect(scene.told, 'The Brass Hour / S1, E3 · 29 min left');
    },
    watched: agoSeconds(const Duration(hours: 1)),
    last: 'brass-3',
  );

  filmVisit('a finished episode hands over to the next one', (scene) async {
    await scene.play('brass-3');
    scene.player.length = const Duration(minutes: 48);
    scene.player.becomes(FilmState.playing, at: const Duration(minutes: 47));
    await scene.tour.settle(2);
    await scene.tour.tap('Close');
    expect(scene.told, 'The Brass Hour / S1, E4 · 50 min');
  });

  filmVisit(
    'a finished film leaves the bar to the book',
    (scene) async {
      expect(filmBar, findsOneWidget);
      await scene.play('lamp');
      scene.player.becomes(FilmState.ended, at: const Duration(minutes: 112));
      await scene.tour.settle();
      expect(find.byType(PhonePlayer), findsNothing);
      expect(filmBar, findsNothing);
      expect(bookBar, findsOneWidget);
    },
    watched: agoSeconds(const Duration(hours: 1)),
    last: 'lamp',
  );

  filmVisit('a film no longer allowed leaves the bar to the book', (
    scene,
  ) async {
    expect(filmBar, findsOneWidget);
    scene.server
      ..films = false
      ..series = false
      ..lastWatched = null;
    await scene.session.films.look(again: true);
    await scene.tour.settle();
    expect(filmBar, findsNothing);
    expect(bookBar, findsOneWidget);
  }, watched: agoSeconds(const Duration(hours: 1)));

  filmVisit('opening a book brings the book back', (scene) async {
    expect(filmBar, findsOneWidget);
    scene.session.readBook!(scene.tour.book);
    await scene.tour.settle(20);
    await scene.tester.binding.handlePopRoute();
    await scene.tour.settle(20);
    expect(filmBar, findsNothing);
    expect(bookBar, findsOneWidget);
    scene.server.lastWatched = agoSeconds(Duration.zero) + 60;
    await scene.session.films.look(again: true);
    await scene.tour.settle();
    expect(filmBar, findsOneWidget);
  }, watched: agoSeconds(const Duration(hours: 1)));

  filmVisit('holding the bar opens the same card', (scene) async {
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
    expect(filmBar, findsNothing);
    expect(bookBar, findsOneWidget);
    await scene.session.films.look(again: true);
    await scene.tour.settle();
    expect(filmBar, findsNothing);
  }, watched: agoSeconds(const Duration(hours: 1)));

  filmVisit('the card starts over and marks as watched', (scene) async {
    await scene.hold();
    await scene.tour.tap('Start Over');
    expect(scene.player.at, Duration.zero);
    await scene.tour.tap('Close');
    await scene.hold();
    await scene.tour.tap('Mark as Watched');
    expect(scene.server.asked, contains('PUT works/lamp/watched'));
  }, watched: agoSeconds(const Duration(hours: 1)));

  for (final (screen, scale) in const [
    (phoneScreen, 1.0),
    (phoneScreen, 2.0),
    (wideScreen, 1.0),
    (wideScreen, 2.0),
  ]) {
    filmVisit(
      'the bar fits at ${screen.width.round()} with text x$scale',
      (scene) async {
        expect(filmBar, findsOneWidget);
        expect(scene.tester.takeException(), isNull);
        final place = scene.session.filmSeats.place!;
        final bar = scene.tester.getRect(filmBar);
        expect(bar.contains(place.topLeft), isTrue);
        expect(bar.contains(place.bottomRight), isTrue);
        await scene.hold();
        expect(scene.tester.takeException(), isNull);
        expect(find.text('Start Over').hitTestable(), findsOneWidget);
      },
      screen: screen,
      textScale: scale,
      watched: agoSeconds(const Duration(hours: 1)),
    );
  }

  test('what was put aside is kept for this reader only', () {
    expect(LastFilm.recall('a\n12', 'a'), 12);
    expect(LastFilm.recall('b\n12', 'a'), isNull);
    expect(LastFilm.recall(null, 'a'), isNull);
  });
}
