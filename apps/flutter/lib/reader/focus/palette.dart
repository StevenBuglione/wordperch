import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../kit.dart';
import 'profile.dart';

typedef FocusColors = ({Color paper, Color ink, Color accent});

extension FocusPalette on FocusPreset {
  FocusColors get colors => switch (this) {
    FocusPreset.pure => (
      paper: Colors.black,
      ink: white,
      accent: const Color(0xffff897d),
    ),
    FocusPreset.night => (
      paper: Colors.black,
      ink: const Color(0xffc5b8a6),
      accent: const Color(0xffebaa67),
    ),
    FocusPreset.graphite => (
      paper: const Color(0xff212226),
      ink: const Color(0xffeeeef0),
      accent: const Color(0xffff9284),
    ),
    FocusPreset.paper => (
      paper: const Color(0xfffaf8f2),
      ink: const Color(0xff232328),
      accent: const Color(0xffb02339),
    ),
    FocusPreset.sepia => (
      paper: const Color(0xffefdfc3),
      ink: const Color(0xff39291d),
      accent: const Color(0xff974119),
    ),
    FocusPreset.midnight => (
      paper: const Color(0xff0b1529),
      ink: const Color(0xffdae4f7),
      accent: const Color(0xff89bbff),
    ),
  };
}

double inkContrast(Color a, Color b) {
  final x = a.computeLuminance() + .05, y = b.computeLuminance() + .05;
  return x < y ? y / x : x / y;
}

Color readableInk(Color color, Color background, {double ratio = 4.5}) {
  if (inkContrast(color, background) >= ratio) return color;
  final end = background.computeLuminance() > .179
      ? Colors.black
      : Colors.white;
  var low = 0.0, high = 1.0;
  for (var i = 0; i < 10; i++) {
    final n = (low + high) / 2;
    if (inkContrast(Color.lerp(color, end, n)!, background) >= ratio) {
      high = n;
    } else {
      low = n;
    }
  }
  return Color.lerp(color, end, high)!;
}

class FocusPaint {
  FocusPaint(
    this.design, {
    this.contrast = false,
    this.font,
    this.brightness = 100,
  });
  final FocusDesign design;
  final bool contrast;
  final String? font;
  final int brightness;
  Color lit(Color ink) => brightness == 100
      ? ink
      : Color.lerp(Colors.black, ink, brightness / 100)!;
  late final Color background = raw(FocusInk.background);
  late final Color text = lit(ink(FocusInk.text));
  late final Color accent = lit(ink(FocusInk.accent));
  late final Color progress = ink(FocusInk.progress);
  late final Color guide = lit(
    ink(FocusInk.guide),
  ).withValues(alpha: contrast ? 1 : design.value(FocusDial.opacity) / 100);
  late final bool light = background.computeLuminance() > .179;
  Color raw(FocusInk slot) {
    final custom = design.ink(slot);
    if (custom != null) return Color(0xff000000 | custom);
    final base = design.preset.colors;
    return switch (slot) {
      FocusInk.background => base.paper,
      FocusInk.accent => base.accent,
      FocusInk.text => base.ink,
      FocusInk.progress || FocusInk.guide => ink(FocusInk.text),
    };
  }

  Color ink(FocusInk slot) =>
      readableInk(raw(slot), background, ratio: contrast ? 7 : 4.5);
  int get weight => design.value(FocusDial.weight);
  bool get fixed => design.enabled(FocusMark.fixed);
  bool get highlight => design.enabled(FocusMark.highlight);
  double get position => design.value(FocusDial.position) / 100;
  double get scale => design.value(FocusDial.size) / 100;
}

class PhoneFocusStyle extends InheritedWidget {
  const PhoneFocusStyle(
    this.profile,
    this.paint, {
    this.covered = 0,
    required super.child,
    super.key,
  });
  final double covered;
  final FocusProfile profile;
  final FocusPaint paint;
  static PhoneFocusStyle? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PhoneFocusStyle>();
  @override
  bool updateShouldNotify(PhoneFocusStyle old) =>
      old.paint != paint || old.profile != profile || old.covered != covered;
}

class ExtraDim extends StatelessWidget {
  const ExtraDim(this.brightness, {required this.child, super.key});
  final int brightness;
  final Widget child;
  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      child,
      if (brightness < 100)
        IgnorePointer(
          child: ColoredBox(
            color: Colors.black.withValues(alpha: 1 - brightness / 100),
          ),
        ),
    ],
  );
}
