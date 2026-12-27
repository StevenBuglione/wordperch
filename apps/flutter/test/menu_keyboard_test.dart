import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final menu = find.byType(GlassMenuPanel);
  final behind = FocusNode(), beside = FocusNode();

  Future<void> loseTheKeyboard(WidgetTester tester) async {
    FocusManager.instance.rootScope.requestScopeFocus();
    await tester.pump();
    await tester.pump();
  }

  Future<void> show(WidgetTester tester) async {
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1194, 834);
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        builder: (_, page) => Column(
          children: [
            Focus(focusNode: beside, child: const SizedBox(height: 40)),
            Expanded(child: page!),
          ],
        ),
        home: Center(
          child: Builder(
            builder: (context) => GestureDetector(
              onTap: () => showGlassMenu<String>(
                context,
                dismiss: 'Close',
                items: const [
                  GlassMenuItem('first', 'First', Icons.list),
                  GlassMenuItem.submenu('More', Icons.tune, [
                    GlassMenuItem('second', 'Second', Icons.list),
                  ]),
                ],
              ),
              child: Focus(focusNode: behind, child: const Text('Open')),
            ),
          ),
        ),
      ),
    );
  }

  Future<void> press(WidgetTester tester, String name) async {
    await tester.tap(find.text(name));
    await tester.pumpAndSettle();
  }

  Future<void> escape(WidgetTester tester) async {
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await tester.pumpAndSettle();
  }

  testWidgets('a menu takes the keyboard when the page behind has lost it', (
    tester,
  ) async {
    await show(tester);
    for (var time = 0; time < 3; time++) {
      await loseTheKeyboard(tester);
      expect(
        FocusManager.instance.primaryFocus,
        FocusManager.instance.rootScope,
      );
      await press(tester, 'Open');
      expect(menu, findsOneWidget);
      await escape(tester);
      expect(menu, findsNothing);
    }
  });

  testWidgets('an open menu takes the keyboard back when it is lost', (
    tester,
  ) async {
    await show(tester);
    await press(tester, 'Open');
    await press(tester, 'More');
    await loseTheKeyboard(tester);
    await escape(tester);
    expect(find.text('First'), findsOneWidget);
    await loseTheKeyboard(tester);
    await escape(tester);
    expect(menu, findsNothing);
  });

  testWidgets('a menu takes the keyboard from the page it covers', (
    tester,
  ) async {
    await show(tester);
    await press(tester, 'Open');
    behind.requestFocus();
    await tester.pumpAndSettle();
    await escape(tester);
    expect(menu, findsNothing);
  });

  testWidgets('a menu leaves the keyboard to what stands beside it', (
    tester,
  ) async {
    await show(tester);
    await press(tester, 'Open');
    beside.requestFocus();
    await tester.pumpAndSettle();
    expect(beside.hasPrimaryFocus, isTrue);
    expect(menu, findsOneWidget);
  });

  testWidgets('Escape closes the notebook tools however often they open', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(1194, 834), (tour) async {
      await tour.visit(['notebook']);
      await tour.tap('All highlights and notes');
      for (var time = 0; time < 3; time++) {
        await tour.tap('Notebook tools');
        expect(menu, findsOneWidget);
        await tester.sendKeyEvent(LogicalKeyboardKey.escape);
        await tour.settle(40);
        expect(menu, findsNothing);
        await loseTheKeyboard(tester);
      }
    });
  });
}
