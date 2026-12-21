import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/focus/chapter_clock.dart';
import 'package:wordperch_playground/reader/focus/frame.dart';
import 'package:wordperch_playground/reader/focus/pace_ruler.dart';
import 'package:wordperch_playground/reader/focus/speed.dart';
import 'package:wordperch_playground/reader/page_timeline.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

Future<FocusFrame> startFocus(WidgetTester t, {bool multi = false}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(402, 874);
  addTearDown(t.view.reset);
  await t.pumpWidget(ReaderApplication(fixture(layout: multi ? 'epub' : null)));
  await t.pumpAndSettle();
  for (final name in [
    'Library',
    'The Lantern',
    'Resume',
    'Reading mode',
    'Focus',
  ]) {
    await click(t, name);
  }
  return t.widget<FocusFrame>(find.byType(FocusFrame));
}

void main() {
  testWidgets('mobile Focus shows a chapter clock paused and playing', (
    t,
  ) async {
    final r = (await startFocus(t)).r;
    final clock = find.byType(ChapterClock);
    String label() => t.widget<ChapterClock>(clock.last).label;
    expect(label(), matches(RegExp(r'^Chapter 0% · [0-9]+:[0-5][0-9] left$')));
    final start = r.playback.timeLeft();
    r.pace(150);
    await t.pumpAndSettle();
    expect(r.playback.timeLeft(), greaterThan(start));
    final slow = label();
    r.seek(r.text.length ~/ 2);
    await t.pumpAndSettle();
    expect(label(), isNot(slow));
    r.toggle();
    await t.pump();
    await t.pump(const Duration(milliseconds: 160));
    expect(r.playing, isTrue);
    expect(
      find.ancestor(of: clock.last, matching: find.byType(PageTimeline)),
      findsNothing,
    );
    expect(
      label(),
      matches(RegExp(r'^Chapter [1-9]\d?% · [0-9]+:[0-5][0-9] left$')),
    );
    r.pause();
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'at the chapter boundary pause keeps the last word, continue opens the next chapter',
    (t) async {
      final r = (await startFocus(t, multi: true)).r;
      r.seek(r.text.length - 2);
      r.toggle();
      await t.pump(const Duration(milliseconds: 450));
      await t.pumpAndSettle();
      expect(button('Continue'), findsOneWidget);
      expect(button('Look back at Chapter 1'), findsOneWidget);
      expect(r.playing, isFalse);
      await click(t, 'Pause');
      expect(r.href, 'a');
      expect(r.word, 'river.');
      expect(r.offset, lessThan(r.text.length));
      expect(r.completed, isEmpty);
      r.toggle();
      await t.pump(const Duration(milliseconds: 450));
      await t.pumpAndSettle();
      await t.tap(button('Continue'));
      await t.pump();
      await t.pump(const Duration(milliseconds: 200));
      expect(r.href, 'b');
      expect(r.playing, isTrue);
      r.pause();
      await t.pumpWidget(const SizedBox());
      await t.pump(const Duration(seconds: 2));
    },
  );

  testWidgets(
    'speed preview can commit, cancel, choose and respect the device cap',
    (t) async {
      final r = (await startFocus(t)).r;
      final pace = find.byType(FocusSpeed);
      final gesture = await t.startGesture(t.getCenter(pace));
      await gesture.moveBy(const Offset(0, -64));
      await t.pump();
      expect(find.text('390 wpm'), findsOneWidget);
      expect(r.wpm, 350);
      await gesture.cancel();
      await t.pumpAndSettle();
      expect(r.wpm, 350);
      await t.drag(pace, const Offset(0, -64));
      await t.pumpAndSettle();
      expect(r.wpm, 390);
      r.pace(500);
      r.adjust('focusTop', '400');
      await t.pumpAndSettle();
      await t.tap(pace);
      await t.pumpAndSettle();
      expect(r.wpm, 400);
      expect(button('500 words a minute'), findsNothing);
      expect(find.byType(PaceRuler), findsOneWidget);
      expect(button('Faster'), findsNothing);
      await click(t, 'Slower');
      expect(r.wpm, 390);
      await click(t, 'Faster');
      expect(r.wpm, 400);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(find.byType(PaceRuler), findsNothing);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets(
    'menu choices persist, Back retreats a level and Page returns quietly',
    (t) async {
      final r = (await startFocus(t)).r;
      await click(t, 'Display');
      await click(t, 'Words at once, 1');
      await click(t, 'Three');
      expect(r.word, 'A book lies');
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(button('Words at once, 3'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      await click(t, 'More');
      await click(t, 'Pause at punctuation, On');
      await click(t, 'Off');
      expect(r.look.linger, isFalse);
      await t.tapAt(const Offset(15, 405));
      await t.pumpAndSettle();
      await click(t, 'Reading mode');
      await t.tap(find.text('Page').last);
      await t.pumpAndSettle();
      expect(r.focus, isFalse);
      expect(button('Reading mode'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets('keys, swipes and chapter preview use the same anchor', (
    t,
  ) async {
    final r = (await startFocus(t)).r;
    final initial = r.offset;
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await t.pumpAndSettle();
    expect(r.offset, greaterThan(initial));
    await t.dragFrom(const Offset(110, 350), const Offset(110, 0));
    await t.pumpAndSettle();
    expect(r.offset, initial);
    final bar = find.byType(PageTimeline);
    final gesture = await t.startGesture(t.getCenter(bar));
    await gesture.moveBy(const Offset(55, 0));
    await t.pump();
    expect(r.offset, initial);
    await gesture.up();
    await t.pumpAndSettle();
    expect(r.offset, greaterThan(r.text.length ~/ 2));
    await t.sendKeyEvent(LogicalKeyboardKey.space);
    await t.pump();
    expect(r.playing, isTrue);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowLeft);
    await t.pump();
    expect(r.playing, isTrue);
    await t.sendKeyEvent(LogicalKeyboardKey.mediaPlayPause);
    await t.pumpAndSettle();
    expect(r.playing, isFalse);
    await t.pumpWidget(const SizedBox());
  });
}
