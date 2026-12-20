import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/mode_transition.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/player_pull.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'review_test.dart' show button;

void main() {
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

    Future<void> verifyFlight(Rect large, int time) async {
      await pump(time);
      final sheet = t.widget<Transform>(surface).transform.getTranslation().y;
      final frame = jacket();
      expect(frame.top, greaterThanOrEqualTo(sheet - 1));
      expect(frame.height, inExclusiveRange(30, large.height));
      final progress = (frame.height - 36) / (large.height - 36);
      expect(frame.top - sheet, closeTo(7 + (large.top - 7) * progress, 3));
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
    await verifyFlight(full, 95);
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
    await verifyFlight(full, 95);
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
    await verifyFlight(full, 95);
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
      await t.pump();
      await t.pump(const Duration(milliseconds: 16));
      expect(find.byType(MiniPlayer, skipOffstage: false), findsNothing);
      expect(t.widget<ListenView>(player).reader, same(session));
      expect(session.playing, isFalse);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
}
