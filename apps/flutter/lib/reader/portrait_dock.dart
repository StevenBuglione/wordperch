import 'package:flutter/widgets.dart';

import '../ui/scroll_edge.dart';

abstract final class PortraitDock {
  static const tabs = 62.0;
  static const gap = 8.0;
  static const height = 48.0;
  static const lift = tabs + gap;
  static const expanded = lift + height;
  static const inset = (tabs - height) / 2;
  static const duration = 330;

  static Widget aboveTabs(Widget tabs, Widget? player) => Column(
    verticalDirection: VerticalDirection.up,
    mainAxisSize: MainAxisSize.min,
    spacing: gap,
    children: [tabs, ?player],
  );

  static double edge(double width) => ((width - 360) / 10 + 16).clamp(16, 20);

  static double playerInset(double width) =>
      ((width - 168) / 2).clamp(height + inset + 4, height + inset + gap);
}

class DockContent extends StatelessWidget {
  const DockContent({required this.clearance, required this.child, super.key});

  final double clearance;
  final Widget child;

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    clipBehavior: Clip.none,
    children: [
      child,
      if (clearance > 0)
        Positioned(
          left: 0,
          right: 0,
          bottom: 0,
          height: clearance + 24,
          child: const ScrollEdge(top: false),
        ),
    ],
  );
}
