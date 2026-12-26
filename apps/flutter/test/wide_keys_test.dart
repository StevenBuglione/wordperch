import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/wide/keys.dart';
import 'package:wordperch_playground/ui/press.dart';

void main() {
  testWidgets('shortcuts still work after the page lets go of the focus', (
    tester,
  ) async {
    var found = 0, back = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: WideKeys(
          [
            (
              name: 'Search',
              shown: 'Ctrl F',
              keys: const [
                SingleActivator(LogicalKeyboardKey.keyF, control: true),
              ],
              run: () => found++,
            ),
          ],
          back: () => back++,
          child: const SizedBox(),
        ),
      ),
    );
    await tester.pump();
    Future<void> find() async {
      await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await tester.sendKeyEvent(LogicalKeyboardKey.keyF);
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    }

    await find();
    expect(found, 1);
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pump();
    await find();
    expect(found, 2);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    expect(back, 1);
  });

  testWidgets('a tab is reached by the place of its digit', (tester) async {
    final state = HardwareKeyboard.instance;
    KeyDownEvent digit(PhysicalKeyboardKey key) => KeyDownEvent(
      physicalKey: key,
      logicalKey: LogicalKeyboardKey.exclamation,
      timeStamp: Duration.zero,
    );
    const second = TabKey(1, browser: true);
    expect(second.accepts(digit(PhysicalKeyboardKey.digit2), state), isFalse);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    expect(second.accepts(digit(PhysicalKeyboardKey.digit2), state), isTrue);
    expect(second.accepts(digit(PhysicalKeyboardKey.digit1), state), isFalse);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
  });

  testWidgets('the right mouse button opens what a long press opens', (
    tester,
  ) async {
    var menus = 0, taps = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: Press(
            'Book',
            () => taps++,
            const SizedBox.square(dimension: 80),
            onLongPress: () => menus++,
          ),
        ),
      ),
    );
    await tester.tap(find.byType(Press), buttons: kSecondaryButton);
    expect((menus, taps), (1, 0));
    await tester.tap(find.byType(Press));
    expect((menus, taps), (1, 1));
  });
}
