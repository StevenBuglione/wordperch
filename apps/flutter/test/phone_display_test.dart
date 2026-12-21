import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_display.dart';
import 'package:wordperch_playground/reader/page_typography.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/reader_slider.dart';
import 'package:wordperch_playground/ui/reading_tray.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;
import 'support/tooltip.dart';

Future<ReadingSession> open(WidgetTester t, Display d) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  await t.pumpWidget(ReaderApplication(fixture()));
  await t.pumpAndSettle();
  await click(t, 'Continue reading');
  final reader = t.widget<PageBody>(find.byType(PageBody)).reader;
  await click(t, 'Display');
  return reader;
}

void main() {
  for (final d in [Display.pad, Display.tablet, Display.web, Display.compact]) {
    testWidgets('${d.name} page spacing keeps the page behind a glass menu', (
      t,
    ) async {
      final r = await open(t, d);
      final offset = r.offset;
      await click(t, 'Page layout');
      expect(find.byType(PhoneSwitch), findsAtLeastNWidgets(2));
      final oldCaps = r.look.dropCaps;
      await t.tap(find.text('Drop caps'));
      await t.pumpAndSettle();
      expect(r.look.dropCaps, !oldCaps);
      final row = materialTooltip('Line spacing');
      await t.ensureVisible(row);
      await t.pumpAndSettle();
      await t.tap(row);
      await t.pumpAndSettle();
      final menu = t.getRect(find.byType(GlassMenuReveal));
      expect(menu.top, greaterThanOrEqualTo(d.top));
      expect(menu.bottom, lessThanOrEqualTo(d.h - d.bottom));
      await t.tap(button('Custom').hitTestable());
      await t.pumpAndSettle();
      expect(find.byType(PageTypography), findsOneWidget);
      expect(r.offset, offset);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      '${d.name} preview changes stay on this page and survive dismissal',
      (t) async {
        final r = await open(t, d);
        final offset = r.offset;
        final tray = find.byType(ReadingTray);
        if (!d.short) {
          expect(t.getTopLeft(tray).dy, greaterThan(d.h * .34));
          expect(t.getBottomRight(tray).dy, lessThanOrEqualTo(d.h - d.bottom));
        }
        await t.tap(materialTooltip('Larger'));
        await t.pumpAndSettle();
        expect(r.look.scale, 1.05);
        final scroll = t.getCenter(find.text('Scroll'));
        final pages = t.getCenter(find.text('Pages'));
        final pointer = await t.startGesture(scroll);
        await pointer.moveTo(pages);
        await t.pump();
        await pointer.cancel();
        await t.pumpAndSettle();
        expect(r.look.paged, isFalse);
        await t.dragFrom(scroll, pages - scroll);
        await t.pumpAndSettle();
        expect(r.look.paged, isTrue);
        await click(t, 'Sepia');
        expect(r.look.get('theme'), 'sepia');
        expect(
          t.getBottomLeft(button('Page layout')).dy,
          lessThanOrEqualTo(d.h - d.bottom),
        );
        await t.tap(button('Page layout'));
        await t.pump();
        await t.pump(const Duration(milliseconds: 80));
        expect(
          t.getTopLeft(button('Back')).dy,
          greaterThanOrEqualTo(t.getTopLeft(tray).dy),
        );
        await t.pumpAndSettle();
        expect(find.byType(PageTypography), findsOneWidget);
        await t.tap(materialTooltip('Typeface'));
        await t.pumpAndSettle();
        await t.ensureVisible(find.text('Inter'));
        await t.pumpAndSettle();
        await t.tap(find.text('Inter').hitTestable());
        await t.pumpAndSettle();
        expect(r.look.get('font'), 'inter');
        await t.ensureVisible(materialTooltip('Line spacing'));
        await t.pumpAndSettle();
        await t.tap(materialTooltip('Line spacing'));
        await t.pumpAndSettle();
        expect(find.byType(GlassMenuReveal), findsOneWidget);
        await t.tap(button('Custom').hitTestable());
        await t.pumpAndSettle();
        final slider = find.descendant(
          of: find.byType(PageTypography),
          matching: find.byType(ReaderSlider),
        );
        expect(slider, findsOneWidget);
        t.widget<ReaderSlider>(slider).onChanged(1.26);
        await t.pumpAndSettle();
        expect(r.look.spacing, 1.26);
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(find.byType(PageTypography), findsNothing);
        expect(tray, findsOneWidget);
        await t.flingFrom(
          t.getTopLeft(tray) + Offset(t.getSize(tray).width / 2, 12),
          const Offset(0, 285),
          1200,
        );
        await t.pumpAndSettle();
        expect(find.byType(PageDisplay), findsNothing);
        expect(r.offset, offset);
        expect(r.look.get('theme'), 'sepia');
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }

  testWidgets(
    'iPhone layout pins the live sample through scroll and cancelled dismissal',
    (t) async {
      final r = await open(t, Display.phone);
      final start = r.offset;
      final tray = find.byType(ReadingTray);
      final origin = t.getTopLeft(tray);
      expect(origin.dx, 8);
      expect(t.getSize(tray).width, 386);
      expect(t.getBottomRight(tray).dy, 826);
      await click(t, 'Page layout');
      final back = button('Back').hitTestable();
      final before = t.getRect(back);
      expect(before, const Rect.fromLTWH(16, 78, 44, 44));
      expect(t.getRect(button('Done')), const Rect.fromLTWH(342, 78, 44, 44));
      final sample = find.descendant(
        of: find.byType(PageTypography),
        matching: find.byWidgetPredicate(
          (w) => w is Text && w.textSpan != null,
        ),
      );
      final sampleTop = t.getTopLeft(sample);
      final sampleText = t.widget<Text>(sample).textSpan!.toPlainText();
      expect(sampleText, isNotEmpty);
      expect(t.widget<Text>(sample).style!.fontFamily, 'Newsreader');
      await t.tap(materialTooltip('Typeface'));
      await t.pumpAndSettle();
      expect(find.text('Inter').hitTestable(), findsOneWidget);
      await t.tap(find.text('Inter'));
      await t.pumpAndSettle();
      expect(find.text('Inter'), findsOneWidget);
      expect(t.widget<Text>(sample).style!.fontFamily, 'Inter');
      expect(t.widget<Text>(sample).textSpan!.toPlainText(), sampleText);
      final original = r.look.dropCaps;
      await t.tap(find.text('Drop caps'));
      await t.pumpAndSettle();
      final changed = r.look.dropCaps;
      expect(changed, !original);
      await t.ensureVisible(find.text('Use device defaults'));
      await t.pumpAndSettle();
      expect(find.text('Use device defaults').hitTestable(), findsOneWidget);
      expect(t.getRect(back), before);
      expect(t.getTopLeft(sample), sampleTop);
      final drag = await t.startGesture(const Offset(201, 110));
      await drag.moveBy(const Offset(0, 24));
      await drag.moveBy(const Offset(0, 100));
      await t.pump();
      expect(t.getTopLeft(button('Back')).dy, greaterThan(before.top));
      await drag.cancel();
      await t.pumpAndSettle();
      expect(t.getRect(back), before);
      await t.flingFrom(const Offset(201, 110), const Offset(0, 460), 1300);
      await t.pumpAndSettle();
      expect(find.byType(PageTypography), findsNothing);
      expect(t.getTopLeft(tray), origin);
      expect(r.look.dropCaps, changed);
      await click(t, 'Page layout');
      await click(t, 'Done');
      expect(find.byType(PageDisplay), findsNothing);
      expect(find.byType(PageBody), findsOneWidget);
      expect(r.offset, start);
      expect(r.look.get('font'), 'inter');
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('reduced motion places the page sample immediately', (t) async {
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    await open(t, Display.phone);
    await t.tap(button('Page layout'));
    await t.pump();
    await t.pump();
    expect(t.getTopLeft(button('Done')).dy, 78);
    await t.tap(materialTooltip('Typeface'));
    await t.pump();
    expect(find.text('Inter').hitTestable(), findsOneWidget);
    await t.tap(find.text('Inter'));
    await t.pump();
    await t.tap(button('Back'));
    await t.pump();
    await t.pump();
    expect(button('Page layout').hitTestable(), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
  });

  testWidgets(
    'iPhone high contrast keeps whole lines and the custom spacing control at double size',
    (t) async {
      t.platformDispatcher.textScaleFactorTestValue = 2;
      t.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(highContrast: true);
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      await open(t, Display.phone);
      await click(t, 'Page layout');
      final preview = find.descendant(
        of: find.byType(PageTypography),
        matching: find.byWidgetPredicate(
          (w) => w is Text && w.textSpan != null,
        ),
      );
      final sample = t.widget<Text>(preview);
      expect(sample.maxLines, greaterThanOrEqualTo(1));
      expect(sample.overflow, TextOverflow.ellipsis);
      final row = materialTooltip('Line spacing');
      await Scrollable.ensureVisible(t.element(row), alignment: .82);
      await t.pumpAndSettle();
      await t.tap(row);
      await t.pumpAndSettle();
      final custom = button('Custom');
      expect(custom.hitTestable(), findsOneWidget);
      expect(t.getBottomLeft(custom).dy, lessThanOrEqualTo(840));
      await t.tap(custom);
      await t.pumpAndSettle();
      expect(
        find.descendant(
          of: find.byType(PageTypography),
          matching: find.byType(ReaderSlider),
        ),
        findsOneWidget,
      );
      await click(t, 'Done');
      expect(find.byType(PageDisplay), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets('large text keeps the tray controls and reset reachable', (
    t,
  ) async {
    t.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    final reader = await open(t, Display.small);
    await click(t, 'Paper');
    await click(t, 'Page layout');
    final reset = find.text('Use device defaults');
    await t.ensureVisible(reset);
    await t.pumpAndSettle();
    await t.tap(reset);
    await t.pumpAndSettle();
    expect(reader.look.customized, isFalse);
    await click(t, 'Done');
    expect(find.byType(PageDisplay), findsNothing);
    await t.pumpWidget(const SizedBox.shrink());
  });
}
