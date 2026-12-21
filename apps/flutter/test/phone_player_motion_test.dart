import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/destinations.dart';
import 'package:wordperch_playground/reader/home_hero.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/listening_arrival.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/mode_transition.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/player_pull.dart';
import 'package:wordperch_playground/reader/portrait_dock.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'review_test.dart' show button;

void main() {
  testWidgets('iOS keeps the page still while pulling the player down', (
    t,
  ) async {
    await openPhone(t);
    final underlying = find.byType(HomeHero);
    final before = t.getTopLeft(underlying);
    await click(t, 'Listen');
    for (final commit in [false, true]) {
      final drag = await t.startGesture(t.getCenter(find.byType(PlayerPull)));
      await drag.moveBy(const Offset(0, 30));
      for (final distance in [90.0, 125.0, -55.0]) {
        await drag.moveBy(Offset(0, distance));
        await t.pump(const Duration(milliseconds: 32));
        expect(t.getTopLeft(underlying), before);
      }
      if (commit) {
        await drag.moveBy(const Offset(0, 145));
        await drag.up();
      } else {
        await drag.cancel();
      }
      await t.pump();
      for (var i = 0; i < 4; i++) {
        await t.pump(const Duration(milliseconds: 30));
        expect(t.getTopLeft(underlying), before);
      }
      await t.pumpAndSettle();
    }
    expect(find.byType(MiniPlayer), findsOneWidget);
    expect(t.getTopLeft(underlying), before);
    await t.pumpWidget(const SizedBox.shrink());
  }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));

  for (final scale in [1.0, 2.0]) {
    testWidgets(
      'A full upward pull meets the open player at text scale $scale',
      (t) async {
        t.platformDispatcher.textScaleFactorTestValue = scale;
        addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
        await openPhone(t);
        await click(t, 'Listen');
        final stage = find.byType(ListenView);
        final mini = find.byType(MiniPlayer);
        final controls = find.byType(ListeningControls);
        Finder jacket(Finder parent) =>
            find.descendant(of: parent, matching: find.byType(Hero));
        Finder play(Finder parent) =>
            find.descendant(of: parent, matching: button('Play'));
        final cover = t.getRect(jacket(stage));
        final transport = t.getRect(controls);
        final playButton = t.getCenter(play(stage));
        await click(t, 'Minimize');
        final session = t.widget<MiniPlayer>(mini).item.player;
        final center = t.getCenter(mini);
        final drag = await t.startGesture(center);
        await drag.moveBy(const Offset(0, -30));
        await t.pump();
        await drag.moveBy(const Offset(0, -235));
        await t.pump();
        final title = t.widget<MiniPlayer>(mini).item.book.title;
        expect(
          find.descendant(of: controls, matching: find.text(title)),
          findsOneWidget,
        );
        expect(find.descendant(of: mini, matching: controls), findsOneWidget);
        expect(t.widget<ListeningControls>(controls).player, same(session));
        await drag.moveTo(center.translate(0, -t.getTopLeft(mini).dy * .75));
        await t.pump();
        expect(
          t.getBottomRight(play(mini)).dy,
          lessThan(t.view.physicalSize.height / t.view.devicePixelRatio),
        );
        await drag.moveTo(Offset(center.dx, 1));
        await t.pump();
        expect(stage, findsNothing);
        expect(t.widget<ListeningControls>(controls).player, same(session));
        expect(t.getRect(jacket(mini)).top, closeTo(cover.top, .5));
        expect(t.getRect(jacket(mini)).height, closeTo(cover.height, .5));
        expect(t.getRect(controls).top, closeTo(transport.top, .5));
        expect(t.getCenter(play(mini)).dy, closeTo(playButton.dy, .5));
        expect(play(mini).hitTestable(), findsNothing);
        await drag.up();
        await t.pumpAndSettle();
        expect(t.getRect(jacket(stage)), cover);
        expect(t.getRect(controls), transport);
        expect(t.widget<ListenView>(stage).resume, same(session));
        expect(session.playing, isFalse);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }

  testWidgets('The player paints over the tabs as it expands from Details', (
    t,
  ) async {
    const tabs = ColoredBox(
      color: Colors.blue,
      child: SizedBox.square(dimension: 48),
    );
    const player = ColoredBox(
      color: Colors.red,
      child: SizedBox.square(dimension: 48),
    );
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomCenter,
            child: PhoneBar(
              nav: tabs,
              dest: Destination.home,
              compact: false,
              restore: () {},
              searching: false,
              back: () {},
              search: () {},
              player: (_) => Transform.translate(
                offset: const Offset(0, PortraitDock.lift),
                child: player,
              ),
            ),
          ),
        ),
      ),
    );
    expect(t.getRect(find.byWidget(player)), t.getRect(find.byWidget(tabs)));
    expect(
      find.byType(PhoneBar),
      paints
        ..rect(color: Colors.blue)
        ..rect(color: Colors.red),
    );
  });

  testWidgets(
    'A held mini player follows the finger, reverses and hands off once',
    (t) async {
      await openPhone(t);
      await click(t, 'Listen');
      await click(t, 'Minimize');
      final mini = find.byType(MiniPlayer);
      final bar = t.getRect(mini);
      final player = t.widget<MiniPlayer>(mini).item.player;
      final at = player.r.offset;
      final jacket = find.descendant(of: mini, matching: find.byType(Hero));
      final rest = t.getRect(jacket);
      Future<void> move(TestGesture drag, double y) async {
        await drag.moveBy(Offset(0, y));
        await t.pump(const Duration(milliseconds: 20));
      }

      final drag = await t.startGesture(bar.center);
      await move(drag, -30);
      await move(drag, -235);
      final held = t.getRect(jacket);
      expect(held.top, lessThan(bar.top - 145));
      expect(held.height, greaterThan(150));
      expect(find.byType(ListenView), findsNothing);
      await move(drag, 150);
      expect(t.getRect(jacket).top, greaterThan(held.top + 90));
      await drag.cancel();
      await t.pump(const Duration(milliseconds: 64));
      final again = await t.startGesture(bar.center);
      await move(again, -30);
      await move(again, -60);
      expect(t.getRect(jacket).height, greaterThan(rest.height));
      await again.cancel();
      await t.pumpAndSettle();
      expect(t.getRect(jacket), rest);
      expect(t.widget<MiniPlayer>(mini).item.player, same(player));

      final next = await t.startGesture(bar.center);
      await move(next, -30);
      await move(next, -235);
      final last = t.getRect(jacket);
      await t.pump(const Duration(milliseconds: 160));
      await next.up();
      await t.pump();
      await t.pump(const Duration(milliseconds: 1));
      final flying = t.getRect(find.byType(BookCover).last);
      expect(flying.center.dy, closeTo(last.center.dy, 13));
      await t.pumpAndSettle();
      expect(find.byType(MiniPlayer, skipOffstage: false), findsNothing);
      expect(
        t.widget<ListenView>(find.byType(ListenView)).resume,
        same(player),
      );
      expect(player.playing, isFalse);
      expect(player.r.offset, at);
      await click(t, 'Minimize');
      expect(t.getRect(mini), bar);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  for (final reduced in [false, true]) {
    testWidgets(
      'Changing from Page to Listen lifts a single paused player, reduced: $reduced',
      (t) async {
        t.platformDispatcher.accessibilityFeaturesTestValue =
            FakeAccessibilityFeatures(disableAnimations: reduced);
        addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
        await openPhone(t);
        await click(t, 'Continue reading');
        final session = t.widget<PageBody>(find.byType(PageBody)).reader;
        final offset = session.offset;
        await click(t, 'Reading mode');
        await t.tap(button('Listen').hitTestable().first);
        await t.pump();
        await t.pump(const Duration(milliseconds: 75));
        final player = find.byType(ListenView);
        expect(find.byType(PageBody), findsNothing);
        expect(player, findsOneWidget);
        final during = t.getTopLeft(player).dy;
        await t.pump(const Duration(milliseconds: 105));
        final closer = t.getTopLeft(player).dy;
        await t.pumpAndSettle();
        final end = t.getTopLeft(player).dy;
        if (reduced) {
          expect(during, end);
          expect(closer, end);
        } else {
          expect(during, greaterThan(closer));
          expect(closer, greaterThan(end));
        }
        expect(session.narrating!(), isFalse);
        expect(session.offset, offset);
        expect(t.widget<ListenView>(player).reader, same(session));
        session.mode(false);
        await t.pump();
        await t.pump(const Duration(milliseconds: 92));
        expect(player, findsNothing);
        final pictures = find.descendant(
          of: find.byType(ReadingModeTransition),
          matching: find.byType(RawImage),
        );
        if (!reduced) expect(pictures, findsOneWidget);
        await t.pumpAndSettle();
        expect(pictures, findsNothing);
        expect(t.widget<PageBody>(find.byType(PageBody)).reader, same(session));
        expect(session.offset, offset);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }

  testWidgets('The opening dock keeps its title, grip and transport clear', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Details');
    await click(t, 'Listen');
    await click(t, 'Minimize');
    await click(t, 'Home');
    final mini = find.byType(MiniPlayer);
    final stage = find.byType(ListenView);
    final controls = find.byType(ListeningControls);
    final play = find.descendant(of: stage, matching: button('Play'));
    final grip = find.descendant(
      of: find.byType(ArrivingGrip),
      matching: find.byType(Opacity),
    );
    double opacity(Finder target) => t
        .widgetList<Opacity>(
          find.ancestor(of: target, matching: find.byType(Opacity)),
        )
        .fold(1.0, (v, o) => v * o.opacity);
    for (final compact in [false, true]) {
      if (compact) {
        await t.timedDragFrom(
          const Offset(190, 505),
          const Offset(0, -329),
          const Duration(milliseconds: 480),
        );
        await t.pumpAndSettle();
      }
      expect(t.widget<MiniPlayer>(mini).compact, compact);
      final start = t.getRect(mini);
      await t.tap(button('Continue listening'));
      await t.pump();
      int last = 0;
      for (final ms in [32, 48, 64, 80, 96, 112, 128, 160, 211, 317, 390]) {
        await t.pump(Duration(milliseconds: ms - last));
        last = ms;
        final at = const Cubic(.2, .78, .2, 1).transform(ms / 390);
        final sheet = Rect.lerp(start, Offset.zero & t.view.physicalSize, at)!;
        final label = t.getRect(controls);
        final cover = t.getRect(find.byType(BookCover).last);
        expect(
          label.left,
          greaterThan(sheet.left + 10),
          reason: 'Left edge at $ms',
        );
        expect(
          label.right,
          lessThan(sheet.right - 10),
          reason: 'Right edge at $ms',
        );
        expect(
          label.top,
          greaterThan(cover.bottom + 10),
          reason: 'Jacket at $ms',
        );
        if (ms <= 64) expect(t.widget<Opacity>(grip).opacity, 0);
        if (ms >= 112) {
          expect(t.widget<Opacity>(grip).opacity, greaterThan(.35));
        }
        if (ms >= 80) expect(opacity(controls), greaterThan(.45));
        if (opacity(play) > .05) {
          expect(
            t.getRect(play).bottom,
            lessThanOrEqualTo(sheet.bottom + 1),
            reason: 'Play at $ms',
          );
        }
        if (ms >= 128) expect(opacity(play), greaterThan(.65));
      }
      await t.pumpAndSettle();
      expect(mini, findsNothing);
      expect(button('Play').hitTestable(), findsOneWidget);
      await click(t, 'Minimize');
    }
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('A released phone jacket travels with the sheet to either dock', (
    t,
  ) async {
    await openPhone(t);
    await click(t, 'Details');
    await click(t, 'Listen');
    final player = find.byType(ListenView);
    final mini = find.byType(MiniPlayer);
    final cover = find.byType(BookCover);
    final full = t.getRect(find.descendant(of: player, matching: cover));
    final surface = find.byKey(const ValueKey('listening-surface'));
    final session = t.widget<ListenView>(player).reader;

    Rect jacket() => t.getRect(cover.last);
    Future<void> pump(int ms) => t.pump(Duration(milliseconds: ms));

    Future<void> verifyFlight(Rect large, int time, {int? openingMs}) async {
      await pump(time);
      final sheet = t.widget<Transform>(surface).transform.getTranslation().y;
      final frame = jacket();
      expect(frame.top, greaterThanOrEqualTo(sheet - 1));
      expect(frame.height, inExclusiveRange(30, large.height));
      final progress = (frame.height - 36) / (large.height - 36);
      if (openingMs == null) {
        expect(frame.top - sheet, closeTo(7 + (large.top - 7) * progress, 3));
        return;
      }
      const ease = Cubic(.2, .78, .2, 1);
      final start = t.getTopLeft(mini).dy;
      final art = ease.transform((openingMs / 422).clamp(0, 1));
      final background = ease.transform((openingMs / 390).clamp(0, 1));
      expect(sheet, closeTo(start * (1 - background), 1));
      expect(progress, closeTo(art, .006));
      expect(frame.top, closeTo(start + 7 + (large.top - start - 7) * art, 2));
      final caption = t.getRect(find.byType(ListeningControls));
      expect(caption.top - frame.bottom, inInclusiveRange(15, 60));
    }

    final drag = await t.startGesture(t.getCenter(find.byType(PlayerPull)));
    await drag.moveBy(const Offset(0, 30));
    await drag.moveBy(const Offset(0, 300));
    await pump(40);
    final held = t.getRect(find.descendant(of: player, matching: cover));
    expect(held.top, greaterThan(full.top + 280));
    await drag.up();
    await pump(0);
    await pump(1);
    expect(jacket().top, closeTo(held.top, 9));
    await verifyFlight(full, 78);
    await verifyFlight(full, 85);
    await t.pumpAndSettle();
    expect(t.widget<MiniPlayer>(mini).item.player.r, same(session));
    expect(session.playing, isFalse);

    await t.tap(button('Continue listening'));
    await pump(0);
    await verifyFlight(full, 95, openingMs: 95);
    expect(jacket().height, greaterThan(full.height * .64));
    final controls = t.getRect(find.byType(ListeningControls));
    expect(
      controls.top,
      inInclusiveRange(jacket().bottom, jacket().bottom + 95),
    );
    expect(
      t.getCenter(find.descendant(of: player, matching: button('Play'))).dy,
      lessThan(t.view.physicalSize.height),
    );
    expect(mini, findsOneWidget);
    await verifyFlight(full, 95, openingMs: 190);
    await t.pumpAndSettle();
    expect(t.widget<ListenView>(player).reader, same(session));
    expect(t.getRect(find.descendant(of: player, matching: cover)), full);
    expect(find.byType(MiniPlayer, skipOffstage: false), findsNothing);

    await click(t, 'Minimize');
    await click(t, 'Home');
    await t.timedDragFrom(
      const Offset(190, 505),
      const Offset(0, -329),
      const Duration(milliseconds: 480),
    );
    await t.pumpAndSettle();
    expect(t.widget<MiniPlayer>(mini).compact, isTrue);
    await t.tap(button('Continue listening'));
    await pump(0);
    await verifyFlight(full, 52, openingMs: 52);
    expect(
      t.getRect(find.byType(ListeningControls)).top,
      greaterThanOrEqualTo(jacket().bottom),
    );
    await verifyFlight(full, 43, openingMs: 95);
    await t.pumpAndSettle();
    expect(t.widget<ListenView>(player).reader, same(session));
    expect(session.playing, isFalse);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'Reduce Motion moves the paused player directly between surfaces',
    (t) async {
      t.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      await openPhone(t);
      await click(t, 'Details');
      await click(t, 'Listen');
      final player = find.byType(ListenView);
      final session = t.widget<ListenView>(player).reader;
      await t.tap(button('Minimize'));
      await t.pump();
      await t.pump(const Duration(milliseconds: 16));
      expect(player, findsNothing);
      expect(
        t.widget<MiniPlayer>(find.byType(MiniPlayer)).item.player.r,
        same(session),
      );
      await t.tap(button('Continue listening'));
      await t.pumpAndSettle();
      expect(t.widget<ListenView>(player).reader, same(session));
      await click(t, 'Minimize');
      final bar = find.byType(MiniPlayer);
      final cover = find.descendant(of: bar, matching: find.byType(Hero));
      final thumb = t.getRect(cover);
      final drag = await t.startGesture(t.getCenter(bar));
      await drag.moveBy(const Offset(0, -30));
      await drag.moveBy(const Offset(0, -180));
      await t.pump(const Duration(milliseconds: 80));
      expect(t.getRect(cover), thumb);
      expect(player, findsNothing);
      await drag.up();
      await t.pump();
      await t.pump(const Duration(milliseconds: 16));
      expect(find.byType(MiniPlayer, skipOffstage: false), findsNothing);
      expect(t.widget<ListenView>(player).reader, same(session));
      expect(session.playing, isFalse);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
}
