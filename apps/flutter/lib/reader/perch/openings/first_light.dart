import 'dart:ui';

import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

class FirstLight extends Opening {
  const FirstLight();
  @override
  String get id => 'light';
  @override
  Entry get entry => const Entry(birdFades: (2, 2.5), flash: 2.3);
  @override
  double rays(double t) => mix(.3, 1, smooth(seg(t, 2.4, openingEnd)));

  @override
  void behindBook(Stage stage, double t) {
    final leaving = smooth(seg(t, 1.95, 2.75));
    if (t < .25 || leaving >= 1) return;
    final canvas = stage.canvas, palette = stage.palette;
    final middle = Offset(516, mix(1040, 512, out(seg(t, .3, 1.75))));
    final radius = 302 * mix(1, 1.2, leaving);
    final disc = Path()
      ..addOval(Rect.fromCircle(center: middle, radius: radius));
    final shade = 1 - smooth(seg(t, 2.15, 2.5));
    stage.onLogo(() {
      canvas
        ..clipPath(aboveBook)
        ..drawPath(
          disc,
          Paint()
            ..color = Color.fromRGBO(
              0,
              0,
              0,
              (1 - leaving) * (1 - leaving) * seg(t, .25, .5),
            )
            ..shader = Gradient.radial(
              middle,
              radius,
              palette.sun,
              const [0, .55, 1],
              TileMode.clamp,
              null,
              middle - const Offset(0, 70),
              20,
            ),
        );
      if (shade <= 0) return;
      canvas
        ..clipPath(disc)
        ..drawPath(
          birdShape,
          Paint()..color = palette.shade.withValues(alpha: shade),
        );
    });
  }
}
