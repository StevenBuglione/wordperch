import 'dart:math' as math;
import 'dart:ui';

abstract final class DropSplit {
  static const size = 44.0, apart = 14.0, pitch = size + apart;
  static const tag = 30.0, beside = 8.0;

  static double melt(double out, {double named = 0}) {
    if (out <= 0 || out >= 1) return 0;
    final alone = 1 - named.clamp(0.0, 1.0);
    final joined = math.min(70 * out, 120 * (1 - out)).clamp(0.0, 44.0);
    return joined * alone * alone;
  }

  static Offset middle(Offset home, int rank, double out) =>
      home - Offset(0, pitch * rank * out);

  static Rect drop(
    Offset home,
    int rank,
    double out, {
    double speed = 0,
    double swell = 0,
  }) {
    final pull = (speed.abs() * .022 * rank).clamp(0.0, .2);
    final wide = size * (1 + swell);
    return Rect.fromCenter(
      center: middle(home, rank, out),
      width: wide * (1 - pull * .7),
      height: wide * (1 + pull),
    );
  }

  static Rect label(
    Rect drop,
    double width,
    double out, {
    bool toLeft = false,
  }) {
    final shown = out.clamp(0.0, 1.0);
    final wide = tag + (width - tag) * shown;
    final near = lerpDouble(-tag, beside, shown)!;
    final left = toLeft ? drop.left - near - wide : drop.right + near;
    return Rect.fromLTWH(left, drop.center.dy - tag / 2, wide, tag);
  }

  static Rect room(Offset home, double label, {bool toLeft = false}) {
    const around = size / 2 + 34;
    final far = size / 2 + beside + label + 34;
    return Rect.fromLTRB(
      home.dx - (toLeft ? far : around),
      home.dy - pitch * 2 - around,
      home.dx + (toLeft ? around : far),
      home.dy + around,
    );
  }

  static const parted = .9;

  static double seen(double out) => ((out - .58) / .3).clamp(0.0, 1.0);
}
