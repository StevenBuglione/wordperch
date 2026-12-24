import 'dart:math' as math;

class TopVeil {
  const TopVeil({required this.hide, required this.dim});
  final double hide, dim;

  static const below = 88.0, bar = 54.0, softBelow = 58.0;
  static const waits = 6.0, arrives = 16.0;
  static const blur = 1.85, alone = .95;
  static const turns = 220 / 255, turnsBack = 148 / 255;

  static bool paler({required bool pale, required double mean}) =>
      pale ? mean > turnsBack : mean > turns;

  static const curve = <(double, double)>[
    (0, 1),
    (4, .985),
    (10, .96),
    (16, .935),
    (22, .885),
    (28, .805),
    (34, .71),
    (40, .587),
    (46, .456),
    (52, .33),
    (58, .218),
    (64, .124),
    (70, .06),
    (76, .025),
    (82, .008),
    (88, 0),
  ];

  static TopVeil night(double mean) =>
      TopVeil(hide: .86 - .437 * mean - .114 * mean * mean, dim: 0);

  static TopVeil day(double pale) =>
      TopVeil(hide: .86 * pale, dim: .258 - .243 * pale);

  TopVeil get withoutBlur => TopVeil(hide: math.max(hide, alone), dim: dim);

  static double arrived(double above) {
    final share = ((above - waits) / (arrives - waits)).clamp(0.0, 1.0);
    return share * share * (3 - 2 * share);
  }

  static double share(double down) {
    if (down <= 0) return 1;
    for (var i = 1; i < curve.length; i++) {
      final (end, last) = curve[i];
      if (down > end) continue;
      final (start, first) = curve[i - 1];
      return first + (last - first) * (down - start) / (end - start);
    }
    return 0;
  }

  double over(double grey, {required double page, required double share}) {
    final covered = grey + (page - grey) * hide * share;
    return covered * (1 - dim * share);
  }
}
