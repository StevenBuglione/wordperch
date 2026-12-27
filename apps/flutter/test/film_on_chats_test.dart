import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/composer/composer.dart';
import 'package:wordperch_playground/reader/composer/hub.dart';
import 'package:wordperch_playground/reader/composer/turns.dart';
import 'package:wordperch_playground/reader/watch/film_capsule.dart';
import 'package:wordperch_playground/reader/watch/film_face.dart';
import 'package:wordperch_playground/reader/watch/run_strip.dart';
import 'package:wordperch_playground/ui/navigation_mark.dart';

import 'support/film_scene.dart';
import 'support/phone_tour.dart';

const _phone = Size(402, 874), _lying = Size(874, 402);
const _tablet = Size(834, 1194), _window = Size(1280, 800);
const _long =
    'The keeper wrote every ship down in a book that nobody has opened since '
    'the winter the lamp went out, and I would like to know what became of it, '
    'who took it away, whether the second key belongs to the same person, and '
    'why the daughter never asks her uncle about any of this until the ferry '
    'has gone and the two of them are alone on the island with the light.';

final _bar = find.byType(RunStrip).hitTestable();
final _capsule = find.byType(FilmCapsule).hitTestable();
final _field = find.byType(Composer).hitTestable();

extension on Scene {
  Future<void> minimized() async {
    await play('lamp');
    player.becomes(FilmState.playing, at: const Duration(minutes: 70));
    await tour.settle(2);
    await tour.tap('Minimize');
    expect(_bar, findsOneWidget);
  }

  Future<void> chats() async {
    await tour.tap('Chats');
    await tour.settle();
    if (_field.evaluate().isEmpty) {
      await tour.tap('New chat');
      await tour.settle();
    }
    expect(_field, findsOneWidget);
  }

  Future<void> keyboard(double height) async {
    tester.view.viewInsets = FakeViewPadding(bottom: height);
    await tour.settle();
  }

  Future<void> write(String words) async {
    await tester.enterText(
      find.descendant(
        of: find.byType(Composer),
        matching: find.byType(TextField),
      ),
      words,
    );
    await tour.settle();
  }

  Finder within(Finder place, String label) =>
      find.descendant(of: place, matching: find.bySemanticsLabel(label));

  Future<void> stopsAndGoesOn(Finder place) async {
    expect(player.state, FilmState.playing);
    await tester.tap(within(place, 'Pause').first);
    await tour.settle(4);
    expect(player.state, FilmState.paused);
    expect(place, findsOneWidget);
    await tester.tap(within(place, 'Play').first);
    await tour.settle(4);
    expect(player.state, FilmState.playing);
  }

  void barAboveField() {
    expect(_bar, findsOneWidget);
    expect(_capsule, findsNothing);
    final bar = tester.getRect(_bar);
    final field = tester.getRect(find.byType(Composer));
    expect(bar.bottom, lessThanOrEqualTo(field.top - 4));
    expect(field.top - bar.bottom, lessThan(24));
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (screen, scale) in const [
    (_phone, 1.0),
    (_phone, 1.9),
    (_tablet, 1.0),
    (_tablet, 1.9),
    (_window, 1.0),
  ]) {
    filmVisit(
      'the running film can be paused from Chats at $screen and $scale',
      screen: screen,
      textScale: scale,
      (scene) async {
        await scene.minimized();
        final picture = scene.tester.state(
          find.descendant(of: _bar, matching: find.byType(FilmFace)),
        );
        await scene.chats();
        scene.barAboveField();
        await scene.stopsAndGoesOn(_bar);
        await scene.write('Who has the second key?');
        scene.barAboveField();
        await scene.tour.tap('Send');
        await scene.tour.settle(40);
        expect(find.text('Who has the second key?'), findsWidgets);
        scene.barAboveField();
        final words = find.byType(Turns).hitTestable();
        await scene.tester.drag(words, const Offset(0, -2000));
        await scene.tour.settle(20);
        final page = scene.tester.widget<Turns>(words);
        final bar = scene.tester.getRect(_bar);
        expect(
          page.bottom,
          greaterThanOrEqualTo(scene.tester.getRect(words).bottom - bar.top),
        );
        await scene.write(_long);
        scene.barAboveField();
        await scene.stopsAndGoesOn(_bar);
        expect(
          scene.tester.state(
            find.descendant(of: _bar, matching: find.byType(FilmFace)),
          ),
          same(picture),
        );
        expect(scene.player.opened.length, 1);
      },
    );

    filmVisit(
      'with the keyboard up the film is in the header at $screen and $scale',
      screen: screen,
      textScale: scale,
      (scene) async {
        await scene.minimized();
        await scene.chats();
        await scene.keyboard(336);
        expect(_bar, findsNothing);
        await scene.stopsAndGoesOn(_capsule);
        await scene.write(_long);
        await scene.stopsAndGoesOn(_capsule);
        await scene.write('$_long $_long $_long');
        await scene.tour.tap('More room to write');
        await scene.stopsAndGoesOn(_capsule);
        await scene.tour.tap('Less room');
        await scene.keyboard(0);
        scene.barAboveField();
        await scene.tour.tap('More room to write');
        scene.barAboveField();
        await scene.stopsAndGoesOn(_bar);
        await scene.write('');
        scene.barAboveField();
      },
    );
  }

  filmVisit('a phone lying down keeps the film in the header', screen: _lying, (
    scene,
  ) async {
    await scene.minimized();
    await scene.chats();
    await scene.stopsAndGoesOn(_capsule);
    await scene.keyboard(200);
    await scene.write(_long);
    await scene.stopsAndGoesOn(_capsule);
  });

  for (final screen in const [_phone, _lying, _tablet]) {
    filmVisit('the list of chats keeps the bar at $screen', screen: screen, (
      scene,
    ) async {
      await scene.minimized();
      await scene.chats();
      await scene.tour.tap('All chats');
      await scene.tour.settle();
      expect(_field, findsNothing);
      await scene.stopsAndGoesOn(_bar);
      await scene.keyboard(200);
      expect(find.byType(NavigationMark).hitTestable(), findsNothing);
      expect(
        scene.tester.getRect(_bar).bottom,
        lessThanOrEqualTo(screen.height - 200),
      );
      await scene.stopsAndGoesOn(_bar);
    });
  }

  filmVisit('the capsule opens the same player', screen: _phone, (scene) async {
    await scene.minimized();
    await scene.chats();
    await scene.keyboard(336);
    await scene.tester.tap(
      scene.within(_capsule, 'Open Player, The Lamp Room').first,
    );
    await scene.keyboard(0);
    expect(find.bySemanticsLabel('Minimize'), findsWidgets);
    expect(scene.players.length, 1);
    expect(scene.player.opened.length, 1);
  });

  filmVisit('a chat opened on its own has the film too', screen: _phone, (
    scene,
  ) async {
    await scene.minimized();
    await scene.tour.show(ChatRoute(scene.session, book: scene.tour.book));
    await scene.stopsAndGoesOn(_capsule);
    await scene.keyboard(336);
    await scene.write(_long);
    await scene.write('$_long $_long $_long');
    await scene.tour.tap('More room to write');
    await scene.stopsAndGoesOn(_capsule);
    scene.session.filmRun.value!.close().ignore();
    await scene.tour.settle();
    expect(find.byType(FilmCapsule), findsNothing);
  });

  filmVisit('a film at rest leaves Chats as it was', screen: _phone, (
    scene,
  ) async {
    await scene.minimized();
    await scene.chats();
    await scene.tester.tap(scene.within(_bar, 'Close').first);
    await scene.tour.settle();
    expect(_bar, findsNothing);
    expect(filmBar, findsNothing);
    expect(_capsule, findsNothing);
    final field = scene.tester.getRect(_field);
    expect(field.bottom, greaterThan(_phone.height - 60));
    await scene.tour.tap('Show tabs');
    await scene.tour.tap('Library');
    expect(filmBar, findsOneWidget);
  });
}
