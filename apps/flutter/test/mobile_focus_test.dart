import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/device_storage.dart';
import 'package:wordperch_playground/data/focus_store.dart';
import 'package:wordperch_playground/domain/focus_design.dart';
import 'package:wordperch_playground/reader/focus/appearance.dart';
import 'package:wordperch_playground/reader/focus/guides.dart';
import 'package:wordperch_playground/reader/focus/palette.dart';
import 'package:wordperch_playground/reader/focus/recognition.dart';
import 'package:wordperch_playground/reader/focus/word.dart';

import 'focus_controls_test.dart' show startFocus;
import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show loadPhoneFonts;
import 'review_test.dart' show button;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(loadPhoneFonts);
  test(
    'the six presets have legible text, accent and progress even with custom colors',
    () {
      for (final preset in FocusPreset.values) {
        final original = FocusDesign(preset);
        for (final color in [null, 0xffffff, 0, 0x777777, 0x930028, 0xffce91]) {
          final design = original.tint(FocusInk.background, color);
          for (final slot in [
            FocusInk.accent,
            FocusInk.progress,
            FocusInk.text,
          ]) {
            final paint = FocusPaint(design.tint(slot, color));
            expect(
              inkContrast(paint.background, paint.ink(slot)),
              greaterThanOrEqualTo(4.5),
            );
          }
        }
      }
    },
  );
  test(
    'signed in reader retains themes locally without crossing accounts',
    () async {
      final data = DeviceStorage({});
      await data.isolate(() async {
        final uri = Uri.parse('https://example.invalid');
        final a = FocusStore(uri, 'A'), b = FocusStore(uri, 'B');
        final themes = await a.read();
        themes.select(1);
        themes.brightness = 0;
        themes.duplicate('Evening');
        themes.update(
          themes.current
              .toggle(FocusMark.bottom, true)
              .withFont('inter')
              .set(FocusDial.size, 132)
              .tint(FocusInk.guide, 0x202122),
        );
        await a.save(themes);
        final saved = await FocusStore(uri, 'A').read();
        expect(saved.brightness, 12);
        expect(saved.current.name, 'Evening');
        expect(saved.current.enabled(FocusMark.bottom), isTrue);
        expect(saved.current.ink(FocusInk.guide), 0x202122);
        expect(saved.current.value(FocusDial.size), 132);
        expect(saved.current.family, 'inter');
        expect(saved.canName(' evening '), isFalse);
        expect((await b.read()).items, hasLength(6));
        expect(
          (await FocusStore(
            Uri.parse('https://other.invalid'),
            'A',
          ).read()).brightness,
          100,
        );
        saved.removeCopy();
        expect(saved.selected, 1);
        expect(saved.current.adjusted, isFalse);
        await a.save(saved);
        expect((await a.read()).items, hasLength(6));
        expect(FocusCollection.read('{').current.preset, FocusPreset.pure);
      });
    },
  );
  test('punctuation and combining marks do not become pivots', () {
    for (final (word, expected) in [
      ('“reading!”', 'a'),
      ('aé', 'é'),
      ('ae\u0301bc', 'e\u0301'),
      ('42,', '2'),
      ('🍏abc', 'b'),
      ('I', 'I'),
    ]) {
      final p = recognitionRange(word, phrase: false)!;
      expect(word.substring(p.start, p.end), expected);
    }
    expect(recognitionRange('“…”', phrase: false), isNull);
    expect(recognitionRange('two words', phrase: true), isNull);
    expect(recognitionRange('the wide sea', phrase: true), (start: 4, end: 8));
  });
  testWidgets('live adjustments keep the book paused and independent of Page', (
    t,
  ) async {
    final frame = await startFocus(t);
    final profile = frame.session.focusProfile;
    final offset = frame.r.offset;
    frame.r.adjust('theme', 'sepia');
    await click(t, 'Display');
    for (final label in [
      'Night',
      'Graphite',
      'Paper',
      'Sepia',
      'Midnight',
      'Pure',
      'Night',
    ]) {
      await click(t, label);
      expect(frame.r.offset, offset);
      expect(frame.r.playing, isFalse);
    }
    await click(t, 'Larger text');
    await click(t, 'Customize');
    await click(t, 'Typeface, Newsreader');
    await click(t, 'Inter');
    await click(t, 'Back');
    expect(profile.design.family, 'inter');
    expect(profile.design.value(FocusDial.size), 105);
    final guide = find.text('Top guide');
    await t.ensureVisible(guide);
    await t.pumpAndSettle();
    await t.tap(guide);
    await t.pumpAndSettle();
    expect(profile.design.enabled(FocusMark.top), isTrue);
    expect(profile.design.enabled(FocusMark.bottom), isFalse);
    await click(t, 'Highlight color');
    await click(t, 'Mint');
    expect(profile.design.ink(FocusInk.accent), 0x65d8b1);
    await click(t, 'Done');
    expect(find.byType(FocusAppearance), findsNothing);
    expect(find.byType(FocusGuide), findsNWidgets(2));
    expect(frame.r.look.get('theme'), 'sepia');
    expect(frame.r.offset, offset);
    expect(frame.r.playing, isFalse);
    final metrics = t.widget<FocusWord>(find.byType(FocusWord)).metrics;
    expect(metrics.paint!.fixed, isTrue);
    expect(metrics.serif, isFalse);
    await t.pumpWidget(const SizedBox());
  });
  testWidgets('left dimming, right speed, play and restore stay independent', (
    t,
  ) async {
    final frame = await startFocus(t);
    final profile = frame.session.focusProfile;
    final at = frame.r.offset, speed = frame.r.wpm;
    await t.dragFrom(const Offset(24, 302), const Offset(0, 278));
    await t.pumpAndSettle();
    expect(profile.collection.brightness, 12);
    expect(frame.r.wpm, speed);
    await t.dragFrom(const Offset(380, 420), const Offset(0, -110));
    await t.pumpAndSettle();
    expect(frame.r.wpm, greaterThan(speed));
    expect(profile.collection.brightness, 12);
    expect(frame.r.offset, at);
    await click(t, 'Display');
    await click(t, 'Reset brightness');
    await click(t, 'Close');
    expect(profile.collection.brightness, 100);
    expect(frame.r.playing, isFalse);
    for (final pace in [250, 350, 500, 600]) {
      frame.r.pace(pace);
      await t.tap(button('Play'));
      await t.pump();
      expect(frame.r.playing, isTrue);
      await t.tapAt(const Offset(200, 400));
      await t.pumpAndSettle();
      expect(frame.r.playing, isFalse);
    }
    await t.pumpWidget(const SizedBox());
  });
  testWidgets('a saved guided theme can be restored, reset and removed', (
    t,
  ) async {
    final frame = await startFocus(t);
    final profile = frame.session.focusProfile;
    await click(t, 'Display');
    await click(t, 'Night');
    await click(t, 'Customize');
    await click(t, 'Guided');
    expect(profile.design.enabled(FocusMark.bottom), isTrue);
    await click(t, 'Save a Copy');
    await t.enterText(find.byType(EditableText), 'After dark');
    await t.pumpAndSettle();
    await t.tap(find.text('Save').last);
    await t.pumpAndSettle();
    expect(profile.design.name, 'After dark');
    await click(t, 'Paper');
    expect(profile.design.enabled(FocusMark.top), isFalse);
    await click(t, 'After dark');
    expect(profile.design.enabled(FocusMark.top), isTrue);
    await click(t, 'Customize');
    await click(t, 'Reset Theme');
    await t.tap(find.text('Reset Theme').last);
    await t.pumpAndSettle();
    expect(profile.design.adjusted, isFalse);
    expect(profile.design.name, 'After dark');
    await click(t, 'Delete Theme');
    await t.tap(find.text('Delete Theme').last);
    await t.pumpAndSettle();
    expect(profile.design.name, isNull);
    expect(profile.design.preset, FocusPreset.night);
    expect(profile.design.enabled(FocusMark.top), isTrue);
    expect(profile.collection.items, hasLength(6));
    await click(t, 'Close');
    await t.pumpWidget(const SizedBox());
  });

  testWidgets(
    'phrase preview, rotation and large text retain the paused word',
    (t) async {
      final frame = await startFocus(t);
      final profile = frame.session.focusProfile;
      final offset = frame.r.offset;
      await click(t, 'Display');
      await click(t, 'Midnight');
      await click(t, 'Words at once, 1');
      await click(t, 'Three');
      await click(t, 'Back');
      await click(t, 'Customize');
      profile.update(
        profile.design
            .toggle(FocusMark.top, true)
            .toggle(FocusMark.bottom, true)
            .set(FocusDial.size, 160)
            .set(FocusDial.gap, 30)
            .set(FocusDial.position, 100),
      );
      await t.pumpAndSettle();
      for (final size in [
        const Size(874, 402),
        const Size(360, 800),
        const Size(402, 874),
      ]) {
        t.view.physicalSize = size;
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        expect(frame.r.offset, offset);
        expect(frame.r.look.words, 3);
        expect(find.byType(FocusAppearance), findsOneWidget);
        final preview = t.widget<FocusWord>(find.byType(FocusWord).last);
        expect(preview.phrase, isTrue);
        expect(preview.metrics.paint!.design.preset, FocusPreset.midnight);
      }
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      const access = FakeAccessibilityFeatures(
        disableAnimations: true,
        highContrast: true,
      );
      t.platformDispatcher.accessibilityFeaturesTestValue = access;
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      await t.pumpAndSettle();
      await click(t, 'Done');
      expect(t.takeException(), isNull);
      expect(frame.r.playing, isFalse);
      expect(frame.r.offset, offset);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets(
    'dimming and speed gestures keep playback advancing while controls are hidden',
    (t) async {
      final frame = await startFocus(t);
      final profile = frame.session.focusProfile;
      final r = frame.r;
      profile.change((c) => c.select(FocusPreset.paper.index));
      await t.pumpAndSettle();
      for (final pace in [250, 350, 500, 600]) {
        r.seek(0);
        r.pace(pace);
        r.toggle();
        await t.pump();
        await t.pump(Duration(milliseconds: (60000 / pace).ceil() + 30));
        expect(r.offset, greaterThan(0));
        r.pause();
        await t.pumpAndSettle();
      }
      r.seek(0);
      r.pace(350);
      r.toggle();
      await t.pump();
      await t.dragFrom(const Offset(30, 310), const Offset(0, 300));
      await t.pump();
      expect(profile.collection.brightness, 12);
      expect(r.playing, isTrue);
      expect(r.wpm, 350);
      final pausedInk = t
          .widget<FocusWord>(find.byType(FocusWord))
          .metrics
          .paint!
          .text;
      await t.dragFrom(const Offset(380, 420), const Offset(0, -116));
      await t.pump();
      expect(r.wpm, greaterThan(350));
      expect(r.playing, isTrue);
      r.pause();
      await t.pumpAndSettle();
      expect(
        t.widget<FocusWord>(find.byType(FocusWord)).metrics.paint!.text,
        pausedInk,
      );
      await t.pumpWidget(const SizedBox());
    },
  );
}
