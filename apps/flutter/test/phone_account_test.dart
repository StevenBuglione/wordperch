import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/settings/menu.dart';
import 'package:wordperch_playground/reader/settings/phone_account.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'library_test.dart' show click;
import 'reader_language_test.dart' show stored;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

Future<void> openAccount(WidgetTester t, Display d) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  final style = await stored({'welcomed': '1'});
  await t.pumpWidget(ReaderApplication(fixture(), style: style));
  await t.pumpAndSettle();
  await click(t, 'Account');
}

void main() {
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets('Account swipe can stop, cancel or go back on ${d.name}', (
      t,
    ) async {
      await openAccount(t, d);
      final menu = find.byType(PhoneAccountMenu);
      final bounds = t.getRect(menu);
      expect(bounds.right, lessThanOrEqualTo(d.w - d.side));
      expect(bounds.top, greaterThanOrEqualTo(d.top + 52));
      expect(
        t
            .getRect(button('Inbox'))
            .overlaps(t.getRect(button('Quick settings'))),
        isFalse,
      );
      expect(bounds.bottom, lessThanOrEqualTo(d.h - d.bottom));
      expect(t.getSize(button('Sign out')).height, greaterThanOrEqualTo(44));
      expect(
        t
            .getRect(button('Settings'))
            .overlaps(t.getRect(button('Quick settings'))),
        isFalse,
      );
      await click(t, 'Quick settings');
      expect(button('Sign out'), findsNothing);
      final point = t.getTopLeft(button('Reading')) + const Offset(20, 20);
      final drag = await t.startGesture(point);
      await drag.moveBy(const Offset(30, 0));
      await drag.moveBy(const Offset(120, 0));
      await t.pump();
      expect(button('Sign out').hitTestable(), findsNothing);
      await drag.cancel();
      await t.pumpAndSettle();
      expect(button('Back').hitTestable(), findsOneWidget);
      await t.dragFrom(point, const Offset(60, 0));
      await t.pumpAndSettle();
      expect(button('Reading').hitTestable(), findsOneWidget);
      await t.flingFrom(point, const Offset(180, 0), 1100);
      await t.pumpAndSettle();
      expect(button('Quick settings').hitTestable(), findsOneWidget);
      expect(button('Reading'), findsNothing);
      await t.tapAt(const Offset(11, 100));
      await t.pumpAndSettle();
      expect(menu, findsNothing);
    });

    testWidgets(
      'Settings opens once, keeps close in reach and returns on ${d.name}',
      (t) async {
        await openAccount(t, d);
        await click(t, 'Settings');
        final menu = find.byType(SettingsMenu);
        expect(menu, findsOneWidget);
        expect(find.byType(PhoneAccountMenu), findsNothing);
        expect(button('Account').hitTestable(), findsNothing);
        final close = t.getCenter(button('Close'));
        await t.ensureVisible(find.text('Privacy'));
        await t.pumpAndSettle();
        expect(t.getCenter(button('Close')), close);
        await t.drag(find.text('Settings'), const Offset(0, 34));
        await t.pumpAndSettle();
        expect(t.getCenter(button('Close')), close);
        await t.fling(find.text('Settings'), Offset(0, d.h * .72), 1600);
        await t.pumpAndSettle();
        expect(menu, findsNothing);
        expect(button('Account').hitTestable(), findsOneWidget);
      },
    );
  }

  testWidgets(
    'Reading slides over Settings and returns to the same list offset',
    (t) async {
      await openAccount(t, Display.phone);
      await click(t, 'Settings');
      await t.drag(find.byType(SettingsMenu), const Offset(0, -90));
      await t.pumpAndSettle();
      final reading = t.getCenter(find.text('Reading'));
      await t.tapAt(reading);
      await t.pump();
      await t.pump(const Duration(milliseconds: 98));
      final slide = t.getTopLeft(find.text('Preview')).dx;
      await t.pumpAndSettle();
      expect(slide, greaterThan(t.getTopLeft(find.text('Preview')).dx));
      final short = await t.startGesture(const Offset(2, 330));
      await short.moveBy(const Offset(22, 0));
      await short.moveBy(const Offset(75, 0));
      await t.pump();
      await short.cancel();
      await t.pumpAndSettle();
      expect(find.text('Preview'), findsOneWidget);
      await t.flingFrom(const Offset(2, 330), const Offset(330, 0), 1100);
      await t.pumpAndSettle();
      expect(find.text('Preview'), findsNothing);
      expect(t.getCenter(find.text('Reading')), reading);
    },
  );
  testWidgets('200% type and reduced motion keep both account levels usable', (
    t,
  ) async {
    t.platformDispatcher.textScaleFactorTestValue = 2;
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(
          disableAnimations: true,
          highContrast: true,
        );
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    await openAccount(t, Display.small);
    await t.tap(button('Quick settings'));
    await t.pump();
    await t.pump();
    expect(button('Reading').hitTestable(), findsOneWidget);
    expect(
      t
          .widget<GlassMenuReveal>(find.byType(GlassMenuReveal))
          .animation
          .isCompleted,
      isTrue,
    );
    await click(t, 'Back');
    await click(t, 'Settings');
    await t.ensureVisible(find.text('Accessibility'));
    await t.pumpAndSettle();
    expect(button('Close').hitTestable(), findsOneWidget);
    await click(t, 'Close');
    expect(button('Account').hitTestable(), findsOneWidget);
  });
}
