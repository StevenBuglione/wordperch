import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/player_pull.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'review_test.dart' show button;

void main() {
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
