import 'dart:math' as math;

import '../glyphs.dart';
import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

typedef _Flight = ({double x, double y, double turn, double size});

class ComingHome extends Opening {
  const ComingHome();
  @override
  String get id => 'land';
  @override
  Entry get entry => const Entry(flash: 2.2, dip: 2.1, dipDepth: .085);

  static _Flight _flight(double t) {
    final u = seg(t, .3, 2.1);
    final e = 1 - math.pow(1 - u, 1.55).toDouble(), m = 1 - e;
    return (
      x: m * m * m * -300 + 3 * m * m * e * -190 + 3 * m * e * e * 40,
      y: m * m * m * 10 + 3 * m * m * e * -330 + 3 * m * e * e * -230,
      turn:
          mix(-.5, .12, smooth(seg(u, .05, .6))) -
          .3 * math.sin(math.pi * seg(u, .72, 1)),
      size: mix(.62, 1, smooth(e)),
    );
  }

  @override
  Pose? pose(double t) {
    if (t >= 2.62) return null;
    final f = _flight(t);
    return Pose(
      shown: seg(t, .3, .42),
      x: f.x / logoScale,
      y: f.y / logoScale,
      turn: f.turn,
      wide: f.size,
      tall: f.size,
      wings: 1 - smooth(seg(t, 2.12, 2.55)),
      beat: t < 1.2 || t > 1.62 ? math.cos(t * 30) : .75,
    );
  }

  @override
  void beforeBird(Stage stage, double t) {
    for (var i = 0; i < 30; i++) {
      final born = .42 + i * .055, life = t - born;
      if (life < 0 || life > 1.15) continue;
      final f = _flight(born);
      stage.glyphs.letter(
        Glyphs.at(i * 2),
        perchX +
            f.x -
            40 * f.size +
            math.sin(i * 3.1) * 26 +
            math.sin(life * 4 + i) * 8,
        perchY +
            f.y -
            86 * f.size +
            math.cos(i * 5) * 22 +
            70 * life * life +
            24 * life,
        8 + 4 * math.sin(i * 2),
        i + life * 2,
        .9 * math.sin(math.pi * math.pow(life / 1.15, .6)),
      );
    }
    stage.glyphs.flush(stage.canvas);
  }

  @override
  void afterBird(Stage stage, double t) => stage.puff(t, 2.1, 26);
}
