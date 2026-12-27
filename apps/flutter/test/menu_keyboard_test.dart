import 'dart:ui';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/press.dart';

void main() {
  final menu = find.byType(GlassMenuPanel);

  testWidgets('one Escape closes a menu opened without a real press', (
    tester,
  ) async {
    final heard = tester.ensureSemantics();
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1194, 834);
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: Builder(
            builder: (context) => Tooltip(
              message: 'Tools',
              excludeFromSemantics: true,
              child: Press(
                'Tools',
                () => showGlassMenu<String>(
                  context,
                  dismiss: 'Close',
                  items: const [GlassMenuItem('first', 'First', Icons.list)],
                ),
                const SizedBox.square(dimension: 44),
              ),
            ),
          ),
        ),
      ),
    );
    final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
    await mouse.addPointer(location: Offset.zero);
    addTearDown(mouse.removePointer);
    await mouse.moveTo(tester.getCenter(find.byType(Press)));
    await tester.pumpAndSettle();
    expect(find.text('Tools'), findsOneWidget);

    tester.semantics.performAction(
      find.semantics.byPredicate(
        (one) =>
            one.label.startsWith('Tools') &&
            one.getSemanticsData().hasAction(SemanticsAction.tap),
      ),
      SemanticsAction.tap,
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 120));
    expect(menu, findsOneWidget);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
    expect(menu, findsNothing);
    heard.dispose();
  });
}
