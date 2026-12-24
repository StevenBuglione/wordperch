import 'dart:math' as math;
import 'dart:typed_data';

enum CoverVerdict { cover, plain, printedPage, blank }

class CoverCheck {
  const CoverCheck({
    required this.paper,
    required this.colour,
    required this.rim,
    required this.lines,
    required this.even,
    required this.letters,
  });

  factory CoverCheck.read(ByteData rgba, int width) {
    final height = rgba.lengthInBytes ~/ 4 ~/ width;
    final rows = Float64List(height);
    var paper = 0, colour = 0, rim = 0, rimPaper = 0;
    for (var y = 0; y < height; y++) {
      for (var x = 0; x < width; x++) {
        final at = (y * width + x) * 4;
        final r = rgba.getUint8(at);
        final g = rgba.getUint8(at + 1);
        final b = rgba.getUint8(at + 2);
        final most = math.max(r, math.max(g, b));
        final least = math.min(r, math.min(g, b));
        final light = most > 218 && most - least < 34;
        rows[y] += (r + g + b) / 3 / width;
        if (light) paper++;
        if (most - least > 52) colour++;
        if (x > 1 && x < width - 2 && y > 1 && y < height - 2) continue;
        rim++;
        if (light) rimPaper++;
      }
    }
    final all = math.max(width * height, 1);
    final (lines, even, letters) = _lines(rows);
    return CoverCheck(
      paper: paper / all,
      colour: colour / all,
      rim: rimPaper / math.max(rim, 1),
      lines: lines,
      even: even,
      letters: letters,
    );
  }

  final double paper, colour, rim, even, letters;
  final int lines;

  CoverVerdict get verdict {
    if (paper > .9995) return CoverVerdict.blank;
    final colourless = paper > .5 && colour < .006 && rim > .97;
    if (!colourless) return CoverVerdict.cover;
    return lines >= 9 && even > .7 && letters < .021
        ? CoverVerdict.printedPage
        : CoverVerdict.plain;
  }

  static (int, double, double) _lines(Float64List rows) {
    final sorted = [...rows]..sort();
    final ground = sorted[(rows.length * .97).floor()];
    final ink = [for (final row in rows) math.max(0, ground - row)];
    final strong = [...ink]..sort();
    final level = strong[(ink.length * .85).floor()] * .45;
    if (level < 1) return (0, 0, 0);
    final starts = <int>[];
    final heights = <int>[];
    var from = -1;
    for (var y = 0; y <= ink.length; y++) {
      final inked = y < ink.length && ink[y] > level;
      if (inked && from < 0) from = y;
      if (inked || from < 0) continue;
      starts.add(from);
      heights.add(y - from);
      from = -1;
    }
    final gaps = [
      for (var i = 1; i < starts.length; i++) starts[i] - starts[i - 1],
    ];
    if (gaps.isEmpty) return (starts.length, 0, 0);
    final usual = ([...gaps]..sort())[gaps.length ~/ 2];
    final near = gaps.where((gap) => (gap - usual).abs() <= 1 + usual * .15);
    final height = (heights..sort())[heights.length ~/ 2];
    return (starts.length, near.length / gaps.length, height / ink.length);
  }
}
