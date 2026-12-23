import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../typography.dart';
import 'models.dart';
import 'shell.dart';

class LandView {
  const LandView(this.size, this.total, this.zoom, this.at, this.chapters);
  final Size size;
  final int total;
  final double zoom, at;
  final List<Fields> chapters;

  double get unit => size.width / total * zoom;
  double get ground => size.height * .8;
  double x(double world, [double depth = 1]) =>
      size.width / 2 + (world - at) * unit * depth;
  double world(double x, [double depth = 1]) =>
      at + (x - size.width / 2) / unit / depth;
  int chapterAt(double dx) => (world(dx).floor() + 1).clamp(1, total);

  double level(int i) => i < 0 || i >= total ? .16 : chapters[i].number('size');

  double height(double w) {
    final i = w.floor();
    final part = w - i;
    final here = level(i);
    final peak = .34 + (i * 37 % 10) / 30;
    final lean = part < peak ? part / peak : (1 - part) / (1 - peak);
    final edge =
        (level(i - 1) + here) / 2 * .5 * (1 - part) +
        (level(i + 1) + here) / 2 * .5 * part;
    final sharp =
        edge + (here - edge) * math.pow(lean.clamp(0.0, 1.0), 1.25).toDouble();
    final near = ((zoom - 1) / 3).clamp(0.0, 1.0);
    final middle = w - .5;
    final step = middle.floor();
    final ease = (1 - math.cos((middle - step) * math.pi)) / 2;
    final soft =
        (level(step) * (1 - ease) + level(step + 1) * ease) * .55 +
        level(step - 1) * .1 +
        .12;
    final rough =
        math.sin(w * 21.7) * .014 +
        math.sin(w * 47.3 + 1) * .008 +
        math.sin(w * 113.9) * .0035;
    final grow = 1 + (zoom - 1) * .075;
    return (soft * (1 - near) * .72 + (sharp + rough) * near) *
        size.height *
        .42 *
        grow;
  }

  Offset ridge(double w) => Offset(x(w), ground - height(w));
  Offset mark(Fields m) =>
      ridge(m.number('chapter') - 1 + m.number('at', .5)).translate(0, -3);
}

class LandscapePainter extends CustomPainter {
  LandscapePainter({
    required this.view,
    required this.marks,
    required this.picked,
    required this.place,
    required this.turn,
    required this.trace,
    required this.tone,
    required this.tint,
  });
  final LandView view;
  final List<Fields> marks;
  final int picked, place;
  final double turn, trace;
  final Color tone;
  final BookTint tint;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.clipRect(Offset.zero & size);
    _sky(canvas, size);
    _range(canvas, size, .32, .30, hue(0xff43263f), 9);
    _range(canvas, size, .58, .2, hue(0xff2c1930), 4);
    _main(canvas, size);
    _fog(canvas, size);
    if (trace > 0) _thread(canvas);
    _lights(canvas);
    _here(canvas);
    canvas.drawRect(
      Rect.fromLTRB(0, size.height * .72, size.width, size.height),
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(0, size.height * .72),
          Offset(0, size.height * .94),
          [const Color(0x00060308), const Color(0xf2060308)],
        ),
    );
  }

  void _sky(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset.zero,
          Offset(0, view.ground),
          [
            hue(0xff0a0818),
            hue(0xff241536),
            Color.lerp(const Color(0xff7a3148), tint.accent, .18)!,
            Color.lerp(const Color(0xffe08a5c), tint.glow, .3)!,
          ],
          [0, .42, .78, 1],
        ),
    );
    final random = math.Random(4);
    for (var i = 0; i < 90; i++) {
      final at = Offset(
        (random.nextDouble() * size.width * 1.4 - view.at * 2.4) % size.width,
        random.nextDouble() * size.height * .5,
      );
      final glow = .3 + .5 * (wave(turn * 6, random.nextDouble()) + 1) / 2;
      canvas.drawCircle(
        at,
        .5 + random.nextDouble() * .9,
        Paint()
          ..color = Colors.white.withValues(
            alpha: glow * (1 - at.dy / (size.height * .52)),
          ),
      );
    }
    final moon = Offset(
      size.width * .76 - (view.at - view.total / 2) * 2.5,
      size.height * .31,
    );
    canvas.drawCircle(
      moon,
      86,
      Paint()
        ..shader = ui.Gradient.radial(moon, 86, [
          const Color(0x55ffe6c8),
          const Color(0x00ffe6c8),
        ]),
    );
    canvas.drawCircle(moon, 25, Paint()..color = const Color(0xfffff1dc));
  }

  Color hue(int value) {
    final from = Color(value);
    if (tint == BookTint.crimson) return from;
    return HSLColor.fromColor(from)
        .withHue(HSLColor.fromColor(tint.accent).hue)
        .toColor();
  }

  void _range(
    Canvas canvas,
    Size size,
    double depth,
    double lift,
    Color color,
    int seed,
  ) {
    final path = Path()..moveTo(0, size.height);
    for (var dx = 0.0; dx <= size.width + 6; dx += 6) {
      final w = dx / size.width * 6 / depth * .6 + view.at * depth * .4 + seed;
      final h =
          math.sin(w * .9) * .05 +
          math.sin(w * 2.3 + seed) * .035 +
          math.sin(w * 6.1) * .012;
      path.lineTo(dx, view.ground - size.height * (lift + h));
    }
    path.lineTo(size.width, size.height);
    canvas.drawPath(
      path,
      Paint()
        ..shader = ui.Gradient.linear(
          Offset(0, view.ground - size.height * (lift + .1)),
          Offset(0, view.ground),
          [color, Color.lerp(color, const Color(0xffb5605a), .35)!],
        ),
    );
  }

  Path _ground(double from, double to, Size size) {
    final path = Path()..moveTo(from, size.height);
    for (var dx = from; dx < to; dx += 2) {
      path.lineTo(dx, view.ridge(view.world(dx)).dy);
    }
    return path
      ..lineTo(to, view.ridge(view.world(to)).dy)
      ..lineTo(to, size.height)
      ..close();
  }

  void _main(Canvas canvas, Size size) {
    final edge = view.x(place.toDouble()).clamp(0.0, size.width);
    final top = view.ground - size.height * .46;
    if (edge > 0) {
      canvas.drawPath(
        _ground(0, edge, size),
        Paint()
          ..shader = ui.Gradient.linear(
            Offset(0, top),
            Offset(0, view.ground + 40),
            [
              Color.lerp(const Color(0xff8d3440), tint.accent, .2)!,
              hue(0xff3a1526),
              hue(0xff0b050c),
            ],
            [0, .5, 1],
          ),
      );
      final rim = Path();
      for (var dx = 0.0; dx <= edge; dx += 2) {
        final p = view.ridge(view.world(dx));
        dx == 0 ? rim.moveTo(p.dx, p.dy) : rim.lineTo(p.dx, p.dy);
      }
      canvas.drawPath(
        rim,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5
          ..color = const Color(0x99ffc9a0),
      );
    }
    if (edge < size.width) {
      canvas.drawPath(
        _ground(edge, size.width, size),
        Paint()
          ..shader = ui.Gradient.linear(
            Offset(0, top),
            Offset(0, view.ground),
            [hue(0xff5a4658), hue(0xff1d1420)],
          ),
      );
    }
    if (view.zoom > 2.4) {
      final shown = ((view.zoom - 2.4) / 1.6).clamp(0.0, 1.0);
      for (var i = 0; i < place; i++) {
        final x = view.x(i + .5);
        if (x < -40 || x > size.width + 40) continue;
        _word(
          canvas,
          '${i + 1}',
          Offset(x, view.ground - 26),
          15,
          Colors.white.withValues(alpha: .6 * shown),
        );
      }
    }
  }

  void _fog(Canvas canvas, Size size) {
    final edge = view.x(place.toDouble());
    if (edge > size.width + 60) return;
    final random = math.Random(8);
    for (var i = 0; i < 26; i++) {
      final reach = 60.0 + random.nextDouble() * 90;
      final drift = wave(turn, random.nextDouble()) * 24;
      final span = math.max(size.width, view.unit * (view.total - place));
      final at = Offset(
        edge + 34 + random.nextDouble() * span + drift,
        view.ground - size.height * (.34 * random.nextDouble() - .03),
      );
      canvas.drawCircle(
        at,
        reach,
        Paint()
          ..shader = ui.Gradient.radial(at, reach, [
            const Color(0x40d9c2cc),
            const Color(0x00d9c2cc),
          ]),
      );
    }
  }

  void _thread(Canvas canvas) {
    final points = [for (final m in marks) view.mark(m)];
    for (var i = 0; i + 1 < points.length; i++) {
      final from = points[i], to = points[i + 1];
      final part = (trace * (points.length - 1) - i).clamp(0.0, 1.0);
      if (part == 0) break;
      final high = math.min(from.dy, to.dy) - 26 - (to.dx - from.dx).abs() * .2;
      final path = Path()
        ..moveTo(from.dx, from.dy)
        ..quadraticBezierTo((from.dx + to.dx) / 2, high, to.dx, to.dy);
      final metric = path.computeMetrics().firstOrNull;
      if (metric == null) continue;
      final cut = metric.extractPath(0, metric.length * part);
      canvas
        ..drawPath(
          cut,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 7
            ..color = tone.withValues(alpha: .22)
            ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 5),
        )
        ..drawPath(
          cut,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 2
            ..color = Color.lerp(tone, Colors.white, .3)!,
        );
    }
  }

  void _lights(Canvas canvas) {
    for (final (i, mark) in marks.indexed) {
      final reach = trace == 0
          ? 1.0
          : (trace * (marks.length - 1) - i + 1).clamp(0.0, 1.0);
      if (reach == 0 || mark.whole('chapter') > place) continue;
      final at = view.mark(mark);
      final beat = .82 + .18 * wave(turn * 5, i * .21);
      final big = (i == picked ? 25.0 : 15.0) * beat * reach;
      canvas
        ..drawCircle(
          at,
          big,
          Paint()
            ..shader = ui.Gradient.radial(at, big, [
              tone.withValues(alpha: .85),
              tone.withValues(alpha: 0),
            ]),
        )
        ..drawCircle(
          at,
          (i == picked ? 5 : 3.2) * reach,
          Paint()..color = Color.lerp(tone, Colors.white, .72)!,
        );
    }
  }

  void _here(Canvas canvas) {
    final at = view.ridge(place - .12);
    final top = at.translate(0, -30);
    canvas
      ..drawLine(
        at,
        top,
        Paint()
          ..color = Colors.white
          ..strokeWidth = 2,
      )
      ..drawCircle(top, 5 + wave(turn * 6), Paint()..color = Colors.white);
    if (view.zoom < 3) {
      _word(canvas, 'You', top.translate(0, -17), 13.5, Colors.white);
    }
  }

  void _word(Canvas canvas, String text, Offset at, double size, Color color) {
    final word = TextPainter(
      text: TextSpan(
        text: text,
        style: type(size, weight: FontWeight.w600, color: color, height: 1),
      ),
      textDirection: TextDirection.ltr,
    )..layout();
    word.paint(canvas, at - Offset(word.width / 2, word.height / 2));
  }

  @override
  bool shouldRepaint(LandscapePainter old) => true;
}
