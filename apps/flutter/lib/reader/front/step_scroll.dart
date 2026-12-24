import 'package:flutter/widgets.dart';

class StepPhysics extends ScrollPhysics {
  const StepPhysics(this.step, {super.parent});
  final double step;

  @override
  StepPhysics applyTo(ScrollPhysics? ancestor) =>
      StepPhysics(step, parent: buildParent(ancestor));

  @override
  Simulation? createBallisticSimulation(
    ScrollMetrics position,
    double velocity,
  ) {
    if (position.outOfRange || step <= 0) {
      return super.createBallisticSimulation(position, velocity);
    }
    final speed = toleranceFor(position).velocity;
    final lean = velocity > speed
        ? .5
        : velocity < -speed
        ? -.5
        : 0.0;
    final target = ((position.pixels / step + lean).roundToDouble() * step)
        .clamp(position.minScrollExtent, position.maxScrollExtent);
    if ((target - position.pixels).abs() < toleranceFor(position).distance) {
      return null;
    }
    return ScrollSpringSimulation(
      spring,
      position.pixels,
      target,
      velocity,
      tolerance: toleranceFor(position),
    );
  }

  @override
  bool get allowImplicitScrolling => false;
}
