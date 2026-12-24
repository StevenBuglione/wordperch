import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/painting.dart';

import 'director.dart';
import 'glyphs.dart';
import 'opening.dart';
import 'pace.dart';
import 'shapes.dart';
import 'stage.dart';

@immutable
class PerchMoment {
  const PerchMoment({
    required this.opening,
    required this.clock,
    this.turn = 0,
    this.lean = 0,
    this.wrongAt = -9,
    this.sparks = const [],
    this.still = false,
  });

  PerchMoment.of(PerchDirector director)
    : this(
        opening: director.opening,
        clock: director.clock,
        turn: director.turn,
        lean: director.lean,
        wrongAt: director.wrongAt,
        sparks: director.sparks,
        still: director.still,
      );

  final Opening opening;
  final double clock, turn, lean, wrongAt;
  final List<Spark> sparks;
  final bool still;
}

extension PerchScene on Stage {
  void paintMoment(Canvas canvas, PerchMoment m) {
    this.canvas = canvas;
    final t = m.clock, opening = m.opening, entry = opening.entry;
    final playing = t < openingEnd;
    bookTurn = bookLift = 0;
    if (playing) opening.moveBook(this, t);
    final flash = playing ? _flash(t, entry.flash) : 0.0;
    _light(t, entry, playing ? opening : null, flash);

    final pose = playing ? opening.pose(t) : null;
    final fades = entry.birdFades;
    final shown = !playing
        ? 1.0
        : pose?.shown ??
              (fades == null ? 1.0 : smooth(seg(t, fades.$1, fades.$2)));
    if (playing) opening.lettersBehind(this, t, shown);
    glyphs.flush(canvas, palette.glowing);
    if (playing) opening.behindBook(this, t);

    final dip = playing ? _dip(t, entry) : 0.0;
    void book() => _book(t, entry, dip, playing: playing);
    if (playing && entry.pagesFlutter) _flutter(t);
    book();
    if (playing) opening.beforeBird(this, t);
    bookTurn = bookLift = 0;
    if (shown > 0) {
      _bird(m, pose, shown, dip, playing ? opening.blink(t) : t % 5.3);
      if (pose?.behindBook ?? false) book();
    }
    if (playing) {
      opening.afterBird(this, t);
      glyphs.flush(canvas);
      opening.lettersInFront(this, t, shown);
      glyphs.flush(canvas, palette.glowing);
    }
    if (flash > .02) {
      glow(
        perchX + 8,
        perchY - 105,
        175,
        170,
        palette.flash,
        flash * palette.flashShare,
        palette.glowing,
      );
    }
    if (playing) opening.last(this, t);
    _sparks(m);
    glyphs.flush(canvas);
  }

  void paintStill(Canvas canvas, {bool bird = true}) {
    this.canvas = canvas;
    bookTurn = bookLift = 0;
    glow(perchX, perchY - 60, 520, 470, palette.glow, palette.glowShare);
    if (!bird) return;
    glow(perchX, perchY - 6, 190, 88, palette.heart, .5);
    page(leftPage, 0, 1, 1);
    page(rightPage, 0, 1, 1);
    onLogo(
      () => canvas.drawPath(
        birdShape,
        birdPaint..color = const Color(0xff000000),
      ),
    );
  }

  double _flash(double t, double? at) =>
      at == null ? 0 : math.exp(-math.pow((t - at) / .2, 2));

  double _dip(double t, Entry entry) {
    final at = entry.dip;
    if (at == null || t <= at) return 0;
    return math.exp(-(t - at) * 5) *
        math.sin((t - at) * 15) *
        entry.dipDepth *
        (1 - seg(t, 3.2, openingEnd));
  }

  void _light(double t, Entry entry, Opening? opening, double flash) {
    final open = t - entry.bookOpens + .18;
    final lit = opening == null
        ? 1.0
        : smooth(seg(open, .2, 1.3)) * opening.glow(t);
    final idle = .92 + .08 * math.sin(t * 1.3);
    glow(
      perchX,
      perchY - 60,
      330,
      360,
      palette.glow,
      palette.glowShare * lit * idle,
    );
    glow(
      perchX,
      perchY - 6,
      190,
      88,
      palette.heart,
      .5 * lit * idle + flash * .35,
    );
    final settling = mix(1, .38, smooth(seg(t, 2.4, 4)));
    final ray = opening == null
        ? settling
        : opening.rays(t) * smooth(seg(open, .35, 1.1)) * settling;
    final size = opening == null
        ? 560.0
        : mix(.5, 1, out(seg(open, .35, 1.4))) * 560;
    rays(.05 * math.sin(t * .42), size, ray * palette.rayShare);
    rays(-.06 * math.sin(t * .31 + 1), size, ray * .7 * palette.rayShare);
    _motes(t, 1);
    glyphs.flush(canvas, palette.glowing);
  }

  void _motes(double t, double share) {
    final shown = smooth(seg(t, 1.7, 3.2)) * palette.moteShare * share;
    if (shown <= 0) return;
    for (final m in cast.motes) {
      final p = (t / m.period + m.offset) % 1;
      glyphs.letter(
        m.letter,
        perchX + m.x * mix(.8, 1.05, p) + math.sin(t * .7 + m.sway) * 7,
        perchY - 52 - m.height * p,
        m.size * mix(1, .72, p),
        math.sin(t * .4 + m.sway) * .4,
        shown * math.sin(math.pi * math.pow(p, .55)) * mix(1, .55, p),
      );
    }
  }

  void _flutter(double t) {
    final seen = smooth(seg(t, .05, .28));
    for (var i = 0; i < 7; i++) {
      final f = inOut(seg(t, .3 + i * .085, .78 + i * .085));
      if (f <= 0 || f >= 1) continue;
      page(
        rightPage,
        mix(0, -2.3, f) - .12,
        .96,
        .34 * math.sin(math.pi * f) * seen,
      );
    }
  }

  void _book(double t, Entry entry, double dip, {required bool playing}) {
    if (!playing) {
      page(leftPage, 0, 1, 1);
      page(rightPage, 0, 1, 1);
      return;
    }
    final open = t - entry.bookOpens + .18;
    final angle =
        (1 - spring(math.max(0, open - .18) * 1.15, 6.2, 4.6)) * 1.34 + dip;
    final size = mix(.62, 1, out(seg(open, .18, .95)));
    final seen = smooth(seg(t, .05, .28));
    page(leftPage, angle, size, seen);
    page(rightPage, -angle, size, seen);
  }

  void _bird(
    PerchMoment m,
    Pose? pose,
    double shown,
    double dip,
    double sinceBlink,
  ) {
    final t = m.clock, wrong = t - m.wrongAt;
    final shake = wrong < .75
        ? math.sin(wrong * 26) * .09 * math.exp(-wrong * 4.5)
        : 0.0;
    final nod = m.still
        ? 0.0
        : math.pow(math.max(0, math.sin(t * .53 + 1)), 24) * .05;
    final facing = math.cos(m.turn * math.pi);
    final hop = math.sin(m.turn * math.pi) * 22;
    final breath = m.still ? 1.0 : 1 + .005 * math.sin(t * 2.1);
    double solid(double scale) => scale.abs() < .06 ? .06 : scale;
    onLogo(() {
      if (pose?.behindBook ?? false) canvas.clipPath(aboveBook);
      canvas
        ..translate(pose?.x ?? 0, pose?.y ?? 0)
        ..translate(516, 749 - hop + dip * 200);
      if (pose != null) {
        canvas.rotate(pose.turn);
        lean(pose.lean);
        canvas.scale(solid(pose.wide), pose.tall);
      }
      canvas
        ..rotate(
          (shake + m.lean * .075 - nod * (1 - m.turn)) * (facing < 0 ? -1 : 1),
        )
        ..scale(solid(facing), breath)
        ..translate(-516, -749);
      final winged = pose != null && pose.wings > 0;
      if (winged) _wing(pose, shown, near: false);
      canvas.drawPath(
        birdShape,
        birdPaint..color = Color.fromRGBO(0, 0, 0, within(shown)),
      );
      if (winged) _wing(pose, shown, near: true);
      final blink = m.still || sinceBlink >= .16 || sinceBlink <= 0
          ? 0.0
          : math.sin(sinceBlink / .16 * math.pi);
      if (blink > .02) {
        canvas.drawOval(
          Rect.fromCenter(
            center: Offset(661, 320 - 19 * (1 - blink)),
            width: 34,
            height: 36 * blink,
          ),
          Paint()..color = palette.lid.withValues(alpha: within(shown)),
        );
      }
      _sweep(seg(t, 2.45, 3.25));
    });
  }

  void _sweep(double along) {
    if (along <= 0 || along >= 1) return;
    final x = mix(200, 900, inOut(along));
    canvas.drawPath(
      birdShape,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(x - 90, 300),
          Offset(x + 60, 420),
          [
            palette.sweep.withValues(alpha: 0),
            palette.sweep.withValues(alpha: .85),
            palette.sweep.withValues(alpha: 0),
          ],
          const [0, .5, 1],
        ),
    );
  }

  void _wing(Pose pose, double shown, {required bool near}) {
    final beat = pose.beat * (near ? 1 : .86), open = pose.wings;
    final tall = (beat > 0 ? beat : beat * .62) * mix(.3, 1, open);
    final alpha = shown * smooth(within(open * 2.4));
    canvas.save();
    if (!near) canvas.translate(52, -14);
    canvas
      ..translate(612, 482)
      ..rotate((1 - open) * -.5)
      ..scale(mix(.35, 1, open), tall == 0 ? .02 : tall)
      ..translate(-612, -482)
      ..drawPath(
        wingShape,
        near
            ? (Paint()
                ..color = Color.fromRGBO(0, 0, 0, within(alpha))
                ..shader = ui.Gradient.linear(
                  const Offset(300, 120),
                  const Offset(640, 520),
                  palette.wing,
                ))
            : (Paint()
                ..color = palette.farWing.withValues(alpha: within(alpha))),
      )
      ..restore();
  }

  void _sparks(PerchMoment m) {
    for (final spark in m.sparks) {
      final life = (m.clock - spark.born) / Spark.lasts;
      if (life < 0 || life > 1) continue;
      final up = out(life);
      glyphs.letter(
        spark.letter,
        perchX +
            spark.x * mix(.4, 1, up) +
            math.sin(life * Spark.lasts * 4 + spark.sway) * 9,
        perchY - 24 - 235 * up,
        mix(26, 14, up),
        spark.turn * life * Spark.lasts,
        math.sin(math.pi * math.pow(life, .45)),
      );
    }
  }

  void paintFarewell(Canvas canvas, double clock, double gone) {
    this.canvas = canvas;
    bookTurn = bookLift = 0;
    final t = clock + gone, rush = out(seg(gone, 0, .7));
    final ending = 1 - smooth(seg(gone, .1, .6));
    if (ending > 0) {
      final idle = .92 + .08 * math.sin(t * 1.3);
      glow(
        perchX,
        perchY - 60,
        330,
        360,
        palette.glow,
        (palette.glowShare * idle + rush * .4) * ending,
      );
      glow(
        perchX,
        perchY - 6,
        190,
        88,
        palette.heart,
        (.5 * idle + rush * .4) * ending,
      );
      final ray = mix(1, .38, smooth(seg(t, 2.4, 4))) * ending;
      rays(.05 * math.sin(t * .42), 560, ray * palette.rayShare);
      rays(-.06 * math.sin(t * .31 + 1), 560, ray * .7 * palette.rayShare);
      _motes(t, 1 - seg(gone, 0, .3));
    }
    _scatter(gone, front: false);
    glyphs.flush(canvas, palette.glowing);
    page(leftPage, 0, 1, ending);
    page(rightPage, 0, 1, ending);
    final bird = 1 - seg(gone, 0, .16);
    if (bird > 0) {
      onLogo(
        () => canvas.drawPath(
          birdShape,
          birdPaint..color = Color.fromRGBO(0, 0, 0, bird),
        ),
      );
    }
    final dawn = seg(gone, .1, 1);
    glow(
      perchX,
      mix(perchY, 330, dawn),
      mix(200, 900, dawn),
      mix(200, 1100, dawn),
      palette.dawn,
      .5 * math.sin(math.pi * dawn),
    );
    _scatter(gone, front: true);
    glyphs.flush(canvas, palette.glowing);
  }

  void _scatter(double gone, {required bool front}) {
    for (final p in cast.letters) {
      final life = math.max(0.0, gone - p.spread * .16), rise = life * life;
      final angle = p.angle + life * p.speed * 1.5;
      if (front != (math.cos(angle) >= 0)) continue;
      final perch = onStage(Offset(p.x, p.y));
      glyphs.letter(
        p.letter,
        perch.dx +
            math.sin(angle) * p.reach * 1.5 * smooth(within(life * 1.6)) +
            (p.x - 516) * rise * .5,
        perch.dy - (230 + p.height * 4) * rise,
        mix(5, p.size * 1.5, within(life * 1.8)),
        p.turn * life,
        (1 - seg(life, .75, 1.15)) * within(gone * 8),
        p.share > .45 ? GlyphFace.gold : GlyphFace.hot,
      );
    }
  }
}
