import 'dart:ui';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/press.dart';

final _menu = find.byType(GlassMenuPanel);

Future<void> _show(
  WidgetTester tester,
  Size window, {
  Duration wait = Duration.zero,
}) async {
  tester.view
    ..devicePixelRatio = 1
    ..physicalSize = window;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      home: Center(
        child: Builder(
          builder: (context) => Tooltip(
            message: 'Tools',
            waitDuration: wait,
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
}

Future<TestGesture> _mouse(WidgetTester tester) async {
  final mouse = await tester.createGesture(kind: PointerDeviceKind.mouse);
  await mouse.addPointer(location: Offset.zero);
  addTearDown(mouse.removePointer);
  return mouse;
}

void _press(WidgetTester tester) => tester.semantics.performAction(
  find.semantics.byPredicate(
    (one) =>
        one.label.startsWith('Tools') &&
        one.getSemanticsData().hasAction(SemanticsAction.tap),
  ),
  SemanticsAction.tap,
);

Future<void> _escape(WidgetTester tester) async {
  expect(_menu, findsOneWidget);
  await tester.sendKeyEvent(LogicalKeyboardKey.escape);
  await tester.pumpAndSettle();
  expect(_menu, findsNothing);
  expect(find.byType(Press), findsOneWidget);
}

void main() {
  for (final window in const [Size(1194, 834), Size(402, 874)]) {
    testWidgets(
      'one Escape closes a menu opened without a real press at $window',
      (tester) async {
        final heard = tester.ensureSemantics();
        await _show(tester, window);
        final mouse = await _mouse(tester);
        await mouse.moveTo(tester.getCenter(find.byType(Press)));
        await tester.pumpAndSettle();
        expect(find.text('Tools'), findsOneWidget);
        _press(tester);
        await tester.pump();
        await tester.pump(const Duration(milliseconds: 120));
        await _escape(tester);
        heard.dispose();
      },
    );

    testWidgets(
      'one Escape closes a menu while the hint still fades at $window',
      (tester) async {
        final heard = tester.ensureSemantics();
        await _show(tester, window);
        final mouse = await _mouse(tester);
        await mouse.moveTo(tester.getCenter(find.byType(Press)));
        await tester.pumpAndSettle();
        _press(tester);
        await tester.pump();
        expect(find.text('Tools'), findsOneWidget);
        await _escape(tester);
        heard.dispose();
      },
    );

    for (final later in const [0, 60]) {
      testWidgets(
        'one Escape closes a menu whose hint came $later ms after it at $window',
        (tester) async {
          final heard = tester.ensureSemantics();
          await _show(tester, window, wait: const Duration(milliseconds: 100));
          final mouse = await _mouse(tester);
          await mouse.moveTo(tester.getCenter(find.byType(Press)));
          await tester.pump(const Duration(milliseconds: 50));
          expect(find.text('Tools'), findsNothing);
          _press(tester);
          await tester.pump(const Duration(milliseconds: 60));
          if (later > 0) await tester.pump(Duration(milliseconds: later));
          expect(find.text('Tools'), findsOneWidget);
          await _escape(tester);
          heard.dispose();
        },
      );
    }
  }
}
