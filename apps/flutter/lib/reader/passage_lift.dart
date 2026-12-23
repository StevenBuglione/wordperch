import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../domain/text_anchor.dart';
import 'page_layout.dart';

class PassageWindow {
  const PassageWindow(this.level, this.height);
  final Animation<double> level;
  final double height;

  double lift(double top, double bottom) {
    final room = height - 36;
    if (room <= 0 || bottom <= room) return 0;
    final centered = (top + bottom - height) / 2;
    return math.max(0, math.min(top - 14, centered));
  }

  double pageLift(PageLayout layout, int start, int end, ReadRange range) {
    if (range.start < start || range.start >= end) return 0;
    double top = 0, bottom = 0;
    layout.measureLines(start, end, (line) {
      if (line.at <= range.start) top = line.top;
      if (line.at < range.end) bottom = line.bottom;
    });
    return lift(top, bottom);
  }
}

class PassageLift extends StatelessWidget {
  const PassageLift(this.window, this.distance, this.child, {super.key});

  final PassageWindow? window;
  final double distance;
  final Widget child;

  @override
  Widget build(BuildContext context) => ClipRect(
    clipBehavior: distance > 0 ? Clip.hardEdge : Clip.none,
    child: AnimatedBuilder(
      animation: window?.level ?? kAlwaysDismissedAnimation,
      child: child,
      builder: (c, page) {
        final progress = window?.level.value.clamp(0.0, 1.0) ?? 0;
        return Transform.translate(
          offset: Offset(0, -distance * progress),
          child: page,
        );
      },
    ),
  );
}
