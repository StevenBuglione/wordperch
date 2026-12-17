import 'access_scope.dart';
import 'package:flutter/material.dart';

const base = Color(0xff0a0a0b),
    gold = Color(0xfff4c26b),
    muted = Color(0xffd1d1d6),
    glass = Color(0x1fffffff),
    white = Color(0xfff5f5f7);

/// Semantic colours from the Kotlin theme. A nested dark surface (such as
/// Focus) can retain its own ink while the rest of the app uses paper.
enum Tones {
  dark(base, white, muted, gold, glass, Color(0xff1c1c1e)),
  paper(
    Color(0xfff4f1ea),
    Color(0xff1d1b18),
    Color(0xff5b554e),
    Color(0xff84570e),
    Color(0x241d1b18),
    Color(0xffeae5da),
  ),
  contrast(
    Colors.black,
    Colors.white,
    Color(0xfff2f2f7),
    Color(0xffffd68a),
    Color(0x3dffffff),
    Color(0xff1c1c1e),
  );

  const Tones(
    this.canvas,
    this.ink,
    this.secondary,
    this.accent,
    this.control,
    this.raised,
  );
  final Color canvas, ink, secondary, accent, control, raised;
  static Tones of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ToneScope>()?.tones ?? dark;
  Color surface(BuildContext context) =>
      AccessScope.opaque(context) ? Color.alphaBlend(control, raised) : control;
  Color resolve(Color token) {
    if (token == white) return ink;
    if (token == muted) return secondary;
    if (token == glass) return control;
    if (token == base) return canvas;
    if (token == gold) return accent;
    return token;
  }
}

class ToneScope extends InheritedWidget {
  const ToneScope(this.tones, {super.key, required super.child});
  final Tones tones;
  @override
  bool updateShouldNotify(ToneScope oldWidget) => oldWidget.tones != tones;
}
