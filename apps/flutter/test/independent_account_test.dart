import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'display_window.dart';
import 'library_test.dart' show click;

Future<void> launch(WidgetTester t, Display d) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  addTearDown(t.view.reset);
  final api = StudioLibrary('independent', signedOut: true).open(tv: d.couch);
  addTearDown(api.close);
  await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
  await t.pumpAndSettle();
}

Future<void> credentials(WidgetTester t, {bool proof = false}) async {
  final fields = find.byType(TextField);
  await t.enterText(fields.first, 'Alex');
  if (proof) await t.enterText(fields.at(1), 'sample-code');
  await t.enterText(fields.last, 'A small fleet of paper boats');
  await t.pumpAndSettle();
}

Future<void> tapText(WidgetTester t, String label) async {
  final button = find.widgetWithText(TextButton, label);
  await t.ensureVisible(button);
  await t.pumpAndSettle();
  await t.tap(button);
  await t.pumpAndSettle();
}

void main() {
  for (final display in Display.values) {
    testWidgets('WordPerch access on ${display.name}', (t) async {
      await launch(t, display);
      if (display.couch) {
        expect(find.byType(TextField), findsNothing);
        expect(find.text('New code'), findsOneWidget);
        return;
      }
      expect(find.text('Use a Kavita API key'), findsNothing);
      expect(find.text('Sign in to WordPerch'), findsOneWidget);
      await credentials(t);
      await click(t, 'Sign in');
      expect(find.text('Welcome, Alex'), findsOneWidget);
      expect(find.text('Administration'), findsNothing);
      await tapText(t, 'Sign out');
      expect(find.byType(TextField), findsNWidgets(2));
      expect(
        t.widget<TextField>(find.byType(TextField).last).controller!.text,
        isEmpty,
      );
    });
  }

  for (final reset in [false, true]) {
    testWidgets(
      'Save a one-time recovery code after ${reset ? "reset" : "invitation"}',
      (t) async {
        await launch(t, Display.phone);
        await tapText(t, reset ? 'Reset password' : 'I have an invitation');
        await credentials(t, proof: true);
        await click(t, reset ? 'Reset password' : 'Accept invitation');
        expect(find.text('Save your recovery code'), findsOneWidget);
        expect(find.byType(TextField), findsNothing);
        await click(t, 'I’ve saved my code');
        expect(
          find.text('Welcome, Alex'),
          reset ? findsNothing : findsOneWidget,
        );
        expect(find.text('Save your recovery code'), findsNothing);
      },
    );
  }
}
