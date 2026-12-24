import 'package:material_ui/material_ui.dart';

import '../../domain/story_words.dart';
import '../cover_colors.dart';
import '../tones.dart';

class StoryLook extends InheritedWidget {
  const StoryLook({
    required this.colors,
    required this.tones,
    required super.child,
    this.words = const StoryWords(),
    this.jacket = const SizedBox.shrink(),
    super.key,
  });
  final CoverColors colors;
  final Tones tones;
  final StoryWords words;
  final Widget jacket;

  static StoryLook of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<StoryLook>()!;

  Widget carry(Widget child) => ToneScope(
    tones,
    child: StoryLook(
      colors: colors,
      tones: tones,
      words: words,
      jacket: jacket,
      child: Material(type: MaterialType.transparency, child: child),
    ),
  );

  bool get dark => tones != Tones.paper;

  Color _tint(HSLColor from, double light, double strength) {
    final rich = from.saturation < .06
        ? from.saturation
        : from.saturation * .55 + .38;
    return from
        .withLightness(light)
        .withSaturation((rich * strength).clamp(0, 1))
        .toColor();
  }

  Color get ground => tones == Tones.contrast
      ? Colors.black
      : dark
      ? _tint(colors.primary, .085, .5)
      : _tint(colors.primary, .955, .5);
  Color get glow =>
      dark ? _tint(colors.primary, .27, .72) : _tint(colors.primary, .83, .85);
  Color get second =>
      dark ? _tint(colors.accent, .25, .68) : _tint(colors.accent, .85, .8);
  Color get card =>
      dark ? _tint(colors.primary, .18, .5) : _tint(colors.primary, .9, .6);
  Color get raised => dark ? const Color(0x17ffffff) : const Color(0xb8ffffff);
  Color get ink => dark ? Colors.white : const Color(0xff1b1917);
  Color get told => ink.withValues(alpha: dark ? .9 : .86);
  Color get quiet => ink.withValues(alpha: dark ? .66 : .68);
  Color get faint => ink.withValues(alpha: dark ? .2 : .17);
  Color get yes => dark ? const Color(0xff62d394) : const Color(0xff1c7446);
  Color get no => dark ? const Color(0xffffa270) : const Color(0xffa94a17);
  Color get here => gold;
  Color get marker => dark ? const Color(0x5c5fa8ff) : const Color(0x667db8ff);
  Color get button => ink;
  Color get onButton => dark ? Colors.black : Colors.white;

  Color face(int tone) {
    const hues = [214.0, 24.0, 166.0, 332.0, 266.0, 44.0, 192.0, 354.0, 128.0];
    return HSLColor.fromAHSL(
      1,
      hues[tone % hues.length],
      dark ? .34 : .4,
      dark ? .47 : .5,
    ).toColor();
  }

  @override
  bool updateShouldNotify(StoryLook old) =>
      old.colors != colors || old.tones != tones || old.words != words;
}

class StoryGround extends StatelessWidget {
  const StoryGround({required this.child, this.lean = 0, super.key});
  final Widget child;
  final double lean;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    if (look.tones == Tones.contrast) {
      return ColoredBox(color: look.ground, child: child);
    }
    return ColoredBox(
      color: look.ground,
      child: CustomPaint(
        painter: _Light(look.glow, look.second, lean),
        child: child,
      ),
    );
  }
}

class _Light extends CustomPainter {
  _Light(this.first, this.second, this.lean);
  final Color first, second;
  final double lean;

  @override
  void paint(Canvas canvas, Size size) {
    void glow(Alignment at, double reach, Color color, double strength) {
      canvas.drawRect(
        Offset.zero & size,
        Paint()
          ..shader = RadialGradient(
            center: at,
            radius: reach,
            colors: [
              color.withValues(alpha: strength),
              color.withValues(alpha: strength * .45),
              color.withValues(alpha: 0),
            ],
            stops: const [0, .45, 1],
          ).createShader(Offset.zero & size),
      );
    }

    glow(Alignment(-.7 + lean * 1.3, -1), 1.5, first, .95);
    glow(Alignment(1.1 - lean * 1.5, -.45 + lean * .3), 1.05, second, .7);
  }

  @override
  bool shouldRepaint(_Light old) =>
      old.first != first || old.second != second || old.lean != lean;
}
