import 'dart:math' as math;

class GlassTone {
  const GlassTone({
    required this.blur,
    required this.wash,
    required this.tint,
    required this.cover,
    required this.detail,
    required this.shade,
  });

  final double blur, shade;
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
    blur: 15,
    wash: (.123, .899, -.396, -.142),
    tint: (1.25, -.567, .093, -.159),
    cover: (.07, -.296, .355, -.045),
    detail: (.01, -.111, .149, -.017),
    shade: .119,
  );
  static const largeDay = GlassTone(
    blur: 17,
    wash: (.528, .581, -.067, -.055),
    tint: (1.014, -.042, -.12, .212),
    cover: (.011, -.037, -.021, .119),
    detail: (.011, -.043, -.01, .123),
    shade: .072,
  );

  static const contrastNight = GlassTone.even(20 / 255, 5 / 255, shade: .026);
  static const contrastDay = GlassTone.even(235 / 255, 14 / 255, shade: .07);
  static const largeContrastNight = GlassTone.even(
    9 / 255,
    67 / 255,
    shade: .026,
  );
  static const largeContrastDay = GlassTone.even(
    230 / 255,
    18 / 255,
    shade: .07,
  );
  static const solidNight = GlassTone.even(20 / 255, 0, color: 0, shade: .026);
  static const solidDay = GlassTone.even(242 / 255, 0, color: 0, shade: .07);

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
  }) : wash = (body, gain, 0, 0),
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

  PlainGlass plainOn(double ground) =>
      PlainGlass._kept[(this, ground)] ??= PlainGlass._fit(this, ground);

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
}

class PlainGlass {
  const PlainGlass._(this.body, this.gain, this.color, this.page);

  final double body, gain, color, page;
  static final _kept = <(GlassTone, double), PlainGlass>{};
  static const _greys = 300, _shown = .6;

  static PlainGlass _fit(GlassTone tone, double ground) {
    const levels = [1 / 6, 1 / 2, 5 / 6], colors = 27;
    (double, double, double) mixed(int i) =>
        (levels[i ~/ 9], levels[i ~/ 3 % 3], levels[i % 3]);
    final over = tone.over(ground);
    final sums = [for (var i = 0; i < 3; i++) List.filled(4, 0.0)];
    void see(double page, double grey, double soft, double softGrey, int by) {
      final seen = [softGrey - ground, soft - softGrey, page - ground];
      final drawn = tone._drawn(page, grey, soft, softGrey) - over;
      for (var row = 0; row < 3; row++) {
        for (var at = 0; at < 3; at++) {
          sums[row][at] += by * seen[row] * seen[at];
        }
        sums[row][3] += by * seen[row] * drawn;
      }
    }

    for (final grey in levels) {
      see(grey, grey, grey, grey, 3 * _greys);
    }
    for (var i = 0; i < colors; i++) {
      final page = mixed(i), grey = greyOf(page.$1, page.$2, page.$3);
      for (var j = 0; j < colors; j++) {
        final near = mixed(j);
        final softGrey = (grey + greyOf(near.$1, near.$2, near.$3)) / 2;
        for (final (own, other) in [
          (page.$1, near.$1),
          (page.$2, near.$2),
          (page.$3, near.$3),
        ]) {
          see(own, grey, (own + other) / 2, softGrey, 1);
        }
      }
    }
    final found = _solve(sums, 3);
    final page = _shown * found[2].clamp(0.0, 1.0);
    for (final row in sums) {
      row.last -= page * row[2];
    }
    final [gain, color] = _solve(sums, 2);
    return PlainGlass._(over - (gain + page) * ground, gain, color, page);
  }

  static List<double> _solve(List<List<double>> sums, int size) {
    final rows = [
      for (final row in sums.take(size)) [...row.take(size), row.last],
    ];
    for (var at = 0; at < size; at++) {
      for (var row = at + 1; row < size; row++) {
        final share = rows[row][at] / rows[at][at];
        for (var i = at; i <= size; i++) {
          rows[row][i] -= share * rows[at][i];
        }
      }
    }
    final found = List.filled(size, 0.0);
    for (var row = size - 1; row >= 0; row--) {
      var left = rows[row][size];
      for (var i = row + 1; i < size; i++) {
        left -= rows[row][i] * found[i];
      }
      found[row] = left / rows[row][row];
    }
    return found;
  }
}

abstract final class GlassForm {
  static const nightGround = .083, dayGround = .945;
  static const bend = 1.0, band = .51, reachOfBend = 52.0;
  static const shadeDrop = 8.0, shadeInside = 20.0, shadeOutside = 30.0;
  static const rim = .247, shine = -.157;
  static const line = .77, lineWidth = .83;
  static const nightMark = (.877, -.067, 1.22), dayMark = (1.134, -.19, 1.22);
  static const markBlur = 1.8;
  static const dayLineOver = .28, dayLineFall = .48;

  static double lit(double grey, double upright) =>
      grey + lightAt(upright) * (rim + shine * grey);

  static double lightAt(double upright) =>
      .4 * upright + .6 * math.pow(upright, 5);

  static double glowAt(double inside) =>
      .9 * math.exp(-inside * inside) + .16 * math.exp(-inside * .38);
}

double greyOf(double red, double green, double blue) =>
    .2126 * red + .7152 * green + .0722 * blue;
