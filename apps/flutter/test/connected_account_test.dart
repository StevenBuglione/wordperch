import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;
import 'support/settings.dart';

void main() {
  for (final d in Display.values) {
    testWidgets('Account actions on ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: d.couch)));
      await t.pumpAndSettle();
      Future<void> tap(String name) async {
        if (find.text(name).evaluate().isEmpty) {
          await t.scrollUntilVisible(
            find.text(name),
            160,
            scrollable: settingsScroll(),
            maxScrolls: 8,
          );
        }
        final target = find.text(name).last;
        await t.ensureVisible(target);
        await t.pumpAndSettle();
        await t.tap(target);
        await t.pumpAndSettle();
      }

      Future<void> back() async {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      }

      await click(t, 'Account');
      await tap('Reading activity');
      expect(find.text('18 min'), findsAtLeastNWidgets(1));
      await tap('Year');
      expect(
        find.text('Reading goals'),
        d.couch ? findsNothing : findsOneWidget,
      );
      if (!d.couch) {
        await tap('Reading goals');
        await t.enterText(find.byType(TextFormField).first, '1441');
        if (d.mobile) {
          await t.tap(button('Save goals'));
          await t.pumpAndSettle();
        } else {
          await tap('Save goals');
        }
        expect(find.text('Choose between 1 and 1440'), findsOneWidget);
        await back();
      }
      await back();
      await click(t, 'Account');
      await click(t, 'Inbox');
      expect(find.textContaining('future spoiler'), findsNothing);
      expect(find.textContaining('chapter 5'), findsOneWidget);
      await tap('Mark all as read');
      expect(find.text('Mark all as read'), findsNothing);
      await back();
      await click(t, 'Account');
      await tap('Settings');
      expect(
        find.text('Administration'),
        d.couch ? findsNothing : findsOneWidget,
      );
      await tap('Notifications');
      await tap('Quiet hours');
      await tap('9 PM to 7 AM');
      expect(find.text('9 PM to 7 AM'), findsOneWidget);
      if (d.mobile) await back();
      await tap('Privacy');
      await tap('What AI has read');
      expect(find.text('No reading activity from AI.'), findsOneWidget);
      await back();
      if (d.mobile) await back();
      await tap('Library and server');
      expect(
        find.text('Your libraries'),
        d.couch ? findsNothing : findsOneWidget,
      );
      if (!d.couch) {
        await tap('Your libraries');
        await tap('Connect library');
        final field = t.widget<TextField>(find.byType(TextField).last);
        expect(field.obscureText, isTrue);
        expect(field.enableSuggestions, isFalse);
      }
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
}
