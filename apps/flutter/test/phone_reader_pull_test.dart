import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/focus/stage.dart';
import 'package:wordperch_playground/reader/home_hero.dart';
import 'package:wordperch_playground/reader/mini_player.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);

  final book = find.byType(ReadingPage);
  final page = find.byType(PageBody);
  final home = find.byType(HomeHero);

  for (final d in [Display.phone, Display.small, Display.landscape]) {
    for (final mode in ['Scroll', 'Pages', 'Focus']) {
      testWidgets(
        '$mode follows a down swipe, cancels and closes on ${d.name}',
        (t) async {
          await openPhone(t);
          t.view.physicalSize = Size(d.w, d.h);
          t.view.padding = FakeViewPadding(
            top: d.top,
            bottom: d.bottom,
            left: d.side,
            right: d.side,
          );
          await t.pumpAndSettle();
          final under = t.getTopLeft(home);
          await click(t, 'Continue reading');
          final r = t.widget<PageBody>(page).reader;
          if (mode == 'Focus') {
            await click(t, 'Reading mode');
            await click(t, 'Focus');
          } else if (mode == 'Pages') {
            r.adjust('layout', 'pages');
            await t.pumpAndSettle();
          }
          final start = t.getCenter(
            mode == 'Focus' ? find.byType(FocusStage) : page,
          );
          final origin = t.getTopLeft(book);
          final at = r.offset;
          for (final commit in [false, true]) {
            final drag = await t.startGesture(start);
            await drag.moveBy(const Offset(0, 30));
            await t.pump();
            await drag.moveBy(Offset(0, d.h * .24));
            await t.pump(const Duration(milliseconds: 32));
            expect(t.getTopLeft(book).dy, greaterThan(origin.dy + d.h * .2));
            expect(t.getTopLeft(home), under);
            expect(r.offset, at);
            if (commit) {
              await drag.up();
            } else {
              await drag.cancel();
              await t.pumpAndSettle();
              expect(t.getTopLeft(book), origin);
              expect(r.offset, at);
            }
          }
          await t.pumpAndSettle();
          expect(book, findsNothing);
          expect(find.byType(MiniPlayer), findsNothing);
          expect(t.getTopLeft(home), under);
          await t.pumpWidget(const SizedBox.shrink());
        },
        variant: TargetPlatformVariant.only(
          d == Display.small ? TargetPlatform.android : TargetPlatform.iOS,
        ),
      );
    }
  }

  testWidgets(
    'Scrolling back toward the start never closes Page in the same drag',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final r = t.widget<PageBody>(page).reader;
      await t.timedDragFrom(
        const Offset(195, 620),
        const Offset(0, -270),
        const Duration(milliseconds: 820),
      );
      await t.pumpAndSettle();
      expect(r.offset, greaterThan(0));
      await t.timedDragFrom(
        const Offset(195, 240),
        const Offset(0, 470),
        const Duration(milliseconds: 800),
      );
      await t.pumpAndSettle();
      expect(book, findsOneWidget);
      expect(r.offset, 0);
      await t.timedDragFrom(
        const Offset(195, 620),
        const Offset(0, -270),
        const Duration(milliseconds: 820),
      );
      await t.pumpAndSettle();
      final saved = r.offset;
      expect(saved, greaterThan(0));
      final header = t.getCenter(button('Close book').hitTestable());
      await t.dragFrom(Offset(200, header.dy), const Offset(0, 270));
      await t.pumpAndSettle();
      expect(book, findsNothing);
      await click(t, 'Continue reading');
      expect(t.widget<PageBody>(page).reader.offset, saved);
      await t.pumpWidget(const SizedBox.shrink());
    },
    variant: TargetPlatformVariant.only(TargetPlatform.iOS),
  );

  testWidgets(
    'Focus edges adjust without closing and a central swipe pauses and saves playback',
    (t) async {
      await DeviceStorage({'welcomed': '1'}).isolate(() async {
        await openPhone(t);
        await click(t, 'Continue reading');
        final r = t.widget<PageBody>(page).reader;
        await click(t, 'Reading mode');
        await click(t, 'Focus');
        final pace = r.wpm;
        for (final x in [26.0, 380.0]) {
          await t.dragFrom(Offset(x, 220), const Offset(0, 260));
          await t.pumpAndSettle();
          expect(book, findsOneWidget);
        }
        expect(r.wpm, lessThan(pace));
        await t.tap(button('Play').hitTestable());
        await t.pump(const Duration(milliseconds: 450));
        expect(r.playing, isTrue);
        await t.dragFrom(const Offset(200, 230), const Offset(0, 270));
        await t.pumpAndSettle();
        expect(r.playing, isFalse);
        expect(book, findsNothing);
        final at = r.offset;
        expect(at, greaterThan(0));
        await t.tap(find.byType(ResumeStrip));
        await t.pumpAndSettle();
        final resumed = t.widget<FocusStage>(find.byType(FocusStage)).r;
        expect(resumed.playing, isFalse);
        expect(resumed.offset, at);
        await t.pumpWidget(const SizedBox.shrink());
      });
    },
  );

  testWidgets(
    'A page turn stays horizontal and a downward flick closes with controls open',
    (t) async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final r = t.widget<PageBody>(page).reader;
      r.adjust('layout', 'pages');
      await t.pumpAndSettle();
      await t.dragFrom(const Offset(303, 404), const Offset(-189, 21));
      await t.pumpAndSettle();
      expect(r.offset, greaterThan(0));
      await t.tapAt(t.getCenter(page));
      await t.pump(const Duration(milliseconds: 340));
      await t.pumpAndSettle();
      expect(button('More').hitTestable(), findsOneWidget);
      await t.flingFrom(const Offset(200, 320), const Offset(0, 122), 1250);
      await t.pumpAndSettle();
      expect(book, findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('Reduce Motion keeps the page still while recognizing a pull', (
    t,
  ) async {
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await openPhone(t);
    await click(t, 'Continue reading');
    final origin = t.getTopLeft(book);
    final drag = await t.startGesture(t.getCenter(page));
    await drag.moveBy(const Offset(0, 280));
    await t.pump(const Duration(milliseconds: 20));
    expect(t.getTopLeft(book), origin);
    await drag.up();
    await t.pumpAndSettle();
    expect(book, findsNothing);
    await t.pumpWidget(const SizedBox.shrink());
  });
}
