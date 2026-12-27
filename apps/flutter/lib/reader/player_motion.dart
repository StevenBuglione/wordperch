import 'package:material_ui/material_ui.dart';

import 'portrait_dock.dart';

abstract final class DockOpening {
  static const duration = Duration(milliseconds: 422);
  static const jacket = Cubic(.2, .78, .2, 1);
  static const sheet = Interval(0, 390 / 422, curve: jacket);
  static const _controls = Interval(0, 395 / 422, curve: jacket);
  static const _grip = Interval(0, 405 / 422, curve: jacket);

  static Rect lift(Rect start, Size screen, double travel) {
    final amount = travel.clamp(0.0, start.top);
    final spread = Curves.easeOutCubic.transform((amount / 300).clamp(0, 1));
    return Rect.fromLTRB(
      start.left * (1 - spread),
      start.top - amount,
      start.right + (screen.width - start.right) * spread,
      start.bottom + (screen.height - start.bottom) * spread,
    );
  }

  static double ground(double height) => Curves.easeOut.transform(
    ((height - PortraitDock.height) / 80).clamp(0, 1),
  );

  static double sheetWidth(double time, double start, double viewport) {
    final scale = (start / viewport).clamp(0.0, 1.0);
    return scale + (1 - scale) * sheet.transform(time);
  }

  static double controls(double time) =>
      const Interval(.22, 1).transform(_controls.transform(time));

  static double grip(double time) =>
      const Interval(.65, 1).transform(_grip.transform(time));
}

class PlayerMotion extends Curve {
  const PlayerMotion(this._release);
  final double Function() _release;
  static const opening = Cubic(.15, .86, .23, 1);
  static const closing = Cubic(.15, .82, .32, 1);

  @override
  double transformInternal(double t) {
    final elapsed = (1 - t / (1 - _release())).clamp(0.0, 1.0);
    return 1 - closing.transform(elapsed);
  }

  Duration get dismissal =>
      Duration(milliseconds: (320 / (1 - _release())).round());

  Widget jacket(
    BuildContext context,
    Animation<double> animation,
    HeroFlightDirection direction,
    BuildContext source,
    BuildContext destination,
  ) {
    final returning = direction == HeroFlightDirection.pop;
    final from = returning
        ? _release() * MediaQuery.sizeOf(context).height
        : 0.0;
    final full = (returning ? source : destination).widget as Hero;
    return AnimatedBuilder(
      animation: animation,
      child: FittedBox(fit: BoxFit.fill, child: full.child),
      builder: (_, child) => Transform.translate(
        offset: Offset(0, from * animation.value),
        child: child,
      ),
    );
  }
}

class PlayerBounds extends CustomClipper<RRect> {
  const PlayerBounds(this.rect, this.radius);
  final Rect rect;
  final double radius;
  @override
  RRect getClip(Size size) =>
      RRect.fromRectAndRadius(rect, Radius.circular(radius));
  @override
  bool shouldReclip(PlayerBounds old) =>
      rect != old.rect || radius != old.radius;
}
