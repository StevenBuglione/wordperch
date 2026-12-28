import 'dart:math' as math;

class TopVeil {
  const TopVeil({required this.near, required this.wide, required this.rich});
  final double near, wide, rich;

  static const night = TopVeil(near: .19, wide: .21, rich: 1);
  static const day = TopVeil(near: .2, wide: .29, rich: 1.5);

  static const holds = 32.0, fall = 61.0, ends = .2, bar = 54.0;
  static const reach = 40.6, lowest = 69.0;
  static const blurHolds = 48.0, blurFall = 40.0;
  static const nearBlur = 7.0, wideBlur = 30.0, alone = .95;
  static const waits = 6.0, arrives = 16.0;
  static const below = holds + fall, window = below + 11;

  double get left => near + wide;

  static double _eased(double share) => share * share * (3 - 2 * share);

  static double _evenly(double share) {
    const full = 1 / (1 - ends);
    return share < ends
        ? full * share * share / (2 * ends)
        : share > 1 - ends
        ? 1 - full * (1 - share) * (1 - share) / (2 * ends)
        : full * (share - ends / 2);
  }

  static double held(double down, {required double shown}) =>
      down > reach ? holds + (math.min(down, lowest) - holds) * shown : holds;

  static double arrived(double above) =>
      _eased(((above - waits) / (arrives - waits)).clamp(0.0, 1.0));

  static double share(double down, {double held = holds}) => down <= held
      ? 1
      : down >= below
      ? 0
      : 1 - _evenly((down - held) / (below - held));

  double over(double grey, {required double page, required double share}) =>
      grey + (page - grey) * (1 - left) * share;
}
