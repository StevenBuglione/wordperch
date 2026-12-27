import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/hand_speed.dart';

class BarLift extends StatefulWidget {
  const BarLift({required this.expand, required this.child, super.key});
  final VoidCallback expand;
  final Widget child;
  @override
  State<BarLift> createState() => _BarLiftState();
}

class _BarLiftState extends State<BarLift> {
  double travel = 0;
  bool dragging = false;

  void settle([DragEndDetails? end]) {
    if (!dragging) return;
    final velocity = end?.primaryVelocity ?? 0;
    final open =
        end != null && (velocity < -260 || (velocity < 120 && travel >= 58));
    setState(() {
      dragging = false;
      travel = 0;
    });
    if (open) widget.expand();
  }

  @override
  Widget build(BuildContext context) => HandDetector(
    excludeFromSemantics: true,
    onVerticalDragStart: (_) => setState(() => dragging = true),
    onVerticalDragUpdate: (event) => setState(() {
      travel = (travel - event.delta.dy).clamp(0.0, 240.0);
    }),
    onVerticalDragEnd: settle,
    onVerticalDragCancel: settle,
    child: Listener(
      onPointerCancel: (_) => settle(),
      child: TweenAnimationBuilder<double>(
        duration: dragging ? Duration.zero : motion(context, 240),
        curve: Curves.easeOutCubic,
        tween: Tween(end: MediaQuery.disableAnimationsOf(context) ? 0 : travel),
        builder: (_, amount, child) => Transform.translate(
          offset: Offset(0, -amount / (1 + amount / 85)),
          child: Transform.scale(scale: 1 + amount / 4900, child: child),
        ),
        child: widget.child,
      ),
    ),
  );
}
