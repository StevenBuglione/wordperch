import 'dart:math' as math;
import 'dart:ui';

import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

class Murmuration extends Opening {
  const Murmuration();
  @override
  String get id => 'flock';
  @override
  Entry get entry =>
      const Entry(birdFades: (2.18, 2.58), flash: 2.5, dip: 2.45);

  @override
  void beforeBird(Stage stage, double t) {
    if (t < .12) return;
    final leaving = 1 - smooth(seg(t, 2.2, 2.55));
    for (final p in stage.cast.letters) {
      final own = t - p.share * .4;
      final angle = p.angle + own * 2.3 + p.spread * .6;
      final along = seg(own, .05, 1.35);
      final x =
          mix(frameWidth + 150, perchX, out(along)) +
          math.sin(own * 2.4) * 46 * (1 - seg(t, 1.3, 2));
      final y =
          mix(40, perchY - 150, smooth(along)) - math.sin(along * math.pi) * 40;
      final far = .35 + .65 * math.sqrt(p.spread);
      final wide = 118 * far * (1 + .3 * math.sin(2.6 * own + p.share * 3));
      final tall = 50 * far * (1 + .4 * math.cos(2.1 * own));
      final tilt = .7 * math.sin(own * 1.7);
      final c = math.cos(angle), s = math.sin(angle);
      final lands = p.arrives + .12;
      final home = inOut(seg(t, lands - .8, lands));
      final near = .6 + .4 * s;
      final perch = onStage(Offset(p.x, p.y));
      stage.glyphs.gull(
        (t * 13 + p.spread * 4).floor(),
        mix(
          x + c * wide * math.cos(tilt) - s * tall * math.sin(tilt),
          perch.dx,
          home,
        ),
        mix(
          y + c * wide * math.sin(tilt) + s * tall * math.cos(tilt),
          perch.dy,
          home,
        ),
        mix(4.6 + near * 4.6, 3.4, home),
        s * .5 * (1 - home),
        mix(.45 + .55 * near, 1, home) * leaving,
      );
    }
    stage.glyphs.flush(stage.canvas);
  }
}
