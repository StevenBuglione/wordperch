import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/phone_listening_guide.dart';
import 'package:wordperch_playground/reader/phone_xray_context.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button;

Future<void> openGuide(WidgetTester t, Display d) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  final api = StudioLibrary('missing').open(tv: false);
  addTearDown(api.close);
  await t.pumpWidget(ReaderApplication(api));
  await t.pumpAndSettle();
  await click(t, 'Details');
  await click(t, 'Listen');
  await click(t, 'More');
  await click(t, 'X-Ray');
}

void main() {
  final guide = find.byType(PhoneListeningGuide);
  final cover = find.descendant(of: guide, matching: find.byType(BookCover));
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      'Listening X-Ray on ${d.name} keeps the player and supports cancelled and completed pulls',
      (t) async {
        await openGuide(t, d);
        expect(find.text('Through chapter 1'), findsOneWidget);
        expect(button('Chapter'), findsNothing);
        expect(button('Play').hitTestable(), findsOneWidget);
        expect(t.getCenter(button('Play')).dx, closeTo(d.w / 2, 1));
        expect(
          t.getBottomLeft(find.text('The far bank')).dy,
          lessThan(d.h - d.bottom),
        );
        final art = t.getRect(cover);
        expect(art.center.dx, closeTo(d.w / 2, 1));
        final player = t.widget<PhoneListeningGuide>(guide).player;
        final gesture = await t.startGesture(art.center);
        await gesture.moveBy(const Offset(0, 22));
        await gesture.moveBy(const Offset(0, 50));
        await t.pumpAndSettle();
        expect(t.getTopLeft(cover).dy, greaterThan(art.top + 30));
        await gesture.cancel();
        await t.pumpAndSettle();
        expect(t.getRect(cover), art);
        await click(t, 'More');
        await click(t, 'Book');
        await t.tap(find.text('Mara'));
        await t.pumpAndSettle();
        expect(button('Back to X-Ray').hitTestable(), findsOneWidget);
        if (!d.short) {
          expect(find.byType(PhoneXrayContext), findsOneWidget);
          expect(button('Save').hitTestable(), findsOneWidget);
          expect(t.getSize(button('Save')).width, lessThanOrEqualTo(48));
        }
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(find.textContaining('8 mentions'), findsOneWidget);
        expect(t.widget<PhoneListeningGuide>(guide).player, same(player));
        await t.drag(cover, const Offset(0, 141));
        await t.pumpAndSettle();
        expect(guide, findsNothing);
        expect(button('Minimize').hitTestable(), findsOneWidget);
        expect(player.playing, isFalse);
        await t.pumpWidget(const SizedBox());
      },
    );
  }
  testWidgets('The guide stays readable with large type and motion disabled', (
    t,
  ) async {
    await openGuide(t, Display.small);
    t.platformDispatcher.textScaleFactorTestValue = 2;
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(
          disableAnimations: true,
          highContrast: true,
        );
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await t.pumpAndSettle();
    await t.ensureVisible(find.text('The far bank'));
    await t.pumpAndSettle();
    final initial = t.getRect(cover);
    final gesture = await t.startGesture(initial.center);
    await gesture.moveBy(const Offset(0, 55));
    await t.pumpAndSettle();
    expect(t.getRect(cover), initial);
    await gesture.cancel();
    await t.pumpAndSettle();
    await click(t, 'Close X-Ray');
    expect(guide, findsNothing);
    await t.pumpWidget(const SizedBox());
  });
}
