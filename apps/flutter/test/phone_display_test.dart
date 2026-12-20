import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_display.dart';
import 'package:wordperch_playground/reader/page_typography.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/ui/reader_slider.dart';
import 'package:wordperch_playground/ui/reading_tray.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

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
        await t.tap(find.byTooltip('Larger'));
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
        await t.tap(find.byTooltip('Typeface'));
        await t.pumpAndSettle();
        await t.tap(find.widgetWithText(CheckedPopupMenuItem<String>, 'Inter'));
        await t.pumpAndSettle();
        expect(r.look.get('font'), 'inter');
        await t.ensureVisible(find.byTooltip('Line spacing'));
        await t.pumpAndSettle();
        await t.tap(find.byTooltip('Line spacing'));
        await t.pumpAndSettle();
        await t.tap(
          find.widgetWithText(CheckedPopupMenuItem<String>, 'Custom'),
        );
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
    await click(t, 'Close');
    expect(find.byType(PageDisplay), findsNothing);
    await t.pumpWidget(const SizedBox.shrink());
  });
}
