import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';

const phoneTint = Color(0xff26adff),
    base = Color(0xff0a0a0b),
    phoneCanvas = Color(0xff151518),
    gold = Color(0xfff4c26b),
    muted = Color(0xffd1d1d6),
    unreadRed = Color(0xffff3b30),
    glass = Color(0x1fffffff),
    white = Color(0xfff5f5f7),
    quietOnPaper = Color(0xff403b35);

enum Tones {
  dark(base, white, muted, gold, glass, Color(0xff1c1c1e)),
  phoneDark(
    phoneCanvas,
    Colors.white,
    Color(0xffa3a3ab),
    phoneTint,
    glass,
    Color(0xff1c1c1f),
  ),
  paper(
    Color(0xfff4f1ea),
    Color(0xff1d1b18),
    Color(0xff5b554e),
    Color(0xff0057a8),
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
  Color get navigationCanvas => canvas;
  Color get notice => this == phoneDark ? const Color(0xffffbf66) : accent;
  Color get coverCaption =>
      this == phoneDark ? const Color(0xffc8c8ce) : secondary;
  Color get danger => switch (this) {
    paper => const Color(0xffba1a1a),
    contrast => ink,
    _ => const Color(0xffff6961),
  };
  bool get isDark => this == dark || this == phoneDark;

  Tones forPhone({required bool increasedContrast}) {
    if (!isDark) return this;
    return increasedContrast ? contrast : phoneDark;
  }

  static Tones of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<ToneScope>()?.tones ?? dark;
  static Color paint(BuildContext context, Color token) {
    final scope = context.dependOnInheritedWidgetOfExactType<ToneScope>();
    if (scope == null) return dark.resolve(token);
    final tones = scope.tones, around = scope.around;
    if (around == null || around == tones) return tones.resolve(token);
    if (token == around.ink) return tones.ink;
    if (token == around.accent) return tones.accent;
    if (token == around.secondary || token == quietOnPaper) {
      return tones.secondary;
    }
    return tones.resolve(token);
  }

  Tones onGlass({required bool pale}) => switch (this) {
    paper => pale ? paper : phoneDark,
    _ => pale ? paper : this,
  };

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
  const ToneScope(this.tones, {this.around, super.key, required super.child});
  final Tones tones;
  final Tones? around;
  @override
  bool updateShouldNotify(ToneScope oldWidget) =>
      oldWidget.tones != tones || oldWidget.around != around;
}

Color tabTint(Tones tone) => switch (tone) {
  Tones.paper => const Color(0xff0070e0),
  Tones.contrast => tone.ink,
  _ => const Color(0xff2fc0ff),
};

Color tabFill(Tones tone) => tone == Tones.paper
    ? const Color(0x0f000000)
    : tone == Tones.contrast
    ? const Color(0x3dffffff)
    : const Color(0x1affffff);

Color tabMark(Tones tone) => switch (tone) {
  Tones.paper => const Color(0x1f000000),
  Tones.contrast => const Color(0x3dffffff),
  _ => const Color(0x40000000),
};
