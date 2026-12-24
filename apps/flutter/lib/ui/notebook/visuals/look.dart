import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../access_scope.dart';
import '../../adaptive.dart';
import '../../cover_tint.dart';
import '../../tokens.dart';
import '../../tones.dart';
import '../../typography.dart';

double contrastOf(Color one, Color two) {
  final a = one.computeLuminance(), b = two.computeLuminance();
  return (math.max(a, b) + .05) / (math.min(a, b) + .05);
}

Color readableOn(Color ground, Color color, {double ratio = 4.6}) {
  final own = HSLColor.fromColor(color.withValues(alpha: 1));
  final lighter = ground.computeLuminance() < .18;
  var tuned = own;
  for (var i = 0; i < 60; i++) {
    if (contrastOf(tuned.toColor(), ground) >= ratio) return tuned.toColor();
    final next = tuned.lightness + (lighter ? .02 : -.02);
    if (next <= 0 || next >= 1) break;
    tuned = tuned.withLightness(next);
  }
  return lighter ? Colors.white : Colors.black;
}

@immutable
class NotebookLook {
  const NotebookLook._({
    required this.ink,
    required this.quiet,
    required this.canvas,
    required this.first,
    required this.second,
    required this.firstOrb,
    required this.secondOrb,
    required this.surface,
    required this.edge,
    required this.pill,
    required this.pillEdge,
    required this.hair,
    required this.hot,
    required this.onHot,
    required this.paper,
    required this.phone,
  });

  factory NotebookLook.from(
    Tones tone,
    CoverTint tint, {
    bool solid = false,
    required bool phone,
  }) {
    final paper = tone == Tones.paper;
    final plain = solid || tone == Tones.contrast;
    final canvas = tone.navigationCanvas;
    Color vivid(Color color, double light) {
      final own = HSLColor.fromColor(color);
      if (own.saturation < .09) return own.withLightness(light).toColor();
      return own
          .withSaturation(own.saturation.clamp(.42, .82))
          .withLightness(light)
          .toColor();
    }

    final raised = Color.alphaBlend(
      paper ? const Color(0x9effffff) : const Color(0x24ffffff),
      canvas,
    );
    final ground = paper ? canvas : raised;
    final hot = vivid(tint.end, paper ? .36 : .68);
    return NotebookLook._(
      ink: tone.ink,
      quiet: readableOn(
        ground,
        tone == Tones.phoneDark ? const Color(0xffb9bdbf) : tone.secondary,
        ratio: 5,
      ),
      canvas: canvas,
      first: readableOn(ground, vivid(tint.end, paper ? .34 : .70)),
      second: readableOn(ground, vivid(tint.start, paper ? .32 : .68)),
      firstOrb: vivid(tint.end, paper ? .56 : .60),
      secondOrb: vivid(tint.start, paper ? .50 : .46),
      surface: plain
          ? tone.raised
          : paper
          ? const Color(0x9effffff)
          : const Color(0x14ffffff),
      edge: plain
          ? tone.ink.withValues(alpha: .5)
          : paper
          ? const Color(0x141d1b18)
          : const Color(0x1fffffff),
      pill: paper ? const Color(0xfffffdf8) : const Color(0xff1d2022),
      pillEdge: tone.ink.withValues(alpha: paper ? .13 : .16),
      hair: tone.ink.withValues(alpha: plain ? .45 : .12),
      hot: hot,
      onHot: readableOn(hot, paper ? Colors.white : const Color(0xff101313)),
      paper: paper,
      phone: phone,
    );
  }

  factory NotebookLook.of(BuildContext context, CoverTint tint) =>
      NotebookLook.from(
        Tones.of(context),
        tint,
        solid:
            AccessScope.opaque(context) || MediaQuery.highContrastOf(context),
        phone: displayOf(context).mobile,
      );

  final Color ink, quiet, canvas, first, second, firstOrb, secondOrb;
  final Color surface, edge, pill, pillEdge, hair, hot, onHot;
  final bool paper, phone;

  static const pearl = Color(0xffe8e6dc);
  static const settle = Cubic(.2, .8, .2, 1);
  static const travel = Cubic(.5, 0, .2, 1);
  static const margin = UiEdge.page;

  TextStyle get title => type(
    28,
    weight: FontWeight.w700,
    color: ink,
    height: 1.1,
    tracking: -1.05,
    optical: true,
  );
  TextStyle get section => type(
    20,
    weight: FontWeight.w700,
    color: ink,
    height: 1.25,
    tracking: -.4,
    optical: true,
  );
  TextStyle get detail => type(15, color: quiet, height: 1.42, tracking: -.1);
  TextStyle get small => type(15, color: quiet, height: 1.35);
  TextStyle get strong => type(
    17,
    weight: FontWeight.w600,
    color: ink,
    height: 1.35,
    tracking: -.15,
  );
  TextStyle get line => type(17, color: ink, height: 1.46, tracking: -.2);

  TextStyle spoken(double size, {Color? color}) => type(
    size,
    book: true,
    optical: true,
    color: color ?? ink,
    height: 1.22,
    tracking: size * -.011,
  );

  TextStyle named(double size, {Color? color}) => phone
      ? type(
          size,
          weight: size < 22 ? FontWeight.w600 : FontWeight.w700,
          optical: true,
          color: color ?? ink,
          height: 1.22,
          tracking: size * (size < 22 ? -.02 : -.03),
        )
      : spoken(size, color: color);

  TextStyle told(double size, {Color? color}) => phone
      ? type(
          size,
          optical: true,
          color: color ?? ink,
          height: 1.3,
          tracking: size * -.015,
        )
      : spoken(size, color: color);

  BoxDecoration card({double radius = UiCorner.card}) => BoxDecoration(
    color: surface,
    borderRadius: BorderRadius.circular(radius),
    border: Border.all(color: edge),
  );

  TextStyle get onTint =>
      small.copyWith(color: Color.lerp(quiet, ink, paper ? .55 : .62));

  BoxDecoration tinted(
    Color color, {
    double radius = UiCorner.group,
    double strength = 1,
  }) => BoxDecoration(
    borderRadius: BorderRadius.circular(radius),
    gradient: LinearGradient(
      begin: Alignment.topLeft,
      end: Alignment.bottomRight,
      colors: [
        Color.alphaBlend(
          color.withValues(alpha: (paper ? .26 : .34) * strength),
          surface,
        ),
        Color.alphaBlend(color.withValues(alpha: .10 * strength), surface),
      ],
    ),
    border: Border.all(color: edge),
  );

  @override
  bool operator ==(Object other) =>
      other is NotebookLook &&
      other.ink == ink &&
      other.canvas == canvas &&
      other.first == first &&
      other.second == second &&
      other.surface == surface &&
      other.edge == edge;

  @override
  int get hashCode => Object.hash(ink, canvas, first, second, surface, edge);
}
