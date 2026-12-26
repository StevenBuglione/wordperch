import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../perch/openings/coming_home.dart';
import '../perch/pace.dart';
import '../perch/palette.dart';
import '../perch/shapes.dart';
import '../perch/stage.dart';
import 'bird.dart';
import 'director.dart';
import 'moment.dart';
import 'sky.dart';

abstract final class SceneMeasure {
  static const book = 152.0, tall = 214.0, bird = .62;

  static double unit(double width, {bool framed = false}) =>
      math.min(width / frameWidth, framed ? 1.1 : double.infinity);

  static Rect birdAt(double width, {bool framed = false}) {
    final scale = unit(width, framed: framed) * bird;
    return Rect.fromLTRB(
      width / 2 - 100 * scale,
      book - 200 * scale,
      width / 2 + 170 * scale,
      book + 6,
    );
  }
}

class HomeScene extends StatefulWidget {
  const HomeScene(
    this.director,
    this.moment, {
    required this.palette,
    required this.ground,
    this.framed = false,
    super.key,
  });
  final HomeDirector director;
  final HomeMoment moment;
  final PerchPalette palette;
  final Color ground;
  final bool framed;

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
        widget.moment,
        _set(widget.palette),
        HomeSky(widget.moment.now, dark: widget.palette.dark),
        widget.ground,
        widget.framed,
      ),
    ),
  );
}

class _ScenePainter extends CustomPainter {
  _ScenePainter(
    this.director,
    this.moment,
    this.stage,
    this.sky,
    this.ground,
    this.framed,
  ) : super(repaint: director);
  final HomeDirector director;
  final HomeMoment moment;
  final Stage stage;
  final HomeSky sky;
  final Color ground;
  final bool framed;

  @override
  void paint(Canvas canvas, Size size) {
    final t = director.seconds;
    final day = director.arrives ? smooth(seg(t, 0, 1.4)) : 1.0;
    final unit = SceneMeasure.unit(size.width, framed: framed);
    final beyond = math.max(0.0, (size.width / unit - frameWidth) / 2);
    canvas.save();
    sky.paintAir(
      canvas,
      Rect.fromLTWH(0, 0, size.width, SceneMeasure.tall),
      ground,
      day,
    );
    canvas.scale(unit);
    if (beyond > 0) canvas.translate(beyond, 0);
    stage
      ..canvas = canvas
      ..bookTurn = 0
      ..bookLift = 0;
    sky.paintLights(stage, director.drift, day, beyond: beyond);
    canvas
      ..translate(perchX, SceneMeasure.book / unit)
      ..scale(SceneMeasure.bird)
      ..translate(-perchX, -perchY);
    _light(t);
    _book(t);
    _bird(t);
    canvas.restore();
  }

  void _light(double t) {
    final palette = stage.palette, warm = sky.warmth;
    final lit =
        (director.arrives ? smooth(seg(t, .2, 1.3)) : 1.0) *
        (moment.state == HomeState.unreachable ? .2 : 1);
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
    if (!moment.lit) return;
    final sleepy = moment.asleep ? .45 : 1.0;
    final shown = smooth(seg(t, director.arrives ? 2.1 : .2, 3.2)) * sleepy;
    final drift = director.rising + 79.8;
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
    final seen = Offset(
      perchX + (letter.dx - perchX) * SceneMeasure.bird,
      SceneMeasure.book + (letter.dy - perchY) * SceneMeasure.bird,
    );
    return [
      for (final light in [?sky.sun, ?sky.moon])
        seg((seen - light).distance, 24, 40),
    ].fold(1, math.min);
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
    stage.paintBird(director.look(asleep: moment.asleep));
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
      old.moment != moment ||
      old.framed != framed ||
      old.ground != ground ||
      old.sky != sky;
}
