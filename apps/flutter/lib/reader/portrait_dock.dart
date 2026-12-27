import 'dart:math' as math;
import 'dart:ui';

import 'package:flutter/animation.dart';

import '../domain/cover_shape.dart';
import '../ui/foot_room.dart';
import '../ui/tokens.dart';

abstract final class PortraitDock {
  static const tabs = UiSize.bar;
  static const gap = UiSize.barGap;
  static const height = UiSize.foldedBar;
  static const seat = Size(35 * CoverShape.seat, 35);
  static const limit = 440.0;
  static const lift = tabs + gap;
  static const expanded = lift + height;
  static const inset = (tabs - height) / 2;
  static const composer = 50.0;
  static const beside = composer + gap;
  static const tucked = Rect.fromLTWH(
    0,
    (tabs - composer) / 2,
    composer,
    composer,
  );
  static const _shrink = Interval(0, .8, curve: Curves.easeInOut);
  static const _narrow = 3.4, _gather = 5.5;
  static const squeezed = .955;

  static double edge(double width) => width < 360 ? 14 : 21;

  static double floor(double safe, {bool keyboard = false}) => keyboard
      ? 10
      : safe <= 0
      ? 12
      : FootRoom.over(safe, otherwise: 21);

  static double _through(Interval part, double fold) => fold <= 0
      ? fold
      : fold >= 1
      ? fold
      : part.transform(fold);

  static double shrink(double fold) => _through(_shrink, fold);
  static double narrow(double fold) => _ahead(fold, _narrow);
  static double gather(double fold) => _ahead(fold, _gather);

  static double opened(double narrowed) =>
      1 - math.pow(1 - narrowed.clamp(0, 1), _gather / _narrow).toDouble();

  static double _ahead(double fold, double by) =>
      fold <= 0 || fold >= 1 ? fold : 1 - math.pow(1 - fold, by).toDouble();

  static ({double bottom, double inset}) player(double fold) => (
    bottom: lift + (inset - lift) * fold,
    inset: (height + inset + gap) * narrow(fold),
  );

  static Rect row(double width, double fold) {
    final by = gather(fold);
    final tall = lerpDouble(tabs, height, by)!;
    final wide = lerpDouble(width - tabs - gap, height, by)!;
    return Rect.fromLTWH(inset * by, (tabs - tall) / 2, wide, tall);
  }

  static Rect search(double width, double fold) {
    final by = gather(fold);
    final size = lerpDouble(tabs, height, by)!;
    return Rect.fromLTWH(
      width - inset * by - size,
      (tabs - size) / 2,
      size,
      size,
    );
  }

  static double melt(double part) =>
      14 * math.sin(math.pi * part.clamp(0.0, 1.0));
}
