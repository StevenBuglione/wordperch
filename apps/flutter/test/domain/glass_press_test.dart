import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/glass_press.dart';

void main() {
  test('pressed glass swells by sixteen points along its longest side', () {
    Size grown(double width, double height) =>
        GlassPress.place(Offset.zero & Size(width, height)).size;

    expect(grown(62, 62), const Size(78, 78));
    expect(grown(48, 48), const Size(64, 64));
    final tabs = grown(290, 62);
    expect(tabs.width, closeTo(306, .1));
    expect(tabs.height, closeTo(65.4, .5));
  });

  test('pressed glass leans toward the finger and gets thinner', () {
    const rest = Rect.fromLTWH(319, 791, 62, 62);
    final pulled = GlassPress.place(rest, pull: const Offset(0, -182));
    expect(pulled.width, closeTo(78 - 4.9, .3));
    expect(pulled.height, closeTo(78 + 4.9, .3));
    expect(rest.center.dy - pulled.center.dy, closeTo(6.6, .3));
    expect(pulled.center.dx, rest.center.dx);
  });

  test('glass that is let go is where it was', () {
    const rest = Rect.fromLTWH(20, 30, 100, 44);
    expect(GlassPress.place(rest, lift: 0), rest);
  });
}
