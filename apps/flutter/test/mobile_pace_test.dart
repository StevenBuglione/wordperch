import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/focus_design.dart';
import 'package:wordperch_playground/domain/focus_pace.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/focus/guides.dart';
import 'package:wordperch_playground/reader/focus/mobile_word.dart';
import 'package:wordperch_playground/reader/focus/pace_ruler.dart';
import 'package:wordperch_playground/reader/focus/pace_scale.dart';
import 'package:wordperch_playground/reader/focus/palette.dart';
import 'package:wordperch_playground/reader/focus/recognition.dart';
import 'package:wordperch_playground/reader/focus/speed.dart';
import 'package:wordperch_playground/reader/focus/stage.dart';
import 'package:wordperch_playground/reader/focus/word.dart';

import 'focus_controls_test.dart' show startFocus;
import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts;
import 'reader_settings_test.dart' show back, settings, tap;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);

  test(
    'Each grade covers its full range and respects a custom upper limit',
    () {
      for (final maximum in ReadingSettings.phoneLimits) {
        final range = FocusPace(maximum);
        final choices = <int>{};
        for (final band in range.grades) {
          for (var i = -1; i <= 101; i++) {
            choices.add(range.at(band, i / 100));
          }
        }
        expect(choices, {for (int i = 150; i <= maximum; i += 10) i});
        expect(range.shift(maximum, 1), maximum);
        expect(range.shift(150, -1), 150);
        expect(range.drag(250, 10000), 150);
        expect(range.drag(150, -10000), maximum);
      }
    },
  );

  test(
    'Mobile remembers the selected rate without lifting voice or larger display limits',
    () async {
      await DeviceStorage({}).isolate(() async {
        final settings = await ReadingSettings.open(null);
        settings.set('focusWpm', '1190');
        final reopened = await ReadingSettings.open('book');
        expect(reopened.phoneSpeed, 1190);
        expect(reopened.speed, 600);
        reopened.set('focusVoice', 'on');
        expect(reopened.phoneSpeed, 600);
        reopened.set('focusVoice', 'off');
        expect(reopened.phoneSpeed, 1190);
        reopened.set('focusTop', '900');
        expect(reopened.phoneSpeed, 900);
        reopened.set('focusTop', '400');
        expect(reopened.phoneSpeed, 400);
        expect(FocusPace(reopened.phoneTop).grades, [
          PaceGrade.beginner,
          PaceGrade.intermediate,
        ]);
      });
    },
  );

  testWidgets(
    'Settings and Focus use the same grade choices and device limit',
    (t) async {
      final saved = await settings(t, Display.small);
      await tap(t, 'Reading');
      await tap(t, 'Pace');
      await click(t, 'Expert');
      await click(t, 'Faster');
      await back(t);
      expect(saved['reader.focusWpm'], '760');
      expect(saved['reader.wpm'], isNull);
      await back(t);
      await tap(t, 'Accessibility');
      await tap(t, 'Top speed');
      await tap(t, '400 wpm');
      expect(saved['reader.focusWpm'], '400');
      await back(t);
      await tap(t, 'Reading');
      await tap(t, 'Pace');
      expect(button('Expert'), findsNothing);
      expect(button('Faster'), findsNothing);
      await click(t, 'Slower');
      expect(saved['reader.focusWpm'], '390');
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets(
    'Grades remember adjustments, stay clear of the word, and play at 1200 wpm',
    (t) async {
      final r = (await startFocus(t)).r;
      final offset = r.offset;
      await t.tap(find.byType(FocusSpeed));
      await t.pumpAndSettle();
      expect(
        t
            .getRect(find.byType(PaceRuler))
            .overlaps(t.getRect(find.byType(FocusWord))),
        isFalse,
      );
      await click(t, 'Beginner');
      expect(r.wpm, 250);
      await click(t, 'Slower');
      await click(t, 'Expert');
      expect(r.wpm, 750);
      await click(t, 'Beginner');
      expect(r.wpm, 240);
      await click(t, 'Expert');
      final rail = t.getRect(find.byType(PaceScale));
      final gesture = await t.startGesture(rail.center);
      await gesture.moveTo(rail.centerRight - const Offset(6, 0));
      await t.pump();
      expect(r.wpm, 750);
      await gesture.cancel();
      await t.pumpAndSettle();
      expect(r.wpm, 750);
      await t.dragFrom(rail.center, Offset(rail.width / 2, 0));
      await t.pumpAndSettle();
      expect(r.wpm, 1200);
      expect(button('Faster'), findsNothing);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(r.offset, offset);
      expect(r.word, 'A');
      r.toggle();
      await t.pump(const Duration(milliseconds: 49));
      expect(r.word, 'A');
      await t.pump(const Duration(milliseconds: 1));
      expect(r.word, 'book');
      r.pause();
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets(
    'Live edge preview cancels without restarting playback or changing the saved rate',
    (t) async {
      final r = (await startFocus(t)).r;
      r.toggle();
      await t.pump();
      final stage = t.getRect(find.byType(FocusStage));
      final drag = await t.startGesture(
        stage.centerRight - const Offset(14, 0),
      );
      await drag.moveBy(const Offset(0, -80));
      await t.pump(const Duration(milliseconds: 172));
      expect(r.word, 'book');
      expect(r.playback.previewPace, 400);
      expect(r.wpm, 350);
      await drag.cancel();
      await t.pump(const Duration(milliseconds: 150));
      expect(r.word, 'lies');
      expect(r.playback.previewPace, isNull);
      expect(r.wpm, 350);
      expect(r.playing, isTrue);
      r.pause();
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets('An open ruler follows rotation, enlarged text and safe areas', (
    t,
  ) async {
    final frame = await startFocus(t);
    final r = frame.r;
    final initial = r.offset;
    frame.session.focusProfile.change((c) => c.select(FocusPreset.night.index));
    await t.pumpAndSettle();
    await t.tap(find.byType(FocusSpeed));
    await t.pumpAndSettle();
    await click(t, 'Expert');
    for (final (size, padding) in [
      (const Size(360, 800), const FakeViewPadding(top: 28, bottom: 22)),
      (
        const Size(874, 402),
        const FakeViewPadding(left: 54, right: 54, bottom: 21),
      ),
      (const Size(402, 874), const FakeViewPadding(top: 54, bottom: 34)),
    ]) {
      t.view.physicalSize = size;
      t.view.padding = padding;
      await t.pumpAndSettle();
      final menu = t.getRect(find.byType(PaceRuler));
      expect(
        menu.top - t.getRect(find.byType(FocusWord)).bottom,
        greaterThanOrEqualTo(12),
        reason: '$size',
      );
      expect(menu.bottom, lessThan(size.height - padding.bottom));
      expect(menu.left, greaterThan(padding.left));
      expect(menu.right, lessThan(size.width - padding.right));
      expect(r.wpm, 750);
      expect(r.offset, initial);
    }
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(
          disableAnimations: true,
          highContrast: true,
        );
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await t.pumpAndSettle();
    for (final label in [
      'Beginner',
      'Intermediate',
      'Expert',
      'Faster',
      'Slower',
    ]) {
      expect(
        t.getRect(button(label).hitTestable()).shortestSide,
        greaterThanOrEqualTo(44),
      );
    }
    await click(t, 'Faster');
    expect(r.wpm, 760);
    expect(t.takeException(), isNull);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(r.offset, initial);
    expect(r.playing, isFalse);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets(
    'Long words and both guides keep one pivot, while phrases stay centered',
    (t) async {
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final style = const FocusDesign(
        FocusPreset.night,
      ).toggle(FocusMark.top, true).toggle(FocusMark.bottom, true);
      for (final size in [
        const Size(402, 874),
        const Size(360, 800),
        const Size(874, 402),
      ]) {
        t.view.physicalSize = size;
        final wide = size.width > size.height;
        final dial = wide ? FocusDial.landscapeAnchor : FocusDial.anchor;
        for (final value in [
          'extraordinary',
          'Responsibility',
          'Unexpectedly,',
          'a book',
          'the open book',
          'move',
        ]) {
          final phrase = value.contains(' ');
          final design = value == 'move' ? style.set(dial, 42) : style;
          final at = phrase ? .5 : design.value(dial) / 100;
          final target = 14 + (size.width - 28) * at;
          await t.pumpWidget(
            MaterialApp(
              home: Scaffold(
                body: MobileWord(
                  value,
                  FocusPaint(design),
                  defaultSerif: true,
                  phrase: phrase,
                  landscape: wide,
                ),
              ),
            ),
          );
          final rich = find.descendant(
            of: find.byType(FocusWord),
            matching: find.byType(RichText),
          );
          final bounds = t.getRect(rich);
          expect(bounds.left, greaterThanOrEqualTo(13));
          expect(bounds.right, lessThanOrEqualTo(size.width - 13));
          final text = t.renderObject<RenderParagraph>(rich);
          expect(text.didExceedMaxLines, isFalse);
          final pivot = recognitionRange(value, phrase: phrase);
          final x = pivot == null
              ? bounds.center.dx
              : bounds.left +
                    text
                        .getBoxesForSelection(
                          TextSelection(
                            baseOffset: pivot.start,
                            extentOffset: pivot.end,
                          ),
                        )
                        .first
                        .toRect()
                        .center
                        .dx;
          expect(x, closeTo(target, .6), reason: value);
          final ticks = find.descendant(
            of: find.byType(FocusGuide),
            matching: find.byType(ColoredBox),
          );
          expect(ticks, findsNWidgets(2));
          for (final tick in [ticks.first, ticks.last]) {
            expect(t.getCenter(tick).dx, closeTo(target, .1));
          }
        }
      }
    },
  );
}
