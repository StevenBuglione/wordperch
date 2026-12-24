import 'dart:math' as math;
import 'dart:ui';

import '../glyphs.dart';
import '../opening.dart';
import '../pace.dart';
import '../shapes.dart';
import '../stage.dart';

class WordsTakeFlight extends Opening {
  const WordsTakeFlight();
  @override
  String get id => 'words';
  @override
  Entry get entry =>
      const Entry(birdFades: (2.12, 2.52), flash: 2.42, dip: 2.4);

  @override
  void lettersBehind(Stage stage, double t, double birdShown) =>
      _fly(stage, t, birdShown, front: false);
  @override
  void lettersInFront(Stage stage, double t, double birdShown) =>
      _fly(stage, t, birdShown, front: true);

  void _fly(Stage stage, double t, double birdShown, {required bool front}) {
    if (t < .4 || birdShown >= 1) return;
    for (final p in stage.cast.letters) {
      final life = t - p.born;
      if (life <= 0) continue;
      final angle = p.angle + p.speed * life, near = math.cos(angle);
      final home = inOut(seg(t, p.arrives - .85, p.arrives));
      if (front != (near >= 0 || home > .5)) continue;
      final up = out(within(life / 1.25));
      final wide = p.reach * mix(.18, 1, smooth(within(life / .8)));
      final perch = onStage(Offset(p.x, p.y));
      stage.glyphs.letter(
        p.letter,
        mix(perchX + math.sin(angle) * wide, perch.dx, home),
        mix(perchY - 14 - p.height * up - 26 * life, perch.dy, home),
        mix(p.size * (1 + .32 * near), 4.7, home),
        p.turn * (1 - home) * life,
        within(life * 5) * mix(.62 + .38 * near, 1, home) * (1 - birdShown),
        home > .72 ? GlyphFace.hot : GlyphFace.gold,
      );
    }
  }

  @override
  void last(Stage stage, double t) {
    for (final b in stage.cast.big) {
      final life = t - b.born;
      if (life < 0 || life > 1.7) continue;
      stage.glyphs.letter(
        b.letter,
        perchX + b.x * (1 + life * .5),
        perchY + 40 - b.speed * life,
        b.size,
        b.turn * life,
        .3 * math.sin(math.pi * life / 1.7),
        GlyphFace.soft,
      );
    }
  }
}
