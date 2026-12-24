abstract final class WritingDirection {
  static const _sample = 6000;

  static bool rightToLeft(String text) {
    var right = 0, left = 0;
    final end = text.length < _sample ? text.length : _sample;
    for (var i = 0; i < end; i++) {
      final unit = text.codeUnitAt(i);
      if (_mirrored(unit)) {
        right++;
      } else if (_latin(unit) || unit >= 0x370 && unit < 0x590) {
        left++;
      } else if (unit >= 0x900 && unit < 0x2000 || _eastern(unit)) {
        left++;
      }
    }
    return right > left;
  }

  static bool _mirrored(int unit) =>
      unit >= 0x590 && unit < 0x900 ||
      unit >= 0xfb1d && unit < 0xfe00 ||
      unit >= 0xfe70 && unit < 0xff00;

  static bool _latin(int unit) =>
      unit >= 0x41 && unit <= 0x5a ||
      unit >= 0x61 && unit <= 0x7a ||
      unit >= 0xc0 && unit < 0x250;

  static bool _eastern(int unit) =>
      unit >= 0x3040 && unit < 0xa000 || unit >= 0xac00 && unit < 0xd7b0;
}
