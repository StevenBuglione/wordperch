import 'dart:math' as math;

enum PortraitPlace {
  across,
  round,
  none;

  static PortraitPlace of(int width, int height) {
    if (math.min(width, height) < 120) return none;
    final shape = width / height;
    return width >= 720 && shape >= .55 && shape <= 1.15 ? across : round;
  }

  static double roundSize(int width, int height) =>
      (math.min(width, height) / 2.2).clamp(64.0, 132.0);
}
