import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/painting.dart';

import 'glyphs.dart';
import 'pace.dart';
import 'palette.dart';
import 'shapes.dart';

class Letter {
  const Letter({
    required this.letter,
    required this.x,
    required this.y,
    required this.born,
    required this.angle,
    required this.speed,
    required this.reach,
    required this.height,
    required this.arrives,
    required this.size,
    required this.turn,
    required this.spread,
    required this.share,
  });
  final String letter;
  final double x, y, born, angle, speed, reach, height, arrives, size, turn;
  final double spread, share;
}

class Mote {
  const Mote(
    this.letter,
    this.x,
    this.period,
    this.offset,
    this.size,
    this.sway,
    this.height,
  );
  final String letter;
  final double x, period, offset, size, sway, height;
}

class BigLetter {
  const BigLetter(
    this.letter,
    this.x,
    this.born,
    this.size,
    this.turn,
    this.speed,
  );
  final String letter;
  final double x, born, size, turn, speed;
}

class Cast {
  const Cast(this.letters, this.motes, this.big);
  final List<Letter> letters;
  final List<Mote> motes;
  final List<BigLetter> big;

  static const _afterLetters = 103958108;
  static final Cast company = _gather();

  static Cast _gather() {
    final random = SteadyRandom(7);
    double next() => random.next();
    String any() => perchText[(next() * perchText.length).floor()];
    final letters = <Letter>[];
    for (var gy = 268.0; gy < 750; gy += 10.5) {
      for (var gx = 276.0; gx < 768; gx += 10.5) {
        final x = gx + (next() - .5) * 8, y = gy + (next() - .5) * 8;
        if (!birdShape.contains(
          Offset(x.floorToDouble() + .5, y.floorToDouble() + .5),
        )) {
          continue;
        }
        letters.add(
          Letter(
            x: x,
            y: y,
            letter: any(),
            born: .45 + next() * .95,
            angle: next() * 6.283,
            speed: 2.4 + next() * 1.8,
            reach: 46 + next() * 104,
            height: 150 + next() * 170,
            arrives: 1.72 + seg(y, 749, 270) * .62 + next() * .2,
            size: 9 + next() * 13,
            turn: (next() - .5) * 5,
            spread: next(),
            share: next(),
          ),
        );
      }
    }
    random.restart(_afterLetters);
    final motes = <Mote>[];
    for (var i = 0; i < 30; i++) {
      motes.add(
        Mote(
          any(),
          (i.isOdd ? 1 : -1) * mix(46, 158, next()),
          6 + next() * 5,
          next(),
          12 + next() * 13,
          next() * 6,
          210 + next() * 130,
        ),
      );
      next();
    }
    return Cast(letters, motes, [
      for (var i = 0; i < 9; i++)
        BigLetter(
          any(),
          (next() - .5) * 380,
          .6 + next() * .9,
          70 + next() * 70,
          (next() - .5) * 2,
          430 + next() * 260,
        ),
    ]);
  }
}

class Stage {
  Stage(this.palette)
    : glyphs = Glyphs(palette),
      birdPaint = Paint()
        ..shader = ui.Gradient.linear(
          const Offset(360, 307),
          const Offset(688, 642),
          palette.bird,
          palette.birdStops,
        ),
      goldPaint = Paint()
        ..shader = ui.Gradient.linear(
          const Offset(151, 728),
          const Offset(871, 669),
          const [
            Color(0xffcc8730),
            Color(0xfff4b449),
            Color(0xfffff29d),
            Color(0xffffd36b),
            Color(0xffe7aa43),
            Color(0xfff5c362),
            Color(0xffecb04a),
            Color(0xfffff199),
            Color(0xffffce62),
            Color(0xffd39034),
          ],
          const [0, .13, .23, .35, .48, .56, .67, .8, .91, 1],
        );

  final PerchPalette palette;
  final Glyphs glyphs;
  final Paint birdPaint, goldPaint;
  ui.Image? _drawnRays;
  ui.Image get _rays => _drawnRays ??= _drawRays(palette);
  final _glows = <Color, ui.Shader>{};
  Canvas canvas = Canvas(ui.PictureRecorder());
  double bookTurn = 0, bookLift = 0;

  Cast get cast => Cast.company;

  static const _raysWide = 1700;

  static ui.Image _drawRays(PerchPalette palette) {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder)..translate(_raysWide / 2, 900);
    final random = SteadyRandom(21);
    for (var i = 0; i < 13; i++) {
      final angle =
          mix(-1.12, 1.12, (i + .5) / 13) + (random.next() - .5) * .12;
      final wide = .035 + random.next() * .07;
      final long = 520 + random.next() * 360;
      final shown = .05 + random.next() * .05;
      final light = Paint()
        ..shader = ui.Gradient.radial(
          Offset.zero,
          long,
          [
            palette.ray.withValues(alpha: shown),
            palette.ray.withValues(alpha: shown),
            palette.ray.withValues(alpha: shown * .4),
            palette.ray.withValues(alpha: 0),
          ],
          [0, 20 / long, mix(20 / long, 1, .55), 1],
        );
      for (var n = 1; n <= 6; n++) {
        final half = wide * n / 6;
        canvas.drawPath(
          Path()
            ..lineTo(
              math.sin(angle - half) * long,
              -math.cos(angle - half) * long,
            )
            ..lineTo(
              math.sin(angle + half) * long,
              -math.cos(angle + half) * long,
            )
            ..close(),
          light,
        );
      }
    }
    final picture = recorder.endRecording();
    final image = picture.toImageSync(_raysWide, 900);
    picture.dispose();
    return image;
  }

  void onLogo(VoidCallback draw) {
    canvas
      ..save()
      ..translate(perchX - 516 * logoScale, perchY - 774 * logoScale)
      ..scale(logoScale);
    if (bookTurn != 0 || bookLift != 0) {
      canvas
        ..translate(516, 774 + bookLift)
        ..rotate(bookTurn)
        ..translate(-516, -774);
    }
    draw();
    canvas.restore();
  }

  void glow(
    double x,
    double y,
    double across,
    double down,
    Color color,
    double shown, [
    BlendMode blend = BlendMode.srcOver,
  ]) {
    if (shown <= 0) return;
    final light = _glows[color] ??= ui.Gradient.radial(
      Offset.zero,
      1,
      [
        for (final share in const [1.0, .8, .42, .14, .03, 0.0])
          color.withValues(alpha: share),
      ],
      const [0, .18, .4, .65, .85, 1],
    );
    canvas
      ..save()
      ..translate(x, y)
      ..scale(across, down)
      ..drawRect(
        const Rect.fromLTRB(-1, -1, 1, 1),
        Paint()
          ..shader = light
          ..blendMode = blend
          ..color = Color.fromRGBO(0, 0, 0, within(shown)),
      )
      ..restore();
  }

  void rays(double turn, double size, double shown) {
    if (shown <= 0 || size <= 0) return;
    final wide = size * _raysWide / 900;
    canvas
      ..save()
      ..translate(perchX, perchY - 10)
      ..rotate(turn)
      ..drawImageRect(
        _rays,
        Rect.fromLTWH(0, 0, _raysWide.toDouble(), 900),
        Rect.fromLTWH(-wide / 2, -size, wide, size),
        Paint()
          ..filterQuality = FilterQuality.medium
          ..blendMode = palette.glowing
          ..color = Color.fromRGBO(0, 0, 0, within(shown)),
      )
      ..restore();
  }

  void page(List<Offset> corners, double angle, double scale, double shown) {
    if (shown <= 0) return;
    final c = math.cos(angle) * scale, s = math.sin(angle) * scale;
    final p = [
      for (final at in corners)
        Offset(
          516 + (at.dx - 516) * c - (at.dy - 774) * s,
          774 + (at.dx - 516) * s + (at.dy - 774) * c,
        ),
    ];
    final shape = Path()..moveTo(p[0].dx, p[0].dy);
    void curve(int i) => shape.cubicTo(
      p[i].dx,
      p[i].dy,
      p[i + 1].dx,
      p[i + 1].dy,
      p[i + 2].dx,
      p[i + 2].dy,
    );
    curve(1);
    if (corners.length == 8) {
      shape.lineTo(p[4].dx, p[4].dy);
      curve(5);
    } else {
      curve(4);
    }
    shape.close();
    onLogo(
      () => canvas.drawPath(
        shape,
        goldPaint..color = Color.fromRGBO(0, 0, 0, within(shown)),
      ),
    );
  }

  void lean(double across) => canvas.transform(
    Float64List.fromList([1, 0, 0, 0, across, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]),
  );

  void puff(double t, double from, int count) {
    for (var i = 0; i < count; i++) {
      final life = (t - from) / (.9 + .3 * math.sin(i));
      if (life < 0 || life > 1) continue;
      final angle = mix(-1.45, 1.45, (i + .5) / count) + math.sin(i * 9) * .1;
      final far = (70 + 46 * math.sin(i * 3.7)) * out(life);
      glyphs.letter(
        Glyphs.at(i * 5),
        perchX + math.sin(angle) * far * 1.25,
        perchY - 14 - math.cos(angle) * far * .85 + 46 * life * life,
        9 + 4 * math.sin(i * 2),
        i + life * 3,
        math.sin(math.pi * math.sqrt(life)),
      );
    }
  }

  void dispose() {
    glyphs.dispose();
    _drawnRays?.dispose();
  }
}
