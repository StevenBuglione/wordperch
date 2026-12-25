import 'package:material_ui/material_ui.dart';

import '../access_scope.dart';
import '../adaptive.dart';
import '../tokens.dart';
import '../tones.dart';
import 'rise.dart';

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
    this.tilt = 1,
    this.shine = true,
    this.edge = 0,
    super.key,
  });
  final Widget child;
  final bool shine;
  final double radius, by, tilt, edge;
  final bool? focused;

  @override
  Widget build(BuildContext context) {
    final up = focused ?? Standing.of(context);
    final face = RepaintBoundary(child: child);
    return Rise(
      up,
      by: by,
      tilt: tilt,
      face: (context, amount) => Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned.fill(child: _Shade(amount, radius)),
          face,
          if (shine && amount > 0)
            Positioned.fill(child: _Shine(amount, radius)),
          if (edge > 0 && amount > 0) _WhiteEdge(amount, radius, edge),
          if (up && FocusRing.wanted(context)) FocusRing(radius),
        ],
      ),
    );
  }
}

class CouchCard extends StatelessWidget {
  const CouchCard({
    required this.child,
    this.radius = UiCorner.sheet,
    this.tint,
    this.padding = const EdgeInsets.all(32),
    super.key,
  });
  final Widget child;
  final double radius;
  final Color? tint;
  final EdgeInsets padding;

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    final tones = Tones.of(context);
    final rest = tint ?? tones.ink.withValues(alpha: .1);
    return Lifted(
      radius: radius,
      by: 1.04,
      tilt: .5,
      child: AnimatedContainer(
        duration: MediaQuery.disableAnimationsOf(context)
            ? Duration.zero
            : CouchLook.change,
        padding: padding,
        decoration: BoxDecoration(
          color: up
              ? tint == null
                    ? tones.ink.withValues(alpha: .24)
                    : Color.lerp(tint, Colors.white, .14)
              : rest,
          borderRadius: BorderRadius.circular(radius),
          border: Border.all(
            width: 1.5,
            color: tones.ink.withValues(alpha: up ? .5 : .07),
          ),
        ),
        child: Standing(false, child: child),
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
      ? Lifted(
          radius: radius,
          by: 1.09,
          tilt: .6,
          shine: false,
          edge: 4,
          child: child,
        )
      : RepaintBoundary(child: child);
}

class _WhiteEdge extends StatelessWidget {
  const _WhiteEdge(this.amount, this.radius, this.wide);
  final double amount, radius, wide;

  @override
  Widget build(BuildContext context) => Positioned(
    left: -wide,
    top: -wide,
    right: -wide,
    bottom: -wide,
    child: IgnorePointer(
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(radius + wide),
          border: Border.all(
            color: Colors.white.withValues(alpha: amount),
            width: wide,
          ),
        ),
      ),
    ),
  );
}

class _Shade extends StatelessWidget {
  const _Shade(this.amount, this.radius);
  final double amount, radius;

  @override
  Widget build(BuildContext context) =>
      CustomPaint(painter: _ShadePainter(amount, radius));
}

class _ShadePainter extends CustomPainter {
  const _ShadePainter(this.amount, this.radius);
  final double amount, radius;

  @override
  void paint(Canvas canvas, Size size) {
    if (amount <= 0) return;
    final shape = RRect.fromRectAndRadius(
      Offset.zero & size,
      Radius.circular(radius),
    );
    canvas
      ..save()
      ..clipPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRect(shape.outerRect.inflate(140))
          ..addRRect(shape),
      )
      ..drawRRect(
        shape.shift(Offset(0, 6 + 26 * amount)),
        Paint()
          ..color = Colors.black.withValues(alpha: .62 * amount)
          ..maskFilter = MaskFilter.blur(BlurStyle.normal, 10 + 17 * amount),
      )
      ..restore();
  }

  @override
  bool shouldRepaint(_ShadePainter old) =>
      old.amount != amount || old.radius != radius;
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
          center: const Alignment(-.35, -1.2),
          radius: 1.2,
          colors: [
            Colors.white.withValues(alpha: .26 * amount),
            Colors.white.withValues(alpha: .05 * amount),
            Colors.white.withValues(alpha: 0),
          ],
          stops: const [0, .55, 1],
        ),
      ),
      child: CustomPaint(painter: _LitEdge(amount, radius)),
    ),
  );
}

class _LitEdge extends CustomPainter {
  const _LitEdge(this.amount, this.radius);
  final double amount, radius;

  @override
  void paint(Canvas canvas, Size size) {
    final box = (Offset.zero & size).deflate(1);
    canvas.drawRRect(
      RRect.fromRectAndRadius(box, Radius.circular(radius)),
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Colors.white.withValues(alpha: .72 * amount),
            Colors.white.withValues(alpha: .2 * amount),
            Colors.white.withValues(alpha: .34 * amount),
          ],
          stops: const [0, .4, 1],
        ).createShader(box),
    );
  }

  @override
  bool shouldRepaint(_LitEdge old) =>
      old.amount != amount || old.radius != radius;
}
