import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/focus/next.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button;

void main() {
  for (final d in Display.values) {
    testWidgets('Focus chapter countdown and interruption on ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      NextChoice? result;
      var returns = 0;
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Builder(
              builder: (c) => TextButton(
                onPressed: () async {
                  result = await showGeneralDialog<NextChoice>(
                    context: c,
                    pageBuilder: (_, _, _) =>
                        FocusNext(12, review: true, tv: d.couch),
                  );
                  returns++;
                },
                child: const Text('Show'),
              ),
            ),
          ),
        ),
      );
      Future<void> open() async {
        await t.tap(find.text('Show'));
        await t.pumpAndSettle();
        expect(button('Continue').hitTestable(), findsOneWidget);
        expect(button('Pause').hitTestable(), findsOneWidget);
        expect(button('Look back at Chapter 12').hitTestable(), findsOneWidget);
      }

      await open();
      await t.pump(const Duration(seconds: 9));
      expect(returns, 0);
      expect(find.text('1'), findsOneWidget);
      await t.pump(const Duration(seconds: 1));
      await t.pumpAndSettle();
      expect(result, NextChoice.proceed);
      await open();
      await click(t, 'Look back at Chapter 12');
      expect(result, NextChoice.review);
      await open();
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      await t.pump(const Duration(seconds: 11));
      expect(result, isNull);
      expect(returns, 3);
      await open();
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      await t.pump();
      t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await t.pumpAndSettle();
      await t.pump(const Duration(seconds: 11));
      expect(returns, 4);
      expect(result, NextChoice.stay);
      await t.pumpWidget(const SizedBox());
    });
  }
}
