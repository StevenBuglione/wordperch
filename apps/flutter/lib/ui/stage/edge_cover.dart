import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'edge_painter.dart';
import 'look.dart';

class EdgeCover extends StatelessWidget {
  const EdgeCover(this.cover, this.arrival, this.start, this.wide, {super.key});
  final ImageProvider cover;
  final double arrival, wide;
  final Rect start;

  static double tilt(double arrival) =>
      const Interval(.06, .58, curve: Curves.easeInOutCubic).transform(arrival);
  static double fan(double arrival) =>
      const Interval(.3, 1, curve: StageLook.settle).transform(arrival);

  @override
  Widget build(BuildContext context) {
    final turned = tilt(arrival), risen = fan(arrival);
    if (turned >= 1) return const SizedBox.shrink();
    final end = Rect.fromLTWH(
      StageLook.margin + EdgeGeometry.inset - 4,
      EdgeGeometry.board - wide / start.width * start.height,
      wide,
      wide / start.width * start.height,
    );
    final at = Rect.lerp(start, end, risen)!;
    return Positioned.fromRect(
      rect: at,
      child: IgnorePointer(
        child: Opacity(
          opacity: (arrival * 7).clamp(0, 1),
          child: Transform(
            alignment: Alignment.bottomCenter,
            transform: Matrix4.identity()
              ..setEntry(3, 2, .0011)
              ..rotateX(-turned * math.pi / 2),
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
