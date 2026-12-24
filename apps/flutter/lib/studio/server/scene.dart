import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../reader/perch/openings/coming_home.dart';
import '../../reader/perch/pace.dart';
import '../../reader/perch/palette.dart';
import '../../reader/perch/shapes.dart';
import '../../reader/perch/stage.dart';
import 'bird.dart';
import 'director.dart';
import 'facts.dart';
import 'sky.dart';

@immutable
class SceneFit {
  const SceneFit({
    required this.above,
    required this.book,
    required this.tall,
    required this.size,
  });
  final double above, book, tall, size;

  static const page = SceneFit(above: 320, book: 318, tall: 500, size: .88);
  static const card = SceneFit(above: 0, book: 152, tall: 214, size: .62);

  static double unit(double width) => width / frameWidth;

  Rect birdAt(double width) {
    final scale = unit(width) * size;
    return Rect.fromLTRB(
      width / 2 - 100 * scale,
      book - 200 * scale,
      width / 2 + 170 * scale,
      book + 6,
    );
  }

  Rect letterAt(double width) {
    final scale = unit(width) * size * logoScale;
    final beak = Offset(
      width / 2 + (757 - 516) * scale,
      book + (320 - 774) * scale,
    );
    return Rect.fromLTWH(
      beak.dx - 42 * scale,
      beak.dy + 4 * scale,
      176 * scale,
      118 * scale,
    );
  }
}

class HomeScene extends StatefulWidget {
  const HomeScene(
    this.director,
    this.facts, {
    required this.palette,
    required this.sky,
    this.fit = SceneFit.page,
    this.ground,
    super.key,
  });
  final HomeDirector director;
  final HomeFacts facts;
  final PerchPalette palette;
  final HomeSky sky;
  final SceneFit fit;
  final Color? ground;

  @override
  State<HomeScene> createState() => _HomeSceneState();
}

class _HomeSceneState extends State<HomeScene> {
  Stage? _stage;

  Stage _set(PerchPalette palette) {
    if (_stage case final ready? when ready.palette == palette) return ready;
    _stage?.dispose();
    return _stage = Stage(palette);
  }

  @override
  void dispose() {
    _stage?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(
      painter: _ScenePainter(
        widget.director,
        widget.facts,
        _set(widget.palette),
        widget.sky,
        widget.fit,
        widget.ground ?? widget.palette.ground,
      ),
    ),
  );
}

class _ScenePainter extends CustomPainter {
  _ScenePainter(
    this.director,
    this.facts,
    this.stage,
    this.sky,
    this.fit,
    this.ground,
  ) : super(repaint: director);
  final HomeDirector director;
  final HomeFacts facts;
  final Stage stage;
  final HomeSky sky;
  final SceneFit fit;
  final Color ground;

  @override
  void paint(Canvas canvas, Size size) {
    final t = director.seconds;
    final day = director.arrives ? smooth(seg(t, 0, 1.4)) : 1.0;
    final unit = SceneFit.unit(size.width);
    canvas
      ..drawRect(
        Rect.fromLTWH(0, 0, size.width, fit.above + 1),
        Paint()..color = Color.lerp(ground, sky.top, day)!,
      )
      ..save()
      ..translate(0, fit.above);
    sky.paintAir(
      canvas,
      Rect.fromLTWH(0, 0, size.width, fit.tall),
      ground,
      day,
    );
    canvas.scale(unit);
    stage
      ..canvas = canvas
      ..bookTurn = 0
      ..bookLift = 0;
    sky.paintLights(stage, director.drift, day);
    canvas
      ..translate(perchX, fit.book / unit)
      ..scale(fit.size)
      ..translate(-perchX, -perchY);
    _light(t);
    _book(t);
    _bird(t);
    canvas.restore();
  }

  void _light(double t) {
    final palette = stage.palette, warm = sky.warmth;
    final lit = director.arrives ? smooth(seg(t, .2, 1.3)) : 1.0;
    final landing = director.landing;
    final flash = landing < 0 ? 0.0 : math.exp(-landing * 4) * .3;
    stage
      ..glow(
        perchX,
        perchY - 60,
        330,
        330,
        palette.glow,
        (palette.glowShare * warm + flash * .4) * lit,
      )
      ..glow(
        perchX,
        perchY - 6,
        190,
        88,
        palette.heart,
        (.5 * mix(.7, 1, sky.stars) + flash) * lit,
      )
      ..rays(
        .05 * math.sin(director.drift * .42),
        520,
        palette.rayShare * .5 * lit * warm,
      );
    if (facts.books == 0) return;
    final sleepy = facts.late ? .45 : 1.0;
    final shown = smooth(seg(t, director.arrives ? 2.1 : .2, 3.2)) * sleepy;
    final drift = director.drift + 79.8;
    for (final m in stage.cast.motes) {
      final p = (drift / m.period + m.offset) % 1;
      final at = Offset(
        perchX + m.x * mix(.8, 1.05, p) + math.sin(drift * .7 + m.sway) * 7,
        perchY - 48 - m.height * .68 * p,
      );
      stage.glyphs.letter(
        m.letter,
        at.dx,
        at.dy,
        m.size * mix(1, .72, p),
        math.sin(drift * .4 + m.sway) * .4,
        shown *
            _besideSun(at) *
            palette.moteShare *
            math.sin(math.pi * math.pow(p, .55)) *
            mix(1, .5, p),
      );
    }
    stage.glyphs.flush(stage.canvas, palette.glowing);
  }

  double _besideSun(Offset letter) {
    final sun = sky.sun ?? sky.moon;
    if (sun == null) return 1;
    final seen = Offset(
      perchX + (letter.dx - perchX) * fit.size,
      fit.book + (letter.dy - perchY) * fit.size,
    );
    return seg((seen - sun).distance, 24, 40);
  }

  void _book(double t) {
    final open = director.arrives ? t - .1 : 9.0;
    final landing = director.landing;
    final dip = landing <= 0
        ? 0.0
        : math.exp(-landing * 5) * math.sin(landing * 15) * .085;
    final angle = (1 - spring(open * 1.15, 6.2, 4.6)) * 1.34 + dip;
    final size = mix(.62, 1, out(seg(open, 0, .8)));
    final seen = smooth(seg(open, 0, .25));
    stage
      ..page(leftPage, angle, size, seen)
      ..page(rightPage, -angle, size, seen);
  }

  void _bird(double t) {
    const home = ComingHome();
    if (director.arrives && t < 3.4) home.beforeBird(stage, t);
    stage.paintBird(director.look(asleep: facts.late));
    if (director.landing case final since when since > 0 && since < 1.3) {
      stage
        ..puff(since, 0, 26)
        ..glyphs.flush(stage.canvas);
    }
  }

  @override
  bool shouldRepaint(_ScenePainter old) =>
      old.director != director ||
      old.stage != stage ||
      old.facts != facts ||
      old.fit != fit ||
      old.ground != ground ||
      old.sky != sky;
}
