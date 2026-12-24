import 'dart:math' as math;

double within(double v, [double low = 0, double high = 1]) => v < low
    ? low
    : v > high
    ? high
    : v;
double mix(double a, double b, double t) => a + (b - a) * t;
double seg(double t, double from, double to) =>
    within((t - from) / (to - from));
double inOut(double t) =>
    t < .5 ? 4 * t * t * t : 1 - math.pow(-2 * t + 2, 3) / 2;
double out(double t) => 1 - math.pow(1 - t, 3).toDouble();
double smooth(double t) => t * t * (3 - 2 * t);
double spring(double t, [double swing = 9, double calm = 5]) =>
    t <= 0 ? 0 : 1 - math.exp(-calm * t) * math.cos(swing * t);

class SteadyRandom {
  SteadyRandom(this._seed);
  int _seed;
  void restart(int seed) => _seed = seed;
  double next() {
    _seed = (_seed * 16807) % 2147483647;
    return _seed / 2147483647;
  }
}
