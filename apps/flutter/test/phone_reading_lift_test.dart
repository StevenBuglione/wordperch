import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/focus/stage.dart';
import 'package:wordperch_playground/reader/home_hero.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_timeline.dart';
import 'package:wordperch_playground/reader/player_motion.dart';
import 'package:wordperch_playground/reader/quiet_page.dart';
import 'package:wordperch_playground/reader/reading_lift.dart';
import 'package:wordperch_playground/reader/reading_still.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';
import 'package:wordperch_playground/studio/fixture.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'library_test.dart' show click;

import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);

  testWidgets(
    'A restored Page prepares its exact size and reflows after a resize',
    (t) async {
      await DeviceStorage({
        'reader.way': 'page',
        'reader.layout': 'pages',
        'welcomed': '1',
      }).isolate(() async {
        await openPhone(t);
        final strip = find.byType(ResumeStrip);
        final body = find.byType(PageBody);
        await t.tap(strip);
        await t.pumpAndSettle();
        final reader = t.widget<PageBody>(body).reader;
        expect(reader.look.paged, isTrue);
        final old = reader.pages.current!;
        reader.pages.current = null;
        await click(t, 'Close book');
        final ready = t.widget<ResumeStrip>(strip).spot.ready!;
        final prepared = ready.pages.current!;
        expect(prepared, isNot(same(old)));
        expect(prepared.size, old.size);
        await t.tap(strip);
        await t.pumpAndSettle();
        final resumed = t.widget<PageBody>(body).reader;
        expect(resumed.pages.current, same(prepared));
        t.view.physicalSize = const Size(375, 812);
        await t.pumpAndSettle();
        expect(resumed.pages.current, isNot(same(prepared)));
        expect(
          resumed.pages.current!.size.width,
          lessThan(prepared.size.width),
        );
        await t.pumpWidget(const SizedBox.shrink());
      });
    },
    variant: TargetPlatformVariant.only(TargetPlatform.iOS),
  );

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
          final lift = find
              .descendant(of: strip, matching: find.byType(IgnorePointer))
              .first;
          expect(t.getTopLeft(home), under);
          expect(t.getRect(lift).top, closeTo(origin.top - 150, .01));
          await drag.up();
          await t.pump();
          final sheet = find.byType(ReadingSheet);
          expect(t.getRect(lift).top, closeTo(release.top, .01));
          await t.pump();
          final arrival = t.widget<ReadingSheet>(sheet).launch;
          expect(arrival.dock, origin);
          expect(arrival.release, release);
          final surface = find.byKey(const ValueKey('reading-surface'));
          double surfaceTop() =>
              (t
                          .widget<ClipRRect>(
                            find
                                .ancestor(
                                  of: surface,
                                  matching: find.byType(ClipRRect),
                                )
                                .first,
                          )
                          .clipper!
                      as PlayerBounds)
                  .rect
                  .top;
          expect(
            find.descendant(of: sheet, matching: find.byType(BookCover)),
            findsNothing,
          );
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

    testWidgets(
      'The $mode lift shows saved content before the server replies',
      (t) async {
        await DeviceStorage({
          'reader.way': mode,
          'welcomed': '1',
        }).isolate(() async {
          const d = Display.phone;
          t.view.devicePixelRatio = 1;
          t.view.physicalSize = Size(d.w, d.h);
          t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
          addTearDown(t.view.reset);
          final sample = StudioLibrary('missing');
          final wait = Completer<void>();
          var delayed = false, blocks = 0, writes = 0;
          final api = fixture(
            strict: false,
            intercept: (req) async {
              final path = req.url.path;
              if (path.endsWith('/block0')) blocks++;
              if (delayed && path.endsWith('/prepare')) await wait.future;
              if (delayed && path.contains('/read-ranges')) writes++;
              if (delayed &&
                  path.endsWith('/progress') &&
                  req.method == 'GET') {
                return jsonReply({'href': 'a', 'offset': 13, 'revision': 3});
              }
              return sample.handle(req);
            },
          );
          addTearDown(api.close);
          await t.pumpWidget(ReaderApplication(api));
          await t.pumpAndSettle();
          final strip = find.byType(ResumeStrip);
          await t.tap(strip);
          await t.pumpAndSettle();
          final focus = mode == 'focus';
          final body = find.byType(focus ? FocusStage : PageBody);
          expect(body, findsOneWidget);
          final current = focus
              ? t.widget<FocusStage>(body).r
              : t.widget<PageBody>(body).reader;
          final original = current.text;
          final measured = current.pages.current;
          final timeline = find.byType(PageTimeline);
          final controls = find.byType(QuietPage);
          if (!focus) expect(measured, isNotNull);
          await click(t, 'Close book');
          expect(t.widget<ResumeStrip>(strip).spot.ready?.source, original);
          expect(blocks, 1);
          delayed = true;
          final origin = t.getCenter(strip);
          final gesture = await t.startGesture(origin);
          await gesture.moveBy(const Offset(0, -180));
          await t.pump();
          expect(body, findsOneWidget);
          final lifted = DockOpening.lift(
            t.getRect(strip),
            t.view.physicalSize,
            180,
          );
          if (focus) {
            expect(
              (t.getCenter(body).dy - lifted.center.dy).abs(),
              lessThan(10),
            );
          } else {
            expect(
              t.widget<PageBody>(body).reader.pages.current,
              same(measured),
            );
            expect(controls, findsOneWidget);
            expect(timeline, findsOneWidget);
            expect(
              t.getTopLeft(body).dy - lifted.top,
              inInclusiveRange(76, 102),
            );
          }
          await gesture.cancel();
          await t.pumpAndSettle();
          expect(find.byType(ReadingStill), findsNothing);
          await t.tap(strip);
          await t.pump();
          await t.pump(const Duration(milliseconds: 40));
          expect(body, findsOneWidget);
          expect(
            find.descendant(
              of: find.byType(ReadingSheet),
              matching: find.byType(BookCover),
            ),
            findsNothing,
          );
          await t.pump(const Duration(seconds: 1));
          expect(body, findsOneWidget);
          final bounds = focus ? null : (t.getRect(body), t.getRect(timeline));
          expect(writes, 0);
          expect(button('Close book').hitTestable(), findsOneWidget);
          wait.complete();
          await t.pumpAndSettle();
          expect(find.byType(ReadingStill), findsNothing);
          final resumed = focus
              ? t.widget<FocusStage>(body).r
              : t.widget<PageBody>(body).reader;
          if (!focus) {
            expect(resumed.pages.current, same(measured));
            expect(controls, findsOneWidget);
            expect((t.getRect(body), t.getRect(timeline)), bounds);
          }
          expect(resumed.offset, 13);
          expect(resumed.text, original);
          expect(resumed.playing, isFalse);
          expect(blocks, 1);
          await t.pumpWidget(const SizedBox.shrink());
        });
      },
      variant: TargetPlatformVariant.only(TargetPlatform.iOS),
    );
  }
}
