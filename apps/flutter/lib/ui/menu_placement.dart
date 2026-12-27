import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import 'motion.dart';

class MenuStart {
  Rect button = Rect.zero;
}

class MenuPlacement extends SingleChildLayoutDelegate {
  MenuPlacement({
    required this.trigger,
    required this.direction,
    required this.insets,
    required this.width,
    this.progress,
    this.start,
    this.covers = false,
    this.beside = false,
  }) : super(relayout: progress);

  final Rect trigger;
  final Alignment direction;
  final EdgeInsets insets;
  final double width;
  final Animation<double>? progress;
  final MenuStart? start;
  final bool covers, beside;

  static const _apart = 8.0, _roomy = 260.0;

  double _under(double height) =>
      height - insets.bottom - trigger.bottom - _apart;
  double get _over => trigger.top - _apart - insets.top;
  bool _goesUnder(double height) => _under(height) >= math.min(_roomy, _over);

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) {
    final available = constraints.deflate(insets);
    return BoxConstraints.tightFor(
      width: math.min(width, available.maxWidth),
    ).copyWith(
      maxHeight: !beside
          ? available.maxHeight
          : _goesUnder(constraints.maxHeight)
          ? _under(constraints.maxHeight) + _apart + trigger.height
          : _over,
    );
  }

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    final maxY = math.max(
      insets.top,
      size.height - insets.bottom - childSize.height,
    );
    final maxX = math.max(
      insets.left,
      size.width - insets.right - childSize.width,
    );
    final above =
        (covers ? trigger.bottom : trigger.top - _apart) - childSize.height;
    final below = covers ? trigger.top : trigger.bottom + _apart;
    final prefersAbove = direction.y > 0;
    final fitsAbove = above >= insets.top;
    final fitsBelow = below <= maxY;
    final placeAbove = beside
        ? !_goesUnder(size.height)
        : fitsAbove && fitsBelow
        ? prefersAbove
        : fitsAbove ||
              (!fitsBelow &&
                  trigger.center.dy >
                      (size.height + insets.top - insets.bottom) / 2);
    final preferred = direction.y == 0
        ? trigger.center.dy - childSize.height / 2
        : placeAbove
        ? above
        : below;
    final y = preferred.clamp(insets.top, maxY).toDouble();
    final left =
        trigger.left +
        (trigger.width - childSize.width) * (direction.x + 1) / 2;
    final x = left.clamp(insets.left, maxX).toDouble();
    start?.button = trigger.shift(-Offset(x, y));
    final moving = progress;
    if (moving == null) return Offset(x, y);
    final from = trigger.center - childSize.center(Offset.zero);
    return Offset.lerp(from, Offset(x, y), curve.transform(moving.value))!;
  }

  @override
  bool shouldRelayout(MenuPlacement oldDelegate) =>
      trigger != oldDelegate.trigger ||
      direction != oldDelegate.direction ||
      width != oldDelegate.width ||
      insets != oldDelegate.insets ||
      covers != oldDelegate.covers ||
      beside != oldDelegate.beside ||
      progress != oldDelegate.progress;
}
