import 'package:material_ui/material_ui.dart';

import '../cover_colors.dart';
import '../tones.dart';

class LeafLook extends InheritedWidget {
  const LeafLook({
    required this.colors,
    required this.tones,
    required super.child,
    super.key,
  });
  final CoverColors? colors;
  final Tones tones;

  static LeafLook of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<LeafLook>()!;

  bool get dark => tones != Tones.paper;

  static Color cardOf(CoverColors? colors, Tones tones) {
    final dark = tones != Tones.paper;
    if (tones == Tones.contrast || colors == null) {
      return dark ? const Color(0xff26262a) : const Color(0xffece9e4);
    }
    final from = colors.primary;
    final rich = from.saturation < .06
        ? from.saturation
        : from.saturation * .55 + .38;
    return from
        .withLightness(dark ? .18 : .9)
        .withSaturation((rich * (dark ? .5 : .6)).clamp(0, 1))
        .toColor();
  }

  Color get card => cardOf(colors, tones);
  Color get raised => dark ? const Color(0x17ffffff) : const Color(0xb8ffffff);
  Color get ink => dark ? Colors.white : const Color(0xff1b1917);
  Color get told => ink.withValues(alpha: dark ? .9 : .86);
  Color get quiet => ink.withValues(alpha: dark ? .66 : .68);
  Color get faint => ink.withValues(alpha: dark ? .2 : .17);
  Color get marker => dark ? const Color(0x5c5fa8ff) : const Color(0x667db8ff);

  @override
  bool updateShouldNotify(LeafLook old) =>
      old.colors != colors || old.tones != tones;
}
