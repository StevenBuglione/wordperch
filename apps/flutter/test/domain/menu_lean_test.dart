import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/menu_lean.dart';

const menu = Rect.fromLTWH(136, 62, 250, 188);

void main() {
  test('the menu leans to the finger as recorded on iOS 27.2', () {
    for (final (finger, wide, high, down) in [
      (const Offset(300, 250), .991, 1.007, 1.8),
      (const Offset(300, 330), .980, 1.016, 5.0),
      (const Offset(300, 520), .947, 1.047, 14.3),
      (const Offset(300, 600), .936, 1.058, 18.3),
    ]) {
      final now = MenuLean.towards(
        finger,
        menu,
      ).place(menu, const Offset(1, -1));
      expect(now.width / menu.width, closeTo(wide, .006), reason: '$finger');
      expect(now.height / menu.height, closeTo(high, .006), reason: '$finger');
      expect(
        now.center.dy - menu.center.dy,
        closeTo(down, 1.2),
        reason: '$finger',
      );
      expect(now.right, closeTo(menu.right, .7), reason: '$finger');
    }
  });

  test('a finger to the side pulls it wider and across', () {
    final now = MenuLean.towards(
      const Offset(34, 300),
      menu,
    ).place(menu, const Offset(1, -1));
    expect(now.width, greaterThan(menu.width));
    expect(now.height, lessThan(menu.height));
    expect(now.center.dx, lessThan(menu.center.dx - 3));
  });

  test('a finger in the middle leaves it as it is', () {
    final lean = MenuLean.towards(menu.center, menu);
    expect(lean.place(menu, const Offset(1, -1)), menu);
  });
}
