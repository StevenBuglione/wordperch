import 'package:material_ui/material_ui.dart';

import '../access_scope.dart';
import '../adaptive.dart';
import '../tokens.dart';
import '../tones.dart';

enum FocusLook { fill, lift, own }

class Standing extends InheritedWidget {
  const Standing(this.focused, {required super.child, super.key});
  final bool focused;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<Standing>()?.focused ?? false;

  @override
  bool updateShouldNotify(Standing old) => old.focused != focused;
}

abstract final class CouchLook {
  static const lift = 1.08;
  static const change = Duration(milliseconds: 180);
  static const reach = 16.0;

  static const _fillShade = [
    BoxShadow(color: Color(0x66000000), blurRadius: 30, offset: Offset(0, 14)),
  ];

  static double growth(Size? size) => size == null || size.isEmpty
      ? 1
      : 1 + (reach / size.longestSide).clamp(0.0, .06);

  static BoxDecoration filled(double radius) => BoxDecoration(
    color: Tones.focused.canvas,
    borderRadius: BorderRadius.circular(radius),
    boxShadow: _fillShade,
  );
}

class LitInk extends StatelessWidget {
  const LitInk(this.lit, {required this.child, super.key});
  final bool lit;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final scope = context.dependOnInheritedWidgetOfExactType<ToneScope>();
    final tones = scope?.tones ?? Tones.dark;
    final ink = lit ? Tones.focused.ink : null;
    return ToneScope(
      lit ? Tones.focused : tones,
      around: lit ? tones : scope?.around,
      child: IconTheme.merge(
        data: IconThemeData(color: ink),
        child: DefaultTextStyle.merge(
          style: TextStyle(color: ink),
          child: child,
        ),
      ),
    );
  }
}

class FocusRing extends StatelessWidget {
  const FocusRing(this.radius, {this.beyond = EdgeInsets.zero, super.key});
  final double radius;
  final EdgeInsets beyond;

  static bool wanted(BuildContext context) =>
      AccessScope.of(context)?.boldRing == true ||
      Tones.of(context) == Tones.contrast ||
      MediaQuery.highContrastOf(context);

  static const _away = 9.0;

  @override
  Widget build(BuildContext context) => Positioned(
    left: -beyond.left - _away,
    top: -beyond.top - _away,
    right: -beyond.right - _away,
    bottom: -beyond.bottom - _away,
    child: IgnorePointer(
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(radius + _away),
          border: Border.all(color: Colors.white, width: 5),
        ),
      ),
    ),
  );
}

class Lifted extends StatelessWidget {
  const Lifted({
    required this.child,
    this.radius = UiCorner.small,
    this.focused,
    this.by = CouchLook.lift,
    super.key,
  });
  final Widget child;
  final double radius, by;
  final bool? focused;

  @override
  Widget build(BuildContext context) {
    final up = focused ?? Standing.of(context);
    final still = MediaQuery.disableAnimationsOf(context);
    return TweenAnimationBuilder<double>(
      tween: Tween(end: up ? 1 : 0),
      duration: still ? Duration.zero : CouchLook.change,
      curve: Curves.easeOutCubic,
      child: RepaintBoundary(child: child),
      builder: (context, amount, child) => Transform.scale(
        scale: 1 + (by - 1) * amount,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            Positioned.fill(child: _Shade(amount, radius)),
            child!,
            if (amount > 0) Positioned.fill(child: _Shine(amount, radius)),
            if (up && FocusRing.wanted(context)) FocusRing(radius),
          ],
        ),
      ),
    );
  }
}

class CoverStanding extends StatelessWidget {
  const CoverStanding({required this.radius, required this.child, super.key});
  final double radius;
  final Widget child;

  @override
  Widget build(BuildContext context) => televisionOf(context)
      ? Lifted(radius: radius, child: child)
      : RepaintBoundary(child: child);
}

class _Shade extends StatelessWidget {
  const _Shade(this.amount, this.radius);
  final double amount, radius;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(radius),
      boxShadow: [
        BoxShadow(
          color: Colors.black.withValues(alpha: .34 + .26 * amount),
          blurRadius: 14 + 30 * amount,
          offset: Offset(0, 6 + 20 * amount),
        ),
      ],
    ),
  );
}

class _Shine extends StatelessWidget {
  const _Shine(this.amount, this.radius);
  final double amount, radius;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(radius),
        gradient: RadialGradient(
          center: const Alignment(-.2, -1.25),
          radius: 1.25,
          colors: [
            Colors.white.withValues(alpha: .24 * amount),
            Colors.white.withValues(alpha: 0),
          ],
        ),
      ),
    ),
  );
}
