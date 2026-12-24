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

  ({double body, double gain, double color}) get plain {
    const steps = 10;
    var sum = 0.0, along = 0.0, spread = 0.0;
    for (var i = 0; i <= steps; i++) {
      final from = i / steps - .5;
      sum += over(i / steps);
      along += from * over(i / steps);
      spread += from * from;
    }
    final gain = along / spread;
    final clear = 1 - _curve(cover, .5);
    return (
      body: sum / (steps + 1) - gain / 2,
      gain: gain,
      color: (tint.$1 + .5 * tint.$2) * clear + tint.$3 + .5 * tint.$4,
    );
  }

  static double largeness(double shortestSide) {
    final share = ((shortestSide - 64) / 56).clamp(0.0, 1.0);
    return share * share * (3 - 2 * share);
  }

  static double blurOf(GlassTone small, GlassTone large, double share) =>
      small.blur + (large.blur - small.blur) * share;
}

abstract final class GlassForm {
  static const bend = 1.0, band = .51, reachOfBend = 52.0;
  static const shadeDrop = 8.0, shadeInside = 20.0, shadeOutside = 30.0;
  static const rim = .247, shine = -.157;
  static const line = .77, lineWidth = .83;
  static const nightMark = (.877, -.067, 1.22), dayMark = (1.134, -.19, 1.22);
  static const markBlur = 1.8;
  static const dayLineOver = .28, dayLineFall = .48;

  static double lit(double grey, double upright) {
    final share = .4 * upright + .6 * math.pow(upright, 5);
    return grey + share * (rim + shine * grey);
  }
}

double greyOf(double red, double green, double blue) =>
    .2126 * red + .7152 * green + .0722 * blue;
