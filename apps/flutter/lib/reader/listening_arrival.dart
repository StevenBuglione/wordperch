import 'package:material_ui/material_ui.dart';

import 'player_motion.dart';
import 'player_pull.dart';

class ArrivingControls extends StatelessWidget {
  const ArrivingControls({
    required this.route,
    required this.phone,
    required this.distance,
    required this.buildControls,
    super.key,
  });

  final ReaderRoute<Object?> route;
  final bool phone;
  final double distance;
  final Widget Function(double lift) buildControls;

  @override
  Widget build(BuildContext context) {
    final width = MediaQuery.sizeOf(context).width;
    return AnimatedBuilder(
      animation: route.animation!,
      child: buildControls(1),
      builder: (_, child) {
        final time = route.animation!.value;
        final opening = route.openingDock;
        final opacity = opening
            ? DockOpening.controls(time)
            : phone
            ? 1 -
                  (1 - route.carried) *
                      const Interval(
                        .07,
                        .29,
                        curve: Curves.easeOut,
                      ).transform(route.expansionInset)
            : 1.0;
        final scale = opening
            ? DockOpening.sheetWidth(time, route.dockBounds!.width, width)
            : 1.0;
        return Transform.translate(
          offset: Offset(0, route.controlOffset(distance, phone: phone)),
          child: Transform.scale(
            scale: scale,
            alignment: Alignment.topCenter,
            child: Opacity(
              opacity: opacity,
              child: opening
                  ? buildControls(DockOpening.jacket.transform(time))
                  : child,
            ),
          ),
        );
      },
    );
  }
}

class ArrivingGrip extends StatelessWidget {
  const ArrivingGrip({required this.route, required this.child, super.key});
  final ModalRoute<Object?>? route;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final active = route;
    if (active is! ReaderRoute<Object?> || !active.timedDock) return child;
    return AnimatedBuilder(
      animation: active.animation!,
      child: child,
      builder: (_, mark) => Opacity(
        opacity: active.openingDock
            ? DockOpening.grip(active.animation!.value)
            : 1,
        child: mark,
      ),
    );
  }
}
