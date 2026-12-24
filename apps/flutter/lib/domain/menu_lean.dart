import 'dart:ui';

class MenuLean {
  const MenuLean(this.drift, this.tall);
  final Offset drift;
  final double tall;

  static const none = MenuLean(Offset.zero, 0);
  static const within = 1.1, follow = .033;
  static const eases = .005, give = .000165;

  static MenuLean towards(Offset finger, Rect menu) {
    final from = finger - menu.center;
    final inner = Offset(
      (from.dx / (menu.width / 2)).clamp(-1.0, 1.0),
      (from.dy / (menu.height / 2)).clamp(-1.0, 1.0),
    );
    final over = Offset(
      from.dx - inner.dx * menu.width / 2,
      from.dy - inner.dy * menu.height / 2,
    );
    final far = over.distance;
    final way = far == 0 ? Offset.zero : over / far;
    return MenuLean(
      inner * within + over * follow,
      (inner.dy * inner.dy - inner.dx * inner.dx) * eases +
          (way.dy * way.dy - way.dx * way.dx) * far * give,
    );
  }

  Rect place(Rect menu, Offset held) {
    final wide = menu.width * (1 - tall), high = menu.height * (1 + tall);
    return Rect.fromCenter(
      center:
          menu.center +
          drift +
          Offset(
            held.dx * (menu.width - wide) / 2,
            held.dy * (menu.height - high) / 2,
          ),
      width: wide,
      height: high,
    );
  }
}
