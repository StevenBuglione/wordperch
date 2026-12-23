import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'edge_painter.dart';
import 'look.dart';

class EdgeCover extends StatelessWidget {
  const EdgeCover(
    this.cover,
    this.arrival,
    this.start,
    this.geometry, {
    super.key,
  });
  final ImageProvider cover;
  final double arrival;
  final Rect start;
  final EdgeGeometry geometry;

  static double turn(double arrival) =>
      const Interval(.10, .50, curve: Curves.easeInOutCubic).transform(arrival);
  static double shown(double arrival) =>
      const Interval(.34, .48).transform(arrival);
  static double spread(double arrival) =>
      const Interval(.44, 1, curve: Cubic(.3, .1, .06, 1)).transform(arrival);

  @override
  Widget build(BuildContext context) {
    final turned = turn(arrival);
    if (turned >= 1) return const SizedBox.shrink();
    final tall = geometry.radius * 1.07;
    final end = Rect.fromLTWH(
      geometry.root.dx - tall * start.width / start.height / 2,
      geometry.root.dy - tall,
      tall * start.width / start.height,
      tall,
    );
    return Positioned.fromRect(
      rect: Rect.lerp(start, end, StageLook.settle.transform(turned))!,
      child: IgnorePointer(
        child: Opacity(
          opacity:
              (arrival * 9).clamp(0.0, 1.0) *
              (1 - const Interval(.86, 1).transform(turned)),
          child: Transform(
            alignment: Alignment.center,
            transform: Matrix4.identity()
              ..setEntry(3, 2, .0012)
              ..rotateY(turned * math.pi / 2),
            child: ClipRRect(
              borderRadius: const BorderRadius.horizontal(
                left: Radius.circular(4),
                right: Radius.circular(8),
              ),
              child: Image(
                image: cover,
                fit: BoxFit.cover,
                gaplessPlayback: true,
                excludeFromSemantics: true,
              ),
            ),
          ),
        ),
      ),
    );
  }
}
