import 'dart:math' as math;

typedef Spot = ({double x, double y});
typedef Extent = ({double width, double height});

double apart(Spot a, Spot b) =>
    math.sqrt((a.x - b.x) * (a.x - b.x) + (a.y - b.y) * (a.y - b.y));

Spot between(Spot a, Spot b, double t) =>
    (x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t);

class Area {
  const Area(this.left, this.top, this.right, this.bottom);
  Area.around(Spot center, Extent size)
    : left = center.x - size.width / 2,
      top = center.y - size.height / 2,
      right = center.x + size.width / 2,
      bottom = center.y + size.height / 2;
  final double left, top, right, bottom;

  Spot get center => (x: (left + right) / 2, y: (top + bottom) / 2);
  double get width => right - left;
  double get height => bottom - top;

  Area grown(double x, [double? y]) =>
      Area(left - x, top - (y ?? x), right + x, bottom + (y ?? x));

  bool holds(Spot at) =>
      at.x > left && at.x < right && at.y > top && at.y < bottom;

  bool meets(Area other) =>
      left < other.right &&
      right > other.left &&
      top < other.bottom &&
      bottom > other.top;

  bool within(Area other) =>
      left >= other.left &&
      right <= other.right &&
      top >= other.top &&
      bottom <= other.bottom;
}

bool crosses(Spot a, Spot b, Spot c, Spot d) {
  double side(Spot p, Spot q, Spot r) =>
      (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
  return side(a, b, c) * side(a, b, d) < 0 && side(c, d, a) * side(c, d, b) < 0;
}

class SteadyDice {
  SteadyDice([this._state = 20261223]);
  int _state;

  double roll() {
    _state = _state * 48271 % 2147483647;
    return _state / 2147483647;
  }

  int below(int count) => (roll() * count).floor().clamp(0, count - 1);
}
