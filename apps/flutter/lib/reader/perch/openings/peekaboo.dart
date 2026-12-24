import 'dart:math' as math;

import '../opening.dart';
import '../pace.dart';
import '../stage.dart';

class Peekaboo extends Opening {
  const Peekaboo();
  @override
  String get id => 'peek';
  @override
  Entry get entry => const Entry(
    flash: 2.52,
    dip: 2.5,
    dipDepth: .085,
    bookOpens: .95,
    pagesFlutter: false,
  );

  @override
  void moveBook(Stage stage, double t) {
    if (t >= 1) return;
    final knock = seg(t, .28, .52), shake = seg(t, .62, .92);
    stage
      ..bookTurn =
          .09 * math.sin(knock * math.pi * 4) * math.sin(math.pi * knock) +
          .15 * math.sin(shake * math.pi * 6) * math.sin(math.pi * shake)
      ..bookLift = -46 * math.sin(math.pi * shake);
  }

  @override
  Pose? pose(double t) {
    if (t >= 2.6) return null;
    if (t < 1.02) return const Pose(shown: 0);
    final up = spring(t - 1.05, 9, 6), jump = seg(t, 2.02, 2.5);
    final look = smooth(seg(t, 1.38, 1.5)) - smooth(seg(t, 1.72, 1.84));
    final duck = math.sin(math.pi * seg(t, 1.88, 2.06));
    return Pose(
      y:
          mix(mix(520, 265, up) + duck * 60, 0, inOut(jump)) -
          math.sin(math.pi * jump) * 170,
      wide: math.cos(look * math.pi),
      tall: 1 + .1 * math.sin(math.pi * seg(t, 2.02, 2.24)),
      turn: .1 * math.sin(t * 9) * (1 - jump) * up * .5,
      behindBook: jump < .55,
    );
  }

  @override
  double blink(double t) => t < 2.6 ? within(t - 1.2, 0, 9) : t % 5.3;

  @override
  void afterBird(Stage stage, double t) => stage.puff(t, 1.02, 22);
}
