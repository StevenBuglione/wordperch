import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

import 'orb.dart';

@immutable
class LiveSeats {
  const LiveSeats(this.page, this.safe);
  final Size page;
  final EdgeInsets safe;
  static const margin = 24.0, gutter = 8.0, widest = 400.0;

  bool get sideways => page.height < 480 && page.width > page.height;

  double get left => sideways ? math.max(margin, safe.left) : margin;
  double get right => sideways ? math.max(gutter, safe.right) : gutter;

  double get panel => sideways
      ? math.min(widest, (page.width - left - right) / 2)
      : math.min(page.width - gutter * 2, widest);

  Rect get orb {
    final wide = centreOrb(page.height);
    final center = sideways
        ? Offset((left + _words) / 2, page.height * .3)
        : Offset(page.width / 2, page.height * .38);
    return Rect.fromCenter(center: center, width: wide, height: wide);
  }

  double get _words => page.width - right - panel - margin;

  Rect get words => Rect.fromLTRB(
    left,
    orb.bottom + (sideways ? 22 : 34),
    sideways ? _words : page.width - margin,
    page.height - math.max(safe.bottom, 14),
  );

  Rect corner(double bottom) => Rect.fromLTWH(
    page.width - math.max(22, sideways ? safe.right : 0) - cornerOrb,
    page.height - bottom - 12 - cornerOrb,
    cornerOrb,
    cornerOrb,
  );

  double get inset => left - margin;

  double get textLimit => sideways ? 1.3 : double.infinity;

  double lineSide(double plain) =>
      sideways ? math.max(plain, math.max(safe.left, safe.right)) : plain;

  @override
  bool operator ==(Object other) =>
      other is LiveSeats && other.page == page && other.safe == safe;

  @override
  int get hashCode => Object.hash(page, safe);
}
