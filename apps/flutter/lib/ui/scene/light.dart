import 'package:material_ui/material_ui.dart';

import 'spec.dart';

class SceneLight {
  factory SceneLight(SceneSpec s) {
    final (top, low, glow, ground) = switch (s.hour) {
      Hour.dawn => (
        const Color(0xff5b6c9c),
        const Color(0xfff3bd9a),
        const Color(0xffffe0b0),
        const Color(0xff5f6f63),
      ),
      Hour.day => (
        const Color(0xff4f93c9),
        const Color(0xffcfe6ec),
        const Color(0xfffff4d6),
        const Color(0xff6d9463),
      ),
      Hour.dusk => (
        const Color(0xff2b2a55),
        const Color(0xffe58a62),
        const Color(0xffffc98a),
        const Color(0xff4a4450),
      ),
      Hour.night => (
        const Color(0xff0b1029),
        const Color(0xff33456f),
        const Color(0xffe9ecff),
        const Color(0xff232c45),
      ),
    };
    final (tint, much) = switch (s.mood) {
      Mood.calm => (const Color(0xff4d6c8c), .06),
      Mood.warm => (const Color(0xffd98a4c), .16),
      Mood.tense => (const Color(0xff7a1f2c), .24),
      Mood.sad => (const Color(0xff4f6078), .30),
      Mood.eerie => (const Color(0xff2d5a52), .28),
      Mood.joyful => (const Color(0xfff2b35c), .14),
    };
    final heavy = switch (s.weather) {
      Weather.storm => .52,
      Weather.rain => .38,
      Weather.fog => .34,
      Weather.snow => .22,
      Weather.cloud => .20,
      _ => .0,
    };
    final cloud = s.hour == Hour.night
        ? const Color(0xff1b2333)
        : const Color(0xff7f8a99);
    Color mix(Color c, [double keep = 1]) {
      var next = Color.lerp(c, tint, much * keep)!;
      if (s.color case final own?) next = Color.lerp(next, own, .18 * keep)!;
      return Color.lerp(next, cloud, heavy * keep)!;
    }

    return SceneLight._(
      top: mix(top),
      low: mix(low),
      glow: Color.lerp(glow, tint, much * .5)!,
      ground: mix(ground),
      dark: s.hour == Hour.night
          ? .62
          : s.hour == Hour.day
          ? .12
          : .34,
      lamps: s.hour == Hour.night || s.hour == Hour.dusk,
    );
  }
  const SceneLight._({
    required this.top,
    required this.low,
    required this.glow,
    required this.ground,
    required this.dark,
    required this.lamps,
  });
  final Color top, low, glow, ground;
  final double dark;
  final bool lamps;

  Color away(Color c, double far) => Color.lerp(c, low, far)!;
  Color dim(Color c, [double more = 0]) =>
      Color.lerp(c, const Color(0xff0c0d1a), (dark + more).clamp(0, .92))!;
}

Color shade(Color c, double by) => by < 0
    ? Color.lerp(c, const Color(0xff0a0912), -by)!
    : Color.lerp(c, const Color(0xfffff6e6), by)!;
