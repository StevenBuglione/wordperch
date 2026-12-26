import 'package:flutter/widgets.dart';

abstract final class LandscapeDock {
  static const inset = 10.0;
  static const bottom = 6.0;
  static const limit = 780.0;
  static const gap = 10.0;
  static const taken = 76.0;
  static double width(double available) => available.clamp(0.0, limit);
  static double player(double span) => (span * .34).clamp(192.0, 266.0);
  static Rect bounds(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final safe = MediaQuery.paddingOf(context);
    final available = size.width - safe.horizontal;
    final span = width(available - inset * 2);
    final w = player(span);
    final start = safe.left + (available - span) / 2;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    return Rect.fromLTWH(
      rtl ? start : start + span - w,
      size.height - safe.bottom - bottom - 50,
      w,
      50,
    );
  }
}
