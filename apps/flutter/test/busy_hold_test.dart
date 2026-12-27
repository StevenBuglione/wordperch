import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/lifted_menu.dart';
import 'package:wordperch_playground/ui/press.dart';

void main() {
  Future<List<String>> press(
    WidgetTester tester,
    Duration held, {
    Offset moved = Offset.zero,
  }) async {
    final done = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        home: ListView(
          children: [
            Press(
              'The Lantern',
              () => done.add('opened'),
              const SizedBox(height: 80),
              onLongPress: () => done.add('menu'),
            ),
            const SizedBox(height: 2000),
          ],
        ),
      ),
    );
    final finger = await tester.createGesture();
    const at = Duration(seconds: 5);
    await finger.down(tester.getCenter(find.byType(Press)), timeStamp: at);
    if (moved != Offset.zero) {
      await finger.moveBy(moved, timeStamp: at + held ~/ 2);
    }
    await finger.up(timeStamp: at + held);
    await tester.pumpAndSettle();
    return done;
  }

  testWidgets('a finger held while the app was busy opens the menu', (
    tester,
  ) async {
    expect(await press(tester, const Duration(milliseconds: 900)), ['menu']);
  });

  for (final (how, late) in const [
    ('an ordinary hold', false),
    ('a hold a busy app noticed late', true),
  ]) {
    testWidgets('$how opens one menu, and a choice leaves none', (
      tester,
    ) async {
      final chosen = <String?>[];
      await tester.pumpWidget(
        MaterialApp(
          home: Builder(
            builder: (page) => Center(
              child: Builder(
                builder: (row) => Press(
                  'Ferry crossing',
                  () => chosen.add('opened'),
                  const SizedBox(width: 200, height: 48),
                  onLongPress: () async => chosen.add(
                    await showLiftedMenu<String>(
                      row,
                      dismiss: 'Close',
                      lifted: const SizedBox(width: 200, height: 48),
                      items: const [
                        GlassMenuItem('pin', 'Pin', Icons.push_pin_outlined),
                        GlassMenuItem('rename', 'Rename', Icons.edit_outlined),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      );
      for (final turn in [1, 2]) {
        final finger = await tester.createGesture();
        const at = Duration(seconds: 5), held = Duration(milliseconds: 900);
        await finger.down(tester.getCenter(find.byType(Press)), timeStamp: at);
        if (!late) await tester.pump(held);
        await finger.up(timeStamp: at + held);
        await tester.pumpAndSettle();
        expect(find.text('Pin'), findsOneWidget);
        await tester.tap(find.text('Pin'));
        await tester.pumpAndSettle();
        expect(find.text('Pin'), findsNothing);
        expect(chosen, List.filled(turn, 'pin'));
      }
    });
  }

  testWidgets('a short press while the app was busy opens the book', (
    tester,
  ) async {
    expect(await press(tester, const Duration(milliseconds: 300)), ['opened']);
  });

  testWidgets('a slow scroll while the app was busy does neither', (
    tester,
  ) async {
    expect(
      await press(
        tester,
        const Duration(milliseconds: 900),
        moved: const Offset(0, -60),
      ),
      isEmpty,
    );
  });
}
