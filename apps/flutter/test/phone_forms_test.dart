import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoDatePicker;
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/activity.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/settings/form_sheet.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'library_test.dart' show click;
import 'reader_settings_test.dart' show back, tap;
import 'review_test.dart' show button;

Future<Activity> open(WidgetTester t, Display d) async {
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
  await click(t, 'Account');
  await tap(t, 'Settings');
  return Activity(api);
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    for (final font in ['Inter', 'Newsreader']) {
      await (FontLoader(
        font,
      )..addFont(rootBundle.load('assets/${font.toLowerCase()}.ttf'))).load();
    }
  });

  testWidgets(
    'The finish wheel keeps the calendar day and commits only on Save',
    (t) async {
      final previous = DateTime.utc(2024, 2, 29);
      final today = DateTime.utc(2025, 3, 4);
      DateTime? result;
      await t.pumpWidget(
        MaterialApp(
          home: Builder(
            builder: (c) => TextButton(
              onPressed: () async {
                result = await pickFinishDate(c, today, previous);
              },
              child: const Text('Choose'),
            ),
          ),
        ),
      );
      await tap(t, 'Choose');
      final wheel = find.byType(CupertinoDatePicker);
      final picker = t.widget<CupertinoDatePicker>(wheel);
      expect(picker.initialDateTime, DateTime(2024, 2, 29));
      expect(picker.maximumDate, DateTime(2025, 3, 4));
      await t.tap(button('Cancel'));
      await t.pumpAndSettle();
      expect(result, isNull);
      await tap(t, 'Choose');
      await t.tap(button('Save'));
      await t.pumpAndSettle();
      expect(result, DateTime(2024, 2, 29));
    },
  );

  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets('All ZIP switches clear the Download action on ${d.name}', (
      t,
    ) async {
      await open(t, d);
      await tap(t, 'Notes and export');
      await tap(t, 'Export your data');
      final rows = find.byType(PhoneToggle);
      expect(rows.hitTestable(), findsNWidgets(3));
      expect(
        t.getBottomLeft(rows.last).dy,
        lessThan(t.getTopLeft(find.text('Download')).dy - 12),
      );
      if (d.short) {
        expect(t.getTopLeft(find.text('Ask history')).dx, greaterThan(d.w / 2));
        expect(t.getTopLeft(find.text('Download')).dx, greaterThan(d.w * .65));
      }
      expect(t.takeException(), isNull);
    });
    testWidgets(
      'Goals keep edits above the keyboard and discard a dismissed draft on ${d.name}',
      (t) async {
        final activity = await open(t, d);
        await tap(t, 'Your reading');
        await tap(t, 'Reading goals');
        expect(find.byType(PhoneForm), findsOneWidget);
        final fields = find.byType(TextFormField);
        await t.enterText(fields.first, '12');
        final inset = d == Display.landscape ? 178.0 : 285.0;
        t.view.viewInsets = FakeViewPadding(bottom: inset);
        await t.pumpAndSettle();
        await t.ensureVisible(fields.last);
        await t.pumpAndSettle();
        expect(
          t.getBottomLeft(fields.last).dy,
          lessThanOrEqualTo(d.h - inset + 1),
        );
        await t.enterText(fields.last, '');
        await t.tap(button('Save goals'));
        await t.pumpAndSettle();
        t.view.resetViewInsets();
        await t.pumpAndSettle();
        expect(find.byType(PhoneForm), findsNothing);
        expect(find.byIcon(Icons.check_rounded), findsOneWidget);
        final saved = await activity.read();
        expect(saved.goals['minutesPerDay'], 12);
        expect(saved.goals['booksPerYear'], isNull);
        await tap(t, 'Reading goals');
        await t.enterText(fields.first, '35');
        await t.dragFrom(
          t.getTopLeft(find.byType(PhoneForm)) + const Offset(100, 10),
          Offset(0, d.h),
        );
        await t.pumpAndSettle();
        expect(find.byType(PhoneForm), findsNothing);
        expect((await activity.read()).revision, saved.revision);
        await tap(t, 'Reading goals');
        await t.enterText(fields.first, '');
        await t.tap(button('Save goals'));
        await t.pumpAndSettle();
        expect(find.byIcon(Icons.check_rounded), findsNothing);
        expect((await activity.read()).goals['minutesPerDay'], isNull);
        expect(t.takeException(), isNull);
      },
    );
  }
  testWidgets(
    'Large text and reduced motion preserve export scope and a masked key on the small phone',
    (t) async {
      t.platformDispatcher.textScaleFactorTestValue = 2;
      t.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(
            disableAnimations: true,
            highContrast: true,
          );
      addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      await open(t, Display.small);
      await tap(t, 'Notes and export');
      await tap(t, 'Export your data');
      await tap(t, 'Markdown files');
      expect(
        t
            .widgetList<PhoneCheck>(find.byType(PhoneCheck))
            .where((c) => c.active),
        hasLength(1),
      );
      await back(t);
      await back(t);
      await tap(t, 'Connected accounts');
      await tap(t, 'Kavita account');
      final field = find.byType(TextField);
      final input = t.widget<TextField>(field);
      expect(input.obscureText, isTrue);
      expect(input.autocorrect, isFalse);
      expect(input.enableSuggestions, isFalse);
      expect(input.autofillHints, isNull);
      await t.enterText(field, 'sample');
      await t.tap(button('Cancel'));
      await t.pumpAndSettle();
      await tap(t, 'Kavita account');
      expect(t.widget<TextField>(field).controller!.text, isEmpty);
      expect(t.takeException(), isNull);
    },
  );
}
