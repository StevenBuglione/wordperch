import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/watching.dart';
import 'package:wordperch_playground/reader/watch/film_face.dart';
import 'package:wordperch_playground/reader/watch/film_route.dart';
import 'package:wordperch_playground/reader/watch/open.dart';
import 'package:wordperch_playground/reader/watch/phone_player.dart';
import 'package:wordperch_playground/reader/watch/run_strip.dart';
import 'package:wordperch_playground/ui/couch/film_window.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';

import 'support/film_scene.dart';
import 'support/phone_tour.dart';

final _running = find.byType(RunStrip).hitTestable();
final _player = find.byType(PhonePlayer);

extension on Scene {
  Future<void> watch([String work = 'lamp']) async {
    await play(work);
    player.becomes(FilmState.playing, at: const Duration(minutes: 70));
    await tour.settle(2);
  }

  Future<void> minimize() => tour.tap('Minimize');

  String get says => tester
      .widgetList<Text>(
        find.descendant(of: _running, matching: find.byType(Text)),
      )
      .map((one) => one.data)
      .join(' / ');

  Future<TestGesture> pull(double by) async {
    final hand = await tester.startGesture(const Offset(196, 300));
    for (var gone = 0.0; gone < by; gone += 10) {
      await hand.moveBy(const Offset(0, 10));
      await tester.pump(const Duration(milliseconds: 16));
    }
    return hand;
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  filmVisit('minimizing keeps the same film running in the bar', (scene) async {
    await scene.watch();
    await scene.minimize();
    expect(_player, findsNothing);
    expect(scene.says, 'The Lamp Room / 42 min left');
    expect(scene.player.state, FilmState.playing);
    expect(scene.players.length, 1);
    expect(scene.player.opened.length, 1);
    scene.player.becomes(FilmState.playing, at: const Duration(minutes: 80));
    await scene.tour.settle(2);
    expect(scene.says, 'The Lamp Room / 32 min left');
    await scene.tester.tap(_running);
    await scene.tour.settle();
    expect(_player, findsOneWidget);
    expect(scene.player.state, FilmState.playing);
    expect(scene.player.opened.length, 1);
    expect(scene.players.length, 1);
  });

  filmVisit('the film runs on through tabs and pages', (scene) async {
    await scene.watch();
    await scene.minimize();
    for (final tab in ['Home', 'Library', 'Notebook']) {
      await scene.tour.tap(tab);
      expect(_running, findsOneWidget, reason: tab);
      expect(scene.player.state, FilmState.playing, reason: tab);
    }
    scene.session.showBook!(scene.tour.book);
    await scene.tour.settle(20);
    expect(_running, findsOneWidget);
    expect(scene.player.state, FilmState.playing);
  });

  filmVisit('the bar pauses, goes on and closes', (scene) async {
    await scene.watch();
    await scene.minimize();
    await scene.tour.tap('Pause');
    expect(scene.player.state, FilmState.paused);
    await scene.tour.tap('Play');
    expect(scene.player.state, FilmState.playing);
    await scene.tour.tap('Close');
    expect(_running, findsNothing);
    expect(scene.player.closed, isTrue);
    expect(scene.told, 'The Lamp Room / 42 min left');
    expect(
      scene.server.reports.last.$2['positionMs'],
      const Duration(minutes: 70).inMilliseconds,
    );
    expect(scene.session.filmRun.value, isNull);
  });

  filmVisit('the close button of the player still stops the film', (
    scene,
  ) async {
    await scene.watch();
    await scene.minimize();
    await scene.tester.tap(_running);
    await scene.tour.settle();
    await scene.tour.tap('Close');
    expect(_player, findsNothing);
    expect(scene.player.closed, isTrue);
    expect(_running, findsNothing);
    expect(filmBar, findsOneWidget);
  });

  filmVisit('the picture follows the finger down into the bar', (scene) async {
    await scene.watch();
    final stage = find.descendant(of: _player, matching: find.byType(FilmFace));
    final from = scene.tester.getCenter(stage);
    final hand = await scene.pull(220);
    final seat = scene.session.filmSeats.place!;
    final moved = scene.tester.getCenter(stage).dy - from.dy;
    expect(moved, closeTo(220, 22));
    expect(scene.player.state, FilmState.playing);
    await hand.up();
    await scene.tester.pump();
    await scene.tour.settle();
    expect(_player, findsNothing);
    expect(_running, findsOneWidget);
    expect(scene.session.filmSeats.place, seat);
    expect(scene.session.filmSeats.aloft.value, isFalse);
    expect(scene.player.state, FilmState.playing);
  });

  filmVisit('the page is no longer drawn once the film covers it', (
    scene,
  ) async {
    await scene.watch();
    await scene.minimize();
    final stage = find.descendant(of: _player, matching: find.byType(FilmFace));
    final seat = scene.session.filmSeats.place!;
    await scene.tester.tap(_running);
    await scene.tester.pump();
    var covered = 0, last = seat;
    while (true) {
      await scene.tester.pump(const Duration(milliseconds: 16));
      final route = FilmRoute.of(scene.tester.element(_player))!;
      if (route.animation!.isCompleted) break;
      final hidden = route.animation!.value >= FilmRoute.covered;
      expect(find.byType(RunStrip), hidden ? findsNothing : findsOneWidget);
      if (hidden) covered++;
      final now = scene.tester.getRect(stage);
      expect(now.width, greaterThanOrEqualTo(last.width));
      expect(now.center.dy, lessThanOrEqualTo(last.center.dy));
      last = now;
    }
    expect(covered, greaterThan(4));
    await scene.pull(40);
    expect(find.byType(RunStrip), findsOneWidget);
  });

  filmVisit('the glass buttons of the player share their background', (
    scene,
  ) async {
    await scene.watch();
    final glass = find.descendant(
      of: _player,
      matching: find.byType(GlassSurface),
    );
    final shared = find.descendant(
      of: find.descendant(of: _player, matching: find.byType(GlassGroup)),
      matching: find.byType(GlassSurface),
    );
    expect(glass, findsAtLeast(5));
    expect(shared.evaluate().toSet(), glass.evaluate().toSet());
  });

  filmVisit('letting go early springs back', (scene) async {
    await scene.watch();
    final stage = find.descendant(of: _player, matching: find.byType(FilmFace));
    final from = scene.tester.getRect(stage);
    final hand = await scene.pull(60);
    await scene.tester.pump(const Duration(milliseconds: 300));
    await hand.up();
    await scene.tour.settle(40);
    expect(_player, findsOneWidget);
    expect(scene.tester.getRect(stage), from);
    expect(scene.player.state, FilmState.playing);
    await scene.tester.tapAt(const Offset(196, 200));
    await scene.tour.settle(20);
    await scene.minimize();
    expect(_running, findsOneWidget);
  });

  filmVisit('opening a book stops the film and gives the bar to the book', (
    scene,
  ) async {
    await scene.watch();
    await scene.minimize();
    scene.session.readBook!(scene.tour.book);
    await scene.tour.settle(20);
    expect(scene.player.closed, isTrue);
    await scene.tester.binding.handlePopRoute();
    await scene.tour.settle(20);
    expect(_running, findsNothing);
    expect(filmBar, findsNothing);
    expect(bookBar, findsOneWidget);
  });

  filmVisit('a film that ends in the bar leaves it to the book', (scene) async {
    await scene.watch();
    await scene.minimize();
    scene.player.becomes(FilmState.ended, at: const Duration(minutes: 112));
    await scene.tour.settle();
    expect(_running, findsNothing);
    expect(bookBar, findsOneWidget);
  });

  filmVisit('the next episode follows in the bar as it does full size', (
    scene,
  ) async {
    await scene.watch('brass-3');
    await scene.minimize();
    scene.player
      ..length = const Duration(minutes: 48)
      ..becomes(FilmState.ended, at: const Duration(minutes: 48));
    await scene.tour.settle(2);
    expect(scene.says, startsWith('The Brass Hour / Starts in'));
    for (var second = 0; second < 11; second++) {
      await scene.tester.pump(const Duration(seconds: 1));
    }
    await scene.tour.settle();
    expect(scene.says, startsWith('The Brass Hour / S1, E4'));
    expect(scene.player.opened.length, 2);
    expect(scene.players.length, 1);
  });

  filmVisit('another film takes the place of the one in the bar', (
    scene,
  ) async {
    await scene.watch();
    final first = scene.player;
    await scene.minimize();
    await scene.play('light');
    expect(first.closed, isTrue);
    expect(scene.players.length, 2);
    await scene.minimize();
    expect(scene.says, startsWith('The Last Light'));
  });

  filmVisit('the same film again only opens the player', (scene) async {
    await scene.watch();
    await scene.minimize();
    await scene.play('lamp');
    expect(_player, findsOneWidget);
    expect(scene.players.length, 1);
    expect(scene.player.opened.length, 1);
  });

  filmVisit('the page of the running film opens its player', (scene) async {
    await scene.watch();
    await scene.minimize();
    openFilm(
      scene.tour.context,
      scene.session,
      VideoCard.fromJson(scene.server.card('lamp')),
      (_) {},
    ).ignore();
    await scene.tour.settle();
    expect(find.text('Resume').hitTestable(), findsNothing);
    await scene.tester.tap(find.text('Open Player').hitTestable());
    await scene.tour.settle();
    expect(_player, findsOneWidget);
    expect(scene.players.length, 1);
    expect(scene.player.opened.length, 1);
    await scene.tour.tap('Close');
    expect(find.text('Resume').hitTestable(), findsOneWidget);
  });

  filmVisit('holding the running film offers the player and the book', (
    scene,
  ) async {
    await scene.watch();
    await scene.minimize();
    await scene.tester.longPressAt(
      scene.tester.getCenter(_running).translate(-40, 0),
    );
    await scene.tour.settle();
    expect(find.text('Open Player').hitTestable(), findsOneWidget);
    await scene.tour.tap('Show My Book Instead');
    expect(scene.player.closed, isTrue);
    expect(_running, findsNothing);
    expect(bookBar, findsOneWidget);
  });

  filmVisit('a phone lying down comes back upright', (scene) async {
    final turns = <Object?>[];
    scene.tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'SystemChrome.setPreferredOrientations') {
          turns.add(call.arguments);
        }
        return null;
      },
    );
    await scene.watch();
    scene.tester.view.physicalSize =
        const Size(852, 393) * scene.tester.view.devicePixelRatio;
    await scene.tour.settle();
    await scene.minimize();
    expect(turns, [
      ['DeviceOrientation.portraitUp'],
    ]);
    scene.tester.view.physicalSize =
        phoneScreen * scene.tester.view.devicePixelRatio;
    await scene.tour.settle();
    await scene.tour.tap('Close');
    expect(turns.last, isEmpty);
  });

  filmVisit('with reduced motion it fades', (scene) async {
    scene.tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(
      scene.tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
    );
    await scene.tour.settle(2);
    await scene.watch();
    final hand = await scene.pull(150);
    expect(scene.session.filmSeats.aloft.value, isFalse);
    await hand.up();
    await scene.tour.settle();
    expect(_player, findsNothing);
    expect(_running, findsOneWidget);
    expect(scene.player.state, FilmState.playing);
  });

  for (final (screen, scale) in const [
    (phoneScreen, 2.0),
    (wideScreen, 1.0),
    (wideScreen, 2.0),
  ]) {
    filmVisit(
      'the running film fits at ${screen.width.round()} with text x$scale',
      (scene) async {
        await scene.watch();
        await scene.minimize();
        expect(scene.tester.takeException(), isNull);
        final bar = scene.tester.getRect(_running);
        final place = scene.session.filmSeats.place!;
        expect(bar.contains(place.topLeft), isTrue);
        expect(bar.contains(place.bottomRight), isTrue);
      },
      screen: screen,
      textScale: scale,
    );
  }

  for (final screen in [phoneScreen, wideScreen]) {
    filmVisit('in a browser the picture is drawn in every frame, and in the '
        'bar at rest, at ${screen.width.round()}', (scene) async {
      scene.session.filmSeats.single = true;
      await scene.watch();
      final watch = _FrameWatch(scene.tester)..begin();
      void inTheBar(String where) {
        expect(_picture.hitTestable(), findsNothing, reason: where);
        expect(
          find.descendant(of: _running, matching: _picture),
          findsOneWidget,
          reason: where,
        );
      }

      await scene.minimize();
      inTheBar('minimized');
      for (final tab in [
        'Home',
        'Library',
        'Notebook',
        'Library',
        'Library',
        'Home',
      ]) {
        await scene.tour.tap(tab);
        inTheBar(tab);
      }
      scene.session.showBook!(scene.tour.book);
      await scene.tour.settle(20);
      inTheBar('a page of a book');
      await scene.tour.tap('Library');
      inTheBar('Library again');
      await scene.tour.tap('Home');
      inTheBar('the page of the book again');
      await scene.tester.binding.handlePopRoute();
      await scene.tour.settle(20);
      inTheBar('back');
      Navigator.of(scene.tour.context, rootNavigator: true)
          .push(MaterialPageRoute<void>(builder: (_) => const Scaffold()))
          .ignore();
      await scene.tour.settle(20);
      expect(_running, findsNothing);
      await scene.tester.binding.handlePopRoute();
      await scene.tour.settle(20);
      inTheBar('after a page without the bar');
      await scene.tester.tap(_running);
      await scene.tour.settle();
      expect(_player, findsOneWidget);
      expect(watch.missing, isEmpty);
      expect(watch.frames, greaterThan(50));
      watch.end();
      await scene.tour.tap('Close');
      expect(_picture, findsNothing);
    }, screen: screen);
  }
}

final _picture = find.byWidgetPredicate(
  (one) => one is CustomPaint && one.painter is FilmOpening,
);

class _FrameWatch {
  _FrameWatch(this.tester);
  final WidgetTester tester;
  final missing = <String>[];
  int frames = 0;
  bool _on = false;

  void begin() {
    _on = true;
    _next();
  }

  void end() => _on = false;

  void _next() => tester.binding.addPostFrameCallback((_) {
    if (!_on) return;
    frames++;
    if (_drawn() case final n when n != 1) missing.add('$frames: $n');
    _next();
  });

  int _drawn() => _picture.evaluate().where((one) {
    var hidden = false;
    one.visitAncestorElements((above) {
      final widget = above.widget;
      hidden =
          widget is Visibility && !widget.visible ||
          widget is Offstage && widget.offstage ||
          widget is Opacity && (widget.opacity * 255).round() == 0;
      return !hidden;
    });
    return !hidden;
  }).length;
}
