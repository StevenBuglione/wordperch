import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui';

double brightness(double red, double green, double blue) {
  double linear(double value) {
    final c = value.clamp(0, 255) / 255;
    return c <= .04045
        ? c / 12.92
        : math.pow((c + .055) / 1.055, 2.4).toDouble();
  }

  return .2126 * linear(red) + .7152 * linear(green) + .0722 * linear(blue);
}

double contrast(Color a, Color b) {
  final (one, two) = (a.computeLuminance(), b.computeLuminance());
  return (math.max(one, two) + .05) / (math.min(one, two) + .05);
}

double scaleUnder(
  double ceiling,
  ByteData pixels,
  List<double> matrix, {
  int step = 7,
}) {
  final spots = <(double, double, double)>[
    for (var at = 0; at + 4 <= pixels.lengthInBytes; at += 4 * step)
      _through(
        matrix,
        pixels.getUint8(at),
        pixels.getUint8(at + 1),
        pixels.getUint8(at + 2),
      ),
  ];
  bool fits(double scale) => spots.every(
    (spot) =>
        brightness(spot.$1 * scale, spot.$2 * scale, spot.$3 * scale) <=
        ceiling,
  );
  if (fits(1)) return 1;
  var (low, high) = (0.0, 1.0);
  for (var i = 0; i < 9; i++) {
    final middle = (low + high) / 2;
    fits(middle) ? low = middle : high = middle;
  }
  return low;
}

(double, double, double) _through(List<double> m, int r, int g, int b) {
  double row(int at) => (m[at] * r + m[at + 1] * g + m[at + 2] * b + m[at + 4])
      .clamp(0, 255)
      .toDouble();
  return (row(0), row(5), row(10));
}

List<double> scaled(List<double> matrix, double by) => [
  for (final (i, value) in matrix.indexed) i < 15 ? value * by : value,
];
