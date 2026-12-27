import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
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
