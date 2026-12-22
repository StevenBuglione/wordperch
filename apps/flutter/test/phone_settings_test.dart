import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';

import 'reader_settings_test.dart' show back, settings, tap;
import 'review_test.dart' show button;

void main() {
  testWidgets('Every phone reader can reach the owner sign-in', (t) async {
    await settings(t, Display.phone);
    await tap(t, 'Administration');
    expect(find.text('Sign in as owner'), findsOneWidget);
  });
  testWidgets('A signed-in owner manages the server from the phone app', (
    t,
  ) async {
    await settings(t, Display.phone, owner: true, browser: false);
    await tap(t, 'Administration');
    expect(find.text('System health'), findsOneWidget);
  });
  testWidgets('A TV never offers administration', (t) async {
    await settings(t, Display.tv);
    expect(find.text('Administration'), findsNothing);
  });

  testWidgets('Settings returns to the owner row after edge swipes', (t) async {
    await settings(t, Display.phone, owner: true);
    await tap(t, 'Administration');
    expect(find.text('System health'), findsOneWidget);
    await tap(t, 'Libraries');
    expect(find.text('Replace Kavita'), findsOneWidget);
    const edge = Offset(2, 340);
    await t.dragFrom(edge, const Offset(340, 0));
    await t.pumpAndSettle();
    expect(find.text('System health'), findsOneWidget);
    await t.dragFrom(edge, const Offset(340, 0));
    await t.pumpAndSettle();
    expect(button('Close').hitTestable(), findsOneWidget);
    expect(find.text('Administration').hitTestable(), findsOneWidget);
  });

  for (final display in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      'One reading preference across phone settings on ${display.name}',
      (t) async {
        t.view.padding = FakeViewPadding(
          top: display.top,
          bottom: display.bottom,
          left: display.side,
          right: display.side,
        );
        final entries = await settings(t, display);
        await tap(t, 'Accessibility');
        expect(find.text('Medium'), findsOneWidget);
        expect(find.byType(ChoiceChip), findsNothing);
        final backPosition = t.getCenter(button('Back').hitTestable());
        await t.tap(find.text('Text size'));
        await t.pump();
        await t.pump(const Duration(milliseconds: 100));
        expect(t.getCenter(button('Back')), backPosition);
        await t.pumpAndSettle();
        expect(t.getCenter(button('Back').hitTestable()), backPosition);
        expect(
          t
              .widgetList<PhoneCheck>(find.byType(PhoneCheck))
              .where((w) => w.active),
          hasLength(1),
        );
        final edge = Offset(2, display.h / 2);
        final swipe = await t.startGesture(edge);
        await swipe.moveBy(const Offset(25, 0));
        await swipe.moveBy(Offset(display.w * .2, 0));
        await t.pump();
        await t.pump(const Duration(milliseconds: 60));
        expect(t.getCenter(button('Back')), backPosition);
        expect(
          t.getTopLeft(find.text('Larger')).dx,
          greaterThan(display.side + display.w * .15),
        );
        await swipe.cancel();
        await t.pumpAndSettle();
        expect(find.text('Larger'), findsOneWidget);
        await t.dragFrom(edge, Offset(display.w * .75, 0));
        await t.pumpAndSettle();
        expect(find.text('Larger'), findsNothing);
        expect(entries['reader.textScale'], isNull);
        await tap(t, 'Text size');
        await tap(t, 'Larger');
        expect(entries['reader.textScale'], '1.35');
        await tap(t, 'Bold text');
        expect(entries['a11y.bold'], 'on');
        expect(
          t.widget<PhoneSwitch>(find.byType(PhoneSwitch).first).value,
          isTrue,
        );
        await tap(t, 'Line spacing');
        await tap(t, 'Custom');
        final increase = find.byTooltip('Increase line spacing');
        await t.ensureVisible(increase);
        await t.pumpAndSettle();
        await t.tap(increase);
        await t.pumpAndSettle();
        expect(entries['reader.spacing'], '1.02');
        await back(t);
        await tap(t, 'Reading');
        expect(find.text('Larger'), findsOneWidget);
        expect(find.text('102%'), findsOneWidget);
        expect(find.text('Custom'), findsOneWidget);
        await tap(t, 'Line spacing');
        await tap(t, 'Relaxed');
        expect(entries['reader.spacing'], 'relaxed');
        expect(find.byTooltip('Increase line spacing'), findsNothing);
        await back(t);
        await tap(t, 'Personalize');
        expect(button('Back').hitTestable(), findsOneWidget);
        await tap(t, 'Open on');
        await tap(t, 'Library');
        expect(entries['appearance.v1'], contains('"start":"library"'));
        await back(t);
        expect(button('Close').hitTestable(), findsOneWidget);
        expect(t.takeException(), isNull);
      },
    );
  }
  testWidgets(
    'Larger text wraps and returns to the right category with motion off',
    (t) async {
      t.platformDispatcher.textScaleFactorTestValue = 2;
      t.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(
            disableAnimations: true,
            highContrast: true,
          );
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      await settings(t, Display.small);
      for (final page in [
        'Reader',
        'Your reading',
        'Reading',
        'Personalize',
        'Accessibility',
        'Intelligence',
        'Voice and Ask',
        'Notes and export',
        'X-Ray and spoilers',
        'Notifications',
        'Privacy',
        'Devices',
        'Library and server',
        'Connected accounts',
        'About',
      ]) {
        await tap(t, page);
        expect(button('Back').hitTestable(), findsOneWidget, reason: page);
        expect(t.takeException(), isNull, reason: page);
        await back(t);
        expect(button('Close').hitTestable(), findsOneWidget, reason: page);
      }
      expect(t.takeException(), isNull);
    },
  );
}
