import 'dart:math' as math;

class GlassTone {
  const GlassTone({
    required this.blur,
    required this.wash,
    required this.tint,
    required this.cover,
    required this.detail,
    required this.shade,
    this.fine = 0,
  });

  final double blur, fine, shade;
  final (double, double, double, double) wash, tint, cover, detail;

  static const night = GlassTone(
    blur: 16,
    wash: (.108, 1.037, -.472, .031),
    tint: (1.285, -.345, .503, -.564),
    cover: (.419, -.471, .171, -.118),
    detail: (.066, .27, -.331, .016),
    shade: .012,
  );
  static const day = GlassTone(
    blur: 18,
    wash: (.268, .553, -.336, .318),
    tint: (.911, -.073, .066, .544),
    cover: (0, .465, .43, -.287),
    detail: (.254, .078, .642, -.295),
    shade: .012,
  );
  static const largeNight = GlassTone(
    blur: 16,
    fine: 5,
    wash: (.096, .934, -.565, -.016),
    tint: (1.051, -.373, .414, -.446),
    cover: (.317, -.985, 1.554, -.88),
    detail: (.06, -.006, .183, -.209),
    shade: .119,
  );
  static const largeDay = GlassTone(
    blur: 18,
    fine: 5,
    wash: (.311, .416, .203, -.164),
    tint: (1.004, .092, -.148, .553),
    cover: (-.06, .39, .298, -.204),
    detail: (.223, .066, .477, -.21),
    shade: .072,
  );

  static const contrastNight = GlassTone(
    blur: 16,
    wash: (.179, .354, -.041, -.082),
    tint: (1.514, -.304, .185, -.234),
    cover: (.834, -.249, .223, -.13),
    detail: (.08, -.011, 0, -.021),
    shade: .012,
  );
  static const contrastDay = GlassTone(
    blur: 18,
    wash: (.677, .278, -.044, .092),
    tint: (.463, -.186, -.006, .333),
    cover: (-.005, 1.06, -.264, -.241),
    detail: (.048, .691, .235, -.424),
    shade: .012,
  );
  static const largeContrastNight = GlassTone(
    blur: 40,
    wash: (.118, .25, -.159, .087),
    tint: (.607, -.073, 0, 0),
    cover: (0, 0, 0, 0),
    detail: (0, 0, 0, 0),
    shade: .119,
  );
  static const largeContrastDay = GlassTone(
    blur: 18,
    wash: (.749, .32, -.074, .004),
    tint: (.392, .2, 0, 0),
    cover: (0, 0, 0, 0),
    detail: (0, 0, 0, 0),
    shade: .072,
  );
  static const solidNight = GlassTone(
    blur: 16,
    wash: (.079, 0, 0, 0),
    tint: (.244, 0, 0, 0),
    cover: (0, 0, 0, 0),
    detail: (0, 0, 0, 0),
    shade: .012,
  );
  static const solidDay = GlassTone(
    blur: 18,
    wash: (.98, .029, 0, 0),
    tint: (.142, 0, 0, 0),
    cover: (0, 0, 0, 0),
    detail: (0, 0, 0, 0),
    shade: .012,
  );
  static const largeSolidNight = GlassTone(
    blur: 16,
    wash: (.079, 0, 0, 0),
    tint: (.168, 0, 0, 0),
    cover: (0, 0, 0, 0),
    detail: (0, 0, 0, 0),
    shade: .119,
  );
  static const largeSolidDay = GlassTone(
    blur: 18,
    wash: (.979, .033, 0, 0),
    tint: (.005, 0, 0, 0),
    cover: (0, 0, 0, 0),
    detail: (0, 0, 0, 0),
    shade: .072,
  );

  static const nightLens = GlassTone.even(
    .06,
    .96,
    color: .96,
    blur: 0,
    shade: .1,
  );
  static const dayLens = GlassTone.even(
    .02,
    .97,
    color: .97,
    blur: 0,
    shade: .1,
  );

  const GlassTone.even(
    double body,
    double gain, {
    double color = .12,
    this.blur = 2.5,
    required this.shade,
  }) : fine = 0,
       wash = (body, gain, 0, 0),
       tint = (color, 0, color, 0),
       cover = (blur == 0 ? 1 : 0, 0, 0, 0),
       detail = (blur == 0 ? body : 0, blur == 0 ? gain : 0, 0, 0);

  static double _curve((double, double, double, double) of, double grey) =>
      of.$1 + grey * (of.$2 + grey * (of.$3 + grey * of.$4));

  double over(double grey) {
    final soft = _curve(wash, grey).clamp(0.0, 1.0);
    final clear = 1 - _curve(cover, grey).clamp(0.0, 1.0);
    return (soft * clear + _curve(detail, grey).clamp(0.0, 1.0)).clamp(0, 1);
  }

  PlainGlass plainOn(double ground, {bool words = false}) =>
      PlainGlass._kept[(this, ground, words)] ??= PlainGlass._fit(
        this,
        ground,
        words: words,
      );

  double _drawn(double page, double grey, double soft, double softGrey) {
    final washed =
        _curve(wash, softGrey) +
        (tint.$1 + tint.$2 * softGrey) * (soft - softGrey);
    final sharp =
        _curve(detail, grey) + (tint.$3 + tint.$4 * grey) * (page - grey);
    final clear = 1 - _curve(cover, grey).clamp(0.0, 1.0);
    return (washed.clamp(0.0, 1.0) * clear + sharp.clamp(0.0, 1.0)).clamp(0, 1);
  }

  static double largeness(double shortestSide) {
    final share = ((shortestSide - 64) / 56).clamp(0.0, 1.0);
    return share * share * (3 - 2 * share);
  }

  static double blurOf(GlassTone small, GlassTone large, double share) =>
      small.blur + (large.blur - small.blur) * share;

  static double fineOf(GlassTone small, GlassTone large, double share) =>
      small.fine + (large.fine - small.fine) * share;
}

class PlainGlass {
  const PlainGlass._(
    this.body,
    this.gain,
    this.color,
    this.page, {
    required this.curved,
  });

  final double body, gain, color, page;
  final bool curved;
  static final _kept = <(GlassTone, double, bool), PlainGlass>{};
  static const _shown = .6, _mostBehindWords = .46, _colorBehindWords = .5;

  static double lift(double value) =>
      value > .25 ? math.sqrt(value) : ((16 * value - 12) * value + 4) * value;

  static PlainGlass _fit(GlassTone tone, double ground, {required bool words}) {
    const levels = [1 / 6, 1 / 2, 5 / 6], colors = 27;
    (double, double, double) mixed(int i) =>
        (levels[i ~/ 9], levels[i ~/ 3 % 3], levels[i % 3]);
    final curved = ground < .5;
    double curve(double value) => curved ? lift(value) : value;
    final start = curve(ground), over = tone.over(ground);
    final sums = [for (var i = 0; i < 3; i++) List.filled(4, 0.0)];
    for (var i = 0; i < colors; i++) {
      final page = mixed(i), grey = greyOf(page.$1, page.$2, page.$3);
      for (var j = 0; j < colors; j++) {
        final near = mixed(j);
        final softs = [
          (page.$1 + near.$1) / 2,
          (page.$2 + near.$2) / 2,
          (page.$3 + near.$3) / 2,
        ];
        final [red, green, blue] = softs;
        final softGrey = greyOf(red, green, blue);
        final seenGrey = greyOf(curve(red), curve(green), curve(blue));
        for (final (own, soft) in [
          (page.$1, red),
          (page.$2, green),
          (page.$3, blue),
        ]) {
          final seen = [seenGrey - start, curve(soft) - seenGrey, own - ground];
          final drawn =
              (tone.fine > 0
                  ? tone._drawn(soft, softGrey, soft, softGrey)
                  : tone._drawn(own, grey, soft, softGrey)) -
              over;
          for (var row = 0; row < 3; row++) {
            for (var at = 0; at < 3; at++) {
              sums[row][at] += seen[row] * seen[at];
            }
            sums[row][3] += seen[row] * drawn;
          }
        }
      }
    }
    final page = _shown * _last(sums).clamp(0.0, 1.0);
    final far = curved ? 1.0 : 0.0;
    final gain =
        (math.min(tone.over(far), words ? _mostBehindWords : 1) -
            over -
            page * (far - ground)) /
        (curve(far) - start);
    final [_, chroma, _] = sums;
    final color = (chroma[3] - gain * chroma[0] - page * chroma[2]) / chroma[1];
    return PlainGlass._(
      over - gain * start - page * ground,
      gain,
      words ? color * _colorBehindWords : color,
      page,
      curved: curved,
    );
  }

  static double _last(List<List<double>> sums) {
    final rows = [
      for (final row in sums) [...row],
    ];
    for (var at = 0; at < 2; at++) {
      for (var row = at + 1; row < 3; row++) {
        final share = rows[row][at] / rows[at][at];
        for (var i = at; i < 4; i++) {
          rows[row][i] -= share * rows[at][i];
        }
      }
    }
    return rows[2][3] / rows[2][2];
  }
}

abstract final class GlassForm {
  static const nightGround = .083, dayGround = .945;
  static const bend = 1.0, band = .51, reachOfBend = 52.0;
  static const shadeDrop = 8.0, shadeInside = 20.0, shadeOutside = 30.0;
  static const rim = .247, shine = -.157;
  static const line = .77, lineWidth = .83;
  static const nightMark = (.877, -.067, 1.22), dayMark = (1.134, -.19, 1.22);
  static const firmDayMark = (1.128, -.207, 1.22);
  static const markBlur = 1.8;
  static const settles = .5;
  static const dayLineOver = .25, dayLineFall = .6;

  static double lit(double grey, double upright) =>
      grey + lightAt(upright) * (rim + shine * grey);

  static double lightAt(double upright) =>
      .4 * upright + .6 * math.pow(upright, 5);

  static double glowAt(double inside) =>
      .9 * math.exp(-inside * inside) + .16 * math.exp(-inside * .38);
}

abstract final class ChosenTab {
  static const contrastNight = (92 / 255, 184 / 255, 1.0);
  static const contrastDay = (30 / 255, 110 / 255, 244 / 255);
  static const solidNight = (0.0, 145 / 255, 1.0);
  static const solidDay = (0.0, 130 / 255, 248 / 255);

  static (double, double, double) night(double grey) {
    final (gain, body, _) = GlassForm.nightMark;
    final under = (gain * GlassTone.night.over(grey) + body).clamp(0.0, 1.0);
    return (.59 * under, .569 + .59 * under, 1);
  }

  static (double, double, double) day(double grey) {
    final (gain, body, _) = GlassForm.dayMark;
    final under = (gain * GlassTone.day.over(grey) + body).clamp(0.0, 1.0);
    return (0, .261 + .272 * under, .643 + .36 * under);
  }
}

double greyOf(double red, double green, double blue) =>
    .2126 * red + .7152 * green + .0722 * blue;
