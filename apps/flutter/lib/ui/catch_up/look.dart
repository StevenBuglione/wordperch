import 'package:material_ui/material_ui.dart';

import '../tones.dart';

class LeafLook extends InheritedWidget {
  const LeafLook({
    required this.hue,
    required this.tones,
    required super.child,
    super.key,
  });
  final HSLColor? hue;
  final Tones tones;

  static LeafLook of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<LeafLook>()!;

  bool get dark => tones != Tones.paper;

  static Color cardOf(HSLColor? hue, Tones tones) {
    final dark = tones != Tones.paper;
    if (tones == Tones.contrast || hue == null) {
      return dark ? const Color(0xff26262a) : const Color(0xffece9e4);
    }
    final rich = hue.saturation < .06
        ? hue.saturation
        : hue.saturation * .55 + .38;
    return hue
        .withLightness(dark ? .18 : .9)
        .withSaturation((rich * (dark ? .5 : .6)).clamp(0, 1))
        .toColor();
  }

  Color get card => cardOf(hue, tones);
  Color get raised => dark ? const Color(0x17ffffff) : const Color(0xb8ffffff);
  Color get ink => dark ? Colors.white : const Color(0xff1b1917);
  Color get told => ink.withValues(alpha: dark ? .9 : .86);
  Color get quiet => ink.withValues(alpha: dark ? .66 : .68);
  Color get faint => ink.withValues(alpha: dark ? .2 : .17);
  Color get marker => dark ? const Color(0x5c5fa8ff) : const Color(0x667db8ff);

  @override
  bool updateShouldNotify(LeafLook old) => old.hue != hue || old.tones != tones;
}
