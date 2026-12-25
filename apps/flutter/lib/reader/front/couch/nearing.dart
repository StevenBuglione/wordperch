import 'package:flutter/widgets.dart';

class Nearing extends ChangeNotifier {
  double _value = 0, past = 0;

  void set(double value, double beyond) {
    final next = value.clamp(0.0, 1.0), far = beyond < 0 ? 0.0 : beyond;
    if (next == _value && far == past) return;
    _value = next;
    past = far;
    notifyListeners();
  }

  double get coming => const Interval(.35, 1).transform(_value);
  double get leaving => 1 - const Interval(.25, .8).transform(_value);
}

class NearFade extends StatelessWidget {
  const NearFade(
    this.near, {
    required this.child,
    this.leaves = false,
    this.passes = false,
    super.key,
  });
  final Nearing near;
  final Widget child;
  final bool leaves, passes;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: near,
    builder: (_, child) => Transform.translate(
      offset: Offset(0, passes ? -near.past : 0),
      child: Opacity(
        opacity: leaves ? near.leaving : near.coming,
        alwaysIncludeSemantics: true,
        child: child,
      ),
    ),
    child: RepaintBoundary(child: child),
  );
}
