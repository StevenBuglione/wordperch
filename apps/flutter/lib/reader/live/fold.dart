import 'dart:ui' show lerpDouble;

import 'package:flutter/animation.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

@immutable
class PanelFold {
  const PanelFold(this.whole, this.orb, this.t, {required this.still});
  final Rect whole, orb;
  final double t;
  final bool still;

  static const round = 42.0;
  static final seen = CurveTween(
    curve: const Interval(.06, .52, curve: Curves.easeOut),
  );

  Rect get area =>
      still ? whole : Rect.lerp(orb.deflate(orb.width * .06), whole, t)!;

  RRect get shape {
    if (t <= 0) return RRect.zero;
    final now = area;
    final corner = still ? round : lerpDouble(orb.width / 2, round, t)!;
    return RRect.fromRectAndRadius(
      now,
      Radius.circular(corner.clamp(0, now.shortestSide / 2)),
    );
  }

  ({Offset at, double scale}) place(Offset spot) {
    final now = area;
    final from = spot - whole.topLeft;
    return (
      at:
          now.topLeft +
          Offset(
            from.dx * now.width / whole.width,
            from.dy * now.height / whole.height,
          ),
      scale: now.width / whole.width,
    );
  }
}
