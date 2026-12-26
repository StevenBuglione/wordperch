import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/focus_reach.dart';

void main() {
  testWidgets('the row with focus stands clear of the bars over the page', (
    tester,
  ) async {
    FocusManager.instance.highlightStrategy =
        FocusHighlightStrategy.alwaysTraditional;
    addTearDown(
      () => FocusManager.instance.highlightStrategy =
          FocusHighlightStrategy.automatic,
    );
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: FocusReach(
            above: 60,
            below: 90,
            child: ListView(
              padding: const EdgeInsets.only(top: 60, bottom: 90),
              children: [
                for (var row = 0; row < 30; row++)
                  InkWell(
                    onTap: () {},
                    child: SizedBox(height: 50, child: Text('Row $row')),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
    Rect focused() {
      final box =
          FocusManager.instance.primaryFocus!.context!.findRenderObject()!
              as RenderBox;
      return box.localToGlobal(Offset.zero) & box.size;
    }

    final height = tester.getSize(find.byType(Scaffold)).height;
    for (var step = 0; step < 24; step++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pumpAndSettle();
      expect(focused().bottom, lessThanOrEqualTo(height - 89));
    }
    await tester.sendKeyDownEvent(LogicalKeyboardKey.shiftLeft);
    for (var step = 0; step < 20; step++) {
      await tester.sendKeyEvent(LogicalKeyboardKey.tab);
      await tester.pumpAndSettle();
      expect(focused().top, greaterThanOrEqualTo(59));
    }
    await tester.sendKeyUpEvent(LogicalKeyboardKey.shiftLeft);
  });
}
