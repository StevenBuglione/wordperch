import 'dart:math' as math;
import 'dart:typed_data';

enum CoverVerdict { cover, printedPage, blank }

class CoverCheck {
  const CoverCheck(this.paper, this.colour, this.rim);

  factory CoverCheck.read(ByteData rgba, int width) {
    final pixels = rgba.lengthInBytes ~/ 4;
    final height = pixels ~/ width;
    var paper = 0, colour = 0, rim = 0, rimPaper = 0;
    for (var i = 0; i < pixels; i++) {
      final r = rgba.getUint8(i * 4);
      final g = rgba.getUint8(i * 4 + 1);
      final b = rgba.getUint8(i * 4 + 2);
      final most = math.max(r, math.max(g, b));
      final least = math.min(r, math.min(g, b));
      final light = most > 218 && most - least < 34;
      if (light) paper++;
      if (most - least > 52) colour++;
      final x = i % width, y = i ~/ width;
      if (x > 1 && x < width - 2 && y > 1 && y < height - 2) continue;
      rim++;
      if (light) rimPaper++;
    }
    final all = math.max(pixels, 1);
    return CoverCheck(paper / all, colour / all, rimPaper / math.max(rim, 1));
  }

  final double paper, colour, rim;

  CoverVerdict get verdict => paper > .985
      ? CoverVerdict.blank
      : paper > .72 && colour < .012 && rim > .9
      ? CoverVerdict.printedPage
      : CoverVerdict.cover;
}
