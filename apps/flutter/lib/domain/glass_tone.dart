class GlassTone {
  const GlassTone({
    required this.body,
    required this.gain,
    required this.color,
    required this.blur,
    required this.rim,
    required this.shine,
    required this.shade,
  });

  final double body, gain, color, blur, rim, shine, shade;

  factory GlassTone.fromParts(List<double> parts) => GlassTone(
    body: parts[0],
    gain: parts[1],
    color: parts[2],
    blur: parts[3],
    rim: parts[4],
    shine: parts[5],
    shade: parts[6],
  );

  List<double> get parts => [body, gain, color, blur, rim, shine, shade];

  static const solidNight = GlassTone(
    body: 20 / 255,
    gain: 0,
    color: 0,
    blur: 0,
    rim: .09,
    shine: .27,
    shade: .026,
  );
  static const solidDay = GlassTone(
    body: 242 / 255,
    gain: 0,
    color: 0,
    blur: 0,
    rim: .61,
    shine: -.6,
    shade: .07,
  );

  static GlassTone behind(
    double mean, {
    required bool pale,
    required bool large,
  }) =>
      (large
              ? (pale ? _largeDay : _largeNight)
              : (pale ? _smallDay : _smallNight))
          .at(mean.clamp(0.0, 1.0));

  GlassTone through(double hidden) => GlassTone(
    body: body + gain * hidden,
    gain: gain,
    color: color,
    blur: blur,
    rim: rim,
    shine: shine,
    shade: shade,
  );

  static GlassTone contrasted(
    double mean, {
    required bool pale,
    required bool large,
  }) {
    final solid = pale ? solidDay : solidNight;
    final (low, high) = switch ((pale, large)) {
      (false, false) => (20.0, 25.0),
      (true, false) => (235.0, 249.0),
      (false, true) => (9.0, 76.0),
      (true, true) => (230.0, 248.0),
    };
    return GlassTone(
      body: (low + (high - low) * mean) / 255,
      gain: 0,
      color: .12,
      blur: 2.5,
      rim: solid.rim,
      shine: solid.shine,
      shade: solid.shade,
    );
  }

  static GlassTone mix(GlassTone a, GlassTone b, double share) {
    if (share <= 0) return a;
    if (share >= 1) return b;
    double between(double from, double to) => from + (to - from) * share;
    return GlassTone(
      body: between(a.body, b.body),
      gain: between(a.gain, b.gain),
      color: between(a.color, b.color),
      blur: between(a.blur, b.blur),
      rim: between(a.rim, b.rim),
      shine: between(a.shine, b.shine),
      shade: between(a.shade, b.shade),
    );
  }

  static double largeness(double shortestSide) {
    final share = ((shortestSide - 64) / 56).clamp(0.0, 1.0);
    return share * share * (3 - 2 * share);
  }
}

abstract final class GlassForm {
  static const bend = 1.15, band = .45, reachOfBend = 38.0, steep = 2.2;
  static const rimWidth = 1.0;
  static const shadeDrop = 8.0, shadeInside = 20.0, shadeOutside = 30.0;
}

class GlassSwitch {
  const GlassSwitch({required this.rises, required this.falls});
  final double rises, falls;

  static const night = GlassSwitch(rises: 220 / 255, falls: 148 / 255);
  static const day = GlassSwitch(rises: 124 / 255, falls: 52 / 255);

  bool next({required bool pale, required double mean}) =>
      pale ? mean > falls : mean > rises;
}

double greyOf(double red, double green, double blue) =>
    .2126 * red + .7152 * green + .0722 * blue;

class _Rule {
  const _Rule({
    required this.flat,
    required this.gain,
    required this.color,
    required this.blur,
    required this.rim,
    required this.shine,
    required this.shade,
  });

  final List<(double, double)> flat;
  final (double, double, double) gain, color;
  final double blur, rim, shine;
  final List<(double, double)> shade;

  GlassTone at(double mean) {
    double curve((double, double, double) of) =>
        of.$1 + of.$2 * mean + of.$3 * mean * mean;
    final grey = mean * 255;
    final slope = curve(gain);
    return GlassTone(
      body: _along(flat, grey) / 255 - slope * mean,
      gain: slope,
      color: curve(color),
      blur: blur,
      rim: rim,
      shine: shine,
      shade: _along(shade, grey),
    );
  }
}

double _along(List<(double, double)> points, double at) {
  if (at <= points.first.$1) return points.first.$2;
  for (var i = 1; i < points.length; i++) {
    final (end, high) = points[i];
    if (at > end) continue;
    final (start, low) = points[i - 1];
    return low + (high - low) * (at - start) / (end - start);
  }
  return points.last.$2;
}

const _smallNight = _Rule(
  flat: [
    (0, 19),
    (24, 25),
    (56, 37),
    (64, 42),
    (72, 50),
    (80, 57),
    (96, 70),
    (112, 82),
    (128, 89),
    (144, 93),
    (160, 96),
    (192, 103),
    (216, 108),
    (255, 116),
  ],
  gain: (.353, .167, -.565),
  color: (.739, -.448, .139),
  blur: 2.5,
  rim: .09,
  shine: .27,
  shade: [(0, .026)],
);

const _smallDay = _Rule(
  flat: [
    (0, 152),
    (56, 171),
    (64, 174),
    (72, 179),
    (96, 188),
    (112, 196),
    (128, 205),
    (144, 216),
    (160, 223),
    (176, 230),
    (192, 236),
    (208, 242),
    (224, 247),
    (240, 250),
    (255, 253),
  ],
  gain: (.067, .818, -.749),
  color: (.244, .483, .02),
  blur: 2.5,
  rim: .61,
  shine: -.604,
  shade: [(0, .137), (128, .137), (192, .117), (255, .055)],
);

const _largeNight = _Rule(
  flat: [
    (0, 16),
    (24, 25),
    (72, 42),
    (128, 60),
    (160, 69),
    (192, 77.5),
    (224, 86),
    (255, 94),
  ],
  gain: (.385, -.495, .288),
  color: (.808, -.422, .236),
  blur: 6.5,
  rim: .133,
  shine: .32,
  shade: [(0, .119)],
);

const _largeDay = _Rule(
  flat: [
    (0, 179),
    (24, 187),
    (72, 202),
    (128, 219),
    (160, 228),
    (192, 236),
    (224, 243),
    (255, 250),
  ],
  gain: (.302, -.008, -.114),
  color: (.688, -.187, .429),
  blur: 6,
  rim: .79,
  shine: -.79,
  shade: [(0, .072)],
);
