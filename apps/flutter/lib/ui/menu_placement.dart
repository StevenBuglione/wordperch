import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import 'motion.dart';

class MenuPlacement extends SingleChildLayoutDelegate {
  MenuPlacement({
    required this.trigger,
    required this.direction,
    required this.insets,
    required this.width,
    required this.progress,
  }) : super(relayout: progress);

  final Rect trigger;
  final Alignment direction;
  final EdgeInsets insets;
  final double width;
  final Animation<double> progress;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) {
    final available = constraints.deflate(insets);
    return BoxConstraints.tightFor(
      width: math.min(width, available.maxWidth),
    ).copyWith(maxHeight: available.maxHeight);
  }

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    const gap = 8.0;
    final maxY = math.max(
      insets.top,
      size.height - insets.bottom - childSize.height,
    );
    final maxX = math.max(
      insets.left,
      size.width - insets.right - childSize.width,
    );
    final above = trigger.top - gap - childSize.height;
    final below = trigger.bottom + gap;
    final prefersAbove = direction.y > 0;
    final fitsAbove = above >= insets.top;
    final fitsBelow = below <= maxY;
    final placeAbove = fitsAbove && fitsBelow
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
    final from = trigger.center - childSize.center(Offset.zero);
    return Offset.lerp(from, Offset(x, y), curve.transform(progress.value))!;
  }

  @override
  bool shouldRelayout(MenuPlacement oldDelegate) =>
      trigger != oldDelegate.trigger ||
      direction != oldDelegate.direction ||
      width != oldDelegate.width ||
      insets != oldDelegate.insets ||
      progress != oldDelegate.progress;
}
