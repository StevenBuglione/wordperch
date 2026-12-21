import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/focus/stage.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts, openPhone;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);
  final strip = find.byType(ResumeStrip);
  testWidgets('Large text keeps one open action for a paused Focus book', (
    t,
  ) async {
    t.platformDispatcher.textScaleFactorTestValue = 1.5;
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await DeviceStorage({
      'reader.way': 'focus',
      'reader.focusWpm': '330',
      'welcomed': '1',
    }).isolate(() async {
      await openPhone(t);
      final expand = find.descendant(
        of: strip,
        matching: find.byIcon(Icons.keyboard_arrow_up),
      );
      expect(expand.hitTestable(), findsOneWidget);
      expect(
        find.descendant(of: strip, matching: find.text('Focus')),
        findsNothing,
      );
      await t.timedDragFrom(
        const Offset(190, 520),
        const Offset(0, -56),
        const Duration(seconds: 1),
      );
      await t.pumpAndSettle();
      expect(t.widget<ResumeStrip>(strip).collapse, 1);
      expect(expand.hitTestable(), findsOneWidget);
      await t.tap(expand);
      await t.pumpAndSettle();
      final reader = t.widget<FocusStage>(find.byType(FocusStage)).r;
      expect(reader.playing, isFalse);
      expect(reader.wpm, 330);
      await t.pumpWidget(const SizedBox.shrink());
    });
  });

  testWidgets('Now Reading survives a tab change and cancels a short drag', (
    t,
  ) async {
    await DeviceStorage({
      'reader.way': 'focus',
      'reader.focusWpm': '450',
      'welcomed': '1',
    }).isolate(() async {
      await openPhone(t);
      final spot = t.widget<ResumeStrip>(strip).spot;
      expect(spot.way, ReadingWay.focus);
      expect(spot.wpm, 450);
      await click(t, 'Library');
      expect(t.widget<ResumeStrip>(strip).spot.book.id, spot.book.id);
      final drag = await t.startGesture(t.getCenter(strip));
      await drag.moveBy(const Offset(0, -23));
      await drag.cancel();
      await t.pumpAndSettle();
      expect(strip.hitTestable(), findsOneWidget);
      await t.fling(strip, const Offset(0, 112), 800);
      await t.pumpAndSettle();
      expect(strip, findsNothing);
      await click(t, 'Home');
      expect(strip, findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    });
  });
  testWidgets('The pill restores the paused word and speed, then the page', (
    t,
  ) async {
    await DeviceStorage({'welcomed': '1'}).isolate(() async {
      await openPhone(t);
      await click(t, 'Continue reading');
      final r = t.widget<PageBody>(find.byType(PageBody)).reader;
      await click(t, 'Reading mode');
      await click(t, 'Focus');
      await t.drag(find.text('${r.wpm} wpm'), const Offset(0, -48));
      await t.pumpAndSettle();
      expect(r.wpm, 380);
      final at = r.text.indexOf('traced');
      r.seek(at);
      await t.pumpAndSettle();
      final speed = r.wpm;
      expect(t.getCenter(button('Play')).dx, closeTo(201, 1));
      await click(t, 'Close book');
      expect(t.widget<ResumeStrip>(strip).spot.wpm, speed);
      await t.fling(strip, const Offset(0, -130), 850);
      await t.pumpAndSettle();
      final resumed = t.widget<FocusStage>(find.byType(FocusStage)).r;
      expect(resumed.offset, at);
      expect(resumed.wpm, speed);
      expect(resumed.playing, isFalse);
      await click(t, 'Reading mode');
      await click(t, 'Listen');
      expect(find.byType(ListenView), findsOneWidget);
      expect(t.getCenter(button('Play')).dx, closeTo(201, 1));
      await click(t, 'Reading mode');
      await click(t, 'Page');
      await click(t, 'Close book');
      expect(t.widget<ResumeStrip>(strip).spot.way, ReadingWay.page);
      await t.tap(strip);
      await t.pumpAndSettle();
      expect(t.widget<PageBody>(find.byType(PageBody)).reader.offset, at);
      await t.pumpWidget(const SizedBox.shrink());
    });
  });
}
