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

  testWidgets('a quick tap on the bar still rises all the way', (tester) async {
    const rest = Rect.fromLTWH(0, 0, 280, 62);
    Future<double> widest({required bool finishes}) async {
      final hold = GlassHold(tester, finishes: finishes);
      var most = 0.0;
      hold
        ..motion.addListener(() {
          if (hold.place(rest).width > most) most = hold.place(rest).width;
        })
        ..press(const PointerDownEvent(pointer: 1), still: false);
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 40));
      hold.release(const PointerUpEvent(pointer: 1));
      await tester.pumpAndSettle(const Duration(milliseconds: 8));
      expect(hold.place(rest), rest);
      hold.dispose();
      return most - rest.width;
    }

    expect(await widest(finishes: true), greaterThan(16));
    expect(await widest(finishes: false), lessThan(12));
  });
}
