import 'package:flutter/widgets.dart';

import 'glass_surface.dart';

double _shown(BuildContext context) =>
    context.dependOnInheritedWidgetOfExactType<GlassFade>()?.amount ?? 1;

class FadedGlass extends StatelessWidget {
  const FadedGlass(
    this.shown, {
    required this.child,
    this.heardWhenGone = false,
    super.key,
  });
  final double shown;
  final bool heardWhenGone;
  final Widget child;

  static Widget over(
    Animation<double> shown,
    Widget child, {
    bool heardWhenGone = false,
  }) => AnimatedBuilder(
    animation: shown,
    child: child,
    builder: (_, child) =>
        FadedGlass(shown.value, heardWhenGone: heardWhenGone, child: child!),
  );

  static Widget between(Widget child, Animation<double> shown) =>
      over(shown, child);

  static Widget towards(
    double shown, {
    required Duration duration,
    required Widget child,
    Curve curve = Curves.linear,
  }) => TweenAnimationBuilder<double>(
    tween: Tween(end: shown),
    duration: duration,
    curve: curve,
    child: child,
    builder: (_, shown, child) => FadedGlass(shown, child: child!),
  );

  @override
  Widget build(BuildContext context) {
    final amount = _shown(context) * shown.clamp(0.0, 1.0);
    return Opacity(
      opacity: amount == 0 ? 0 : 1,
      alwaysIncludeSemantics: heardWhenGone,
      child: GlassFade(amount == 0 ? 1 : amount, child: child),
    );
  }
}

class BesideGlass extends StatelessWidget {
  const BesideGlass(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => Opacity(
    opacity: _shown(context),
    child: GlassFade(1, child: child),
  );
}
