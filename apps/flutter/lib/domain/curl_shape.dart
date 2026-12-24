import 'dart:math' as math;

class CurlShape {
  const CurlShape._(this.axis, this.tilt, this.radius, this.shade);

  factory CurlShape({
    required double width,
    required double height,
    required double turn,
    required double grip,
  }) {
    final pulled = 2 * width * turn;
    final opened = _smooth(pulled / (width * .5));
    final lean = (grip - .5) * _lean * opened * (1 - turn / full);
    final radius =
        math.min(_widest, width * _roll) *
        (.35 + .65 * _smooth(pulled / (width * .7)));
    final along = 1 / math.sqrt(1 + lean * lean);
    final lifted = _lifted(pulled / along, radius);
    return CurlShape._(
      (width + height * grip * lean) * along - lifted,
      lean,
      radius,
      1 - _smooth((turn / full - .8) / .2),
    );
  }

  static const full = .95;
  static const _lean = .8, _widest = 52.0, _roll = .115;
  final double axis, tilt, radius, shade;

  double edgeAt(double width, double height, double grip) {
    final along = 1 / math.sqrt(1 + tilt * tilt);
    final lifted = (width + height * grip * tilt) * along - axis;
    final moved = lifted < math.pi * radius
        ? lifted - radius * math.sin(lifted / radius)
        : 2 * lifted - math.pi * radius;
    return width - moved * along;
  }

  static double _smooth(double share) {
    final t = share.clamp(0.0, 1.0);
    return t * t * (3 - 2 * t);
  }

  static double _lifted(double moved, double radius) {
    if (moved >= math.pi * radius) return (moved + math.pi * radius) / 2;
    final goal = moved / radius;
    var low = 0.0, high = math.pi;
    for (var i = 0; i < 26; i++) {
      final middle = (low + high) / 2;
      if (middle - math.sin(middle) < goal) {
        low = middle;
      } else {
        high = middle;
      }
    }
    return low * radius;
  }
}
