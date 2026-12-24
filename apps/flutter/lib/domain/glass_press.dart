import 'dart:math' as math;
import 'dart:ui';

abstract final class GlassPress {
  static const swell = 16.0;

  static Rect place(Rect rest, {double lift = 1, Offset pull = Offset.zero}) {
    final grown = 1 + swell * lift / rest.longestSide;
    final stretch = pullOn(pull, rest);
    return Rect.fromCenter(
      center: rest.center + stretch.drift,
      width: rest.width * (grown + stretch.wide),
      height: rest.height * (grown - stretch.wide),
    );
  }

  static const slack = 25.0, give = .0005, follow = .0415;

  static ({Offset drift, double wide}) pullOn(Offset pull, Rect rest) {
    final far = pull.distance;
    if (far <= 0) return (drift: Offset.zero, wide: 0);
    final over = math.sqrt(far * far + slack * slack) - slack;
    final way = pull / far;
    return (
      drift: way * over * follow,
      wide: (way.dx * way.dx - way.dy * way.dy) * over * give,
    );
  }
}
