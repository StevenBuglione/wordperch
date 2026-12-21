import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/reader/focus/stage.dart';
import 'package:wordperch_playground/reader/home_hero.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/player_motion.dart';
import 'package:wordperch_playground/reader/reading_lift.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';

import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);

  for (final mode in ['page', 'focus']) {
    testWidgets('The $mode opening starts exactly where the lift ended', (
      t,
    ) async {
      await DeviceStorage({'reader.way': mode, 'welcomed': '1'}).isolate(
        () async {
          await openPhone(t);
          final strip = find.byType(ResumeStrip);
          final home = find.byType(HomeHero);
          final screen = Offset.zero & t.view.physicalSize;
          final origin = t.getRect(strip);
          final under = t.getTopLeft(home);
          final drag = await t.startGesture(origin.center);
          await drag.moveBy(const Offset(0, -34));
          await t.pump();
          await drag.moveBy(const Offset(0, -116));
          await t.pump(const Duration(milliseconds: 130));
          final release = DockOpening.lift(origin, screen.size, 150);
          final jacket = find
              .descendant(of: strip, matching: find.byType(IgnorePointer))
              .first;
          expect(t.getTopLeft(home), under);
          expect(t.getRect(jacket).top, closeTo(origin.top - 150, .01));
          await drag.up();
          await t.pump();
          final sheet = find.byType(ReadingSheet);
          expect(t.getRect(jacket).top, closeTo(release.top, .01));
          await t.pump();
          final arrival = t.widget<ReadingSheet>(sheet).launch;
          expect(arrival.dock, origin);
          expect(arrival.release, release);
          final surface = find.byKey(const ValueKey('reading-surface'));
          double surfaceTop() =>
              t.widget<Transform>(surface).transform.getTranslation().y;
          var top = surfaceTop();
          expect(top, closeTo(release.top, .01));
          for (final step in [32, 57, 90, 100, 155]) {
            await t.pump(Duration(milliseconds: step));
            final now = surfaceTop();
            expect(now, lessThanOrEqualTo(top));
            top = now;
          }
          expect(top, 0);
          await t.pumpAndSettle();
          if (mode == 'page') {
            expect(find.byType(PageBody), findsOneWidget);
          } else {
            expect(
              t.widget<FocusStage>(find.byType(FocusStage)).r.playing,
              isFalse,
            );
          }
          await t.tap(button('Close book').hitTestable());
          await t.pumpAndSettle();
          expect(t.getRect(strip), origin);
          await t.pumpWidget(const SizedBox.shrink());
        },
      );
    }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));
  }

  testWidgets(
    'A delayed reopen covers transient loading controls but still allows cancellation',
    (t) async {
      const dock = Rect.fromLTWH(20, 720, 362, 48);
      final launch = ReadingLaunch(
        dock,
        dock,
        const SizedBox(width: 23, height: 35),
        'Book',
      );
      var tapped = false;
      await t.pumpWidget(
        MaterialApp(
          home: ReadingSheet(
            launch,
            const AlwaysStoppedAnimation(1),
            GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () => tapped = true,
              child: const Text('Cancel'),
            ),
          ),
        ),
      );
      await t.pump(const Duration(milliseconds: 360));
      expect(
        DefaultTextStyle.of(
          t.element(find.text('Book').first),
        ).style.decoration,
        TextDecoration.none,
      );
      await t.tapAt(const Offset(20, 20));
      expect(tapped, isFalse);
      await t.pump(const Duration(milliseconds: 300));
      await t.pump(const Duration(milliseconds: 170));
      await t.tapAt(const Offset(20, 20));
      expect(tapped, isTrue);
      await t.pumpWidget(const SizedBox.shrink());
      launch.ready.complete();
      await t.pump();
      expect(t.takeException(), isNull);
    },
  );
}
