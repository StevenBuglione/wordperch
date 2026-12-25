import 'package:flutter/physics.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

abstract final class Follow {
  static final _spring = SpringDescription.withDampingRatio(
    mass: 1,
    stiffness: 260,
  );
  static final _going = Expando<BallisticScrollActivity>('Follow');

  static void to(BuildContext context, ScrollPosition position, double goal) {
    if (!position.hasContentDimensions) return;
    final end = goal.clamp(position.minScrollExtent, position.maxScrollExtent);
    if (position is! ScrollPositionWithSingleContext ||
        MediaQuery.disableAnimationsOf(context)) {
      if (position.pixels != end) position.jumpTo(end);
      return;
    }
    final before = _going[position];
    final speed = before != null && position.isScrollingNotifier.value
        ? before.velocity
        : 0.0;
    if (speed == 0 && (position.pixels - end).abs() < .5) return;
    final activity = BallisticScrollActivity(
      position,
      SpringSimulation(_spring, position.pixels, end, speed, snapToEnd: true),
      position.context.vsync,
      false,
    );
    _going[position] = activity;
    position.beginActivity(activity);
  }

  static void reveal(
    BuildContext context, {
    EdgeInsets room = const EdgeInsets.fromLTRB(108, 132, 108, 108),
  }) {
    final target = context.findRenderObject();
    if (target is! RenderBox || !target.attached || !target.hasSize) return;
    var scroll = Scrollable.maybeOf(context);
    while (scroll != null) {
      final position = scroll.position;
      final viewport = RenderAbstractViewport.maybeOf(target);
      if (viewport == null || !position.hasContentDimensions) return;
      final upright = position.axis == Axis.vertical;
      final before = upright ? room.top : room.left;
      final after = upright ? room.bottom : room.right;
      final leading = viewport.getOffsetToReveal(target, 0).offset - before;
      final trailing = viewport.getOffsetToReveal(target, 1).offset + after;
      final now = position.pixels;
      final goal = leading < trailing || now > leading
          ? leading
          : now < trailing
          ? trailing
          : now;
      final near = goal - position.minScrollExtent < before;
      to(scroll.context, position, near ? position.minScrollExtent : goal);
      final outside = scroll.context;
      scroll = outside.mounted ? Scrollable.maybeOf(outside) : null;
    }
  }
}
