import 'package:flutter/gestures.dart';
import 'package:flutter/painting.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/glass_hold.dart';

void main() {
  testWidgets('a tap shorter than a frame leaves no glass swollen', (
    tester,
  ) async {
    final hold = GlassHold(tester);
    addTearDown(hold.dispose);
    const rest = Rect.fromLTWH(0, 0, 44, 44);
    hold
      ..press(const PointerDownEvent(pointer: 1), still: false)
      ..release(const PointerUpEvent(pointer: 1));
    await tester.pumpAndSettle();
    expect(hold.place(rest), rest);

    hold.press(const PointerDownEvent(pointer: 2), still: false);
    await tester.pumpAndSettle();
    expect(hold.place(rest).width, closeTo(60, .1));
    hold.release(const PointerUpEvent(pointer: 2));
    await tester.pumpAndSettle();
    expect(hold.place(rest), rest);
  });
}
