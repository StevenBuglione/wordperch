import 'package:flutter/widgets.dart';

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
  Widget build(BuildContext context) => ShaderMask(
    blendMode: BlendMode.dstIn,
    shaderCallback: (bounds) {
      final top = clearance > 0
          ? bounds.bottom - clearance - 26
          : bounds.bottom;
      return const LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [
          Color(0xffffffff),
          Color(0xbdffffff),
          Color(0x17ffffff),
          Color(0x00ffffff),
        ],
        stops: [0, .32, .74, 1],
      ).createShader(Rect.fromLTWH(bounds.left, top, bounds.width, 38));
    },
    child: child,
  );
}
