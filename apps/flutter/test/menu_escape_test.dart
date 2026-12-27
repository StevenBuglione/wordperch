import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/menu_button.dart';

void main() {
  testWidgets('Escape closes a menu while the hint of its button still shows', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Center(
            child: GlassMenuButton<int>(
              label: 'Notebook tools',
              items: const [GlassMenuItem(1, 'Select notes', Icons.check)],
              choose: (_) {},
              child: const SizedBox.square(dimension: 60),
            ),
          ),
        ),
      ),
    );
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    addTearDown(mouse.removePointer);
    await mouse.addPointer();
    for (var round = 0; round < 3; round++) {
      await mouse.moveTo(Offset.zero);
      await tester.pumpAndSettle();
      await mouse.moveTo(tester.getCenter(find.byType(GlassMenuButton<int>)));
      await tester.pumpAndSettle();
      expect(find.text('Notebook tools'), findsOneWidget);
      tester.semantics.tap(find.semantics.byLabel('Notebook tools').first);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 150));
      expect(find.byType(GlassMenuPanel), findsOneWidget);
      await tester.sendKeyEvent(LogicalKeyboardKey.escape);
      await tester.pumpAndSettle();
      expect(find.byType(GlassMenuPanel), findsNothing);
    }
    handle.dispose();
  });
}
