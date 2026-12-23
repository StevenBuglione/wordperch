import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../scene/spec.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class VesselArt extends CustomPainter {
  VesselArt(
    this.vessel,
    this.inside,
    this.fresh,
    this.drop,
    this.heat,
    this.turn,
  );
  final String vessel;
  final List<Fields> inside;
  final Set<String> fresh;
  final double drop, heat, turn;

  static Color tone(Fields f) =>
      colorNamed(f.text('color')) ?? const Color(0xffd0a04a);

  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    final r = math.min(size.width * .36, size.height * .42);
    final tray = vessel == 'tray';
    final rim = tray
        ? Rect.fromCenter(center: c, width: r * 2.5, height: r * 1.8)
        : Rect.fromCircle(center: c, radius: r);
    final corner = tray ? r * .2 : r;
    RRect shape(double inset) => RRect.fromRectAndRadius(
      rim.deflate(inset),
      Radius.circular(math.max(4, corner - inset)),
    );
    canvas.drawRRect(
      shape(0).shift(const Offset(0, 14)),
      glowPaint(Colors.black, 20, .55),
    );
    if (heat > 0) {
      canvas.drawRRect(
        shape(-r * .16),
        glowPaint(const Color(0xffff7a2a), 40, .5 * heat),
      );
      if (vessel != 'bowl' && !tray) {
        for (var i = 0; i < 26; i++) {
          final a = i / 26 * math.pi * 2;
          final flick = (.6 + .4 * wave(turn * 6, i * .37)) * heat;
          canvas.drawCircle(
            c + Offset(math.cos(a), math.sin(a)) * (r + 11),
            9 * flick,
            glowPaint(const Color(0xffff9a3c), 6, .8 * heat),
          );
        }
      }
    }
    _handles(canvas, c, r, rim);
    final (light, dark, floor) = switch (vessel) {
      'pan' => (
        const Color(0xff6d7078),
        const Color(0xff202228),
        const Color(0xff17181c),
      ),
      'tray' => (
        const Color(0xffc9ced4),
        const Color(0xff5e656e),
        const Color(0xff373c43),
      ),
      'bowl' => (
        const Color(0xfffbf3e2),
        const Color(0xffb9a88a),
        const Color(0xffd9ccb2),
      ),
      _ => (
        const Color(0xffffcf9f),
        const Color(0xff7d3f1e),
        const Color(0xff2c1710),
      ),
    };
    canvas
      ..drawRRect(
        shape(0),
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topLeft,
            end: Alignment.bottomRight,
            colors: [light, dark, light, dark],
            stops: const [0, .4, .62, 1],
          ).createShader(rim),
      )
      ..drawRRect(
        shape(10),
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [Color.lerp(floor, Colors.black, .35)!, floor],
          ).createShader(rim),
      )
      ..save()
      ..clipRRect(shape(11));
    _liquid(canvas, c, rim.deflate(12));
    _solids(canvas, c, rim.deflate(12 + r * .1), tray);
    canvas.restore();
    for (var i = 0; i < 7; i++) {
      final rise = (turn * 1.5 + i / 7) % 1;
      canvas.drawCircle(
        Offset(
          c.dx + (i - 3) * 23 + math.sin(rise * 6 + i) * 15,
          c.dy - rise * r * 1.35,
        ),
        15 + rise * 24,
        glowPaint(Colors.white, 15, .15 * heat * math.sin(rise * math.pi)),
      );
    }
  }

  void _handles(Canvas canvas, Offset c, double r, Rect rim) {
    if (vessel == 'bowl') return;
    if (vessel == 'pan') {
      canvas
        ..save()
        ..translate(c.dx, c.dy)
        ..rotate(.62)
        ..drawRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(r - 8, -13, r * .95, 26),
            const Radius.circular(12),
          ),
          Paint()..color = const Color(0xff2b2523),
        )
        ..restore();
      return;
    }
    for (final side in [-1.0, 1.0]) {
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromCenter(
            center: c + Offset(side * (rim.width / 2 + 8), 0),
            width: 34,
            height: 54,
          ),
          const Radius.circular(15),
        ),
        Paint()
          ..color = vessel == 'tray'
              ? const Color(0xff79818a)
              : const Color(0xff8c4c26),
      );
    }
  }

  void _liquid(Canvas canvas, Offset c, Rect floor) {
    final wet = inside.where((f) => f.text('shape') == 'liquid').toList();
    if (wet.isEmpty) return;
    var color = tone(wet.first);
    for (final (i, f) in wet.indexed.skip(1)) {
      color = Color.lerp(color, tone(f), 1 / (i + 1))!;
    }
    final deep = wet
        .fold(0.0, (a, f) => a + f.number('amount', .5))
        .clamp(.12, 1.0);
    final grow =
        (.72 + .28 * deep) *
        (fresh.containsAll(wet.map((f) => f.text('name')))
            ? .5 + .5 * drop
            : 1);
    final pool = Rect.fromCenter(
      center: c,
      width: floor.width * grow,
      height: floor.height * grow,
    );
    final path = Path();
    for (var i = 0; i <= 60; i++) {
      final a = i / 60 * math.pi * 2;
      final sway = 1 + .025 * (1 - deep) * math.sin(a * 5 + turn * math.pi * 4);
      final p =
          c +
          Offset(
            math.cos(a) * pool.width / 2 * sway * (vessel == 'tray' ? 1.1 : 1),
            math.sin(a) * pool.height / 2 * sway * (vessel == 'tray' ? 1.1 : 1),
          );
      i == 0 ? path.moveTo(p.dx, p.dy) : path.lineTo(p.dx, p.dy);
    }
    canvas.drawPath(
      path,
      Paint()
        ..shader = RadialGradient(
          center: const Alignment(-.3, -.4),
          colors: [
            Color.lerp(color, Colors.white, .3)!.withValues(alpha: .92),
            Color.lerp(color, Colors.black, .28)!.withValues(alpha: .95),
          ],
        ).createShader(pool),
    );
    if (heat < .3) return;
    for (var i = 0; i < 18; i++) {
      final life = (turn * (2 + i % 3) + i * .19) % 1;
      final a = i * 1.9, d = ((i * 31 % 90) / 100) * .48;
      canvas.drawCircle(
        c + Offset(math.cos(a) * pool.width, math.sin(a) * pool.height) * d,
        (3 + i % 4 * 1.6) * life,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.5
          ..color = Color.fromRGBO(255, 255, 240, heat * (1 - life) * .8),
      );
    }
  }

  void _solids(Canvas canvas, Offset c, Rect floor, bool tray) {
    final bits = <(double, Fields, int)>[];
    for (final (k, f) in inside.indexed) {
      final shape = f.text('shape');
      if (shape == 'liquid') continue;
      final n =
          (f.number('amount', .5).clamp(0, 1) *
                  switch (shape) {
                    'grain' => 90,
                    'leaf' => 16,
                    'slice' => 18,
                    'bead' => 34,
                    'soft' => 30,
                    _ => 11,
                  })
              .ceil();
      for (var i = 0; i < n; i++) {
        bits.add((((i + .5) / n + k * .37) % 1, f, i + k * 41));
      }
    }
    bits.sort((a, b) {
      final x = a.$2.text('shape') == 'leaf' ? 1 : 0;
      final y = b.$2.text('shape') == 'leaf' ? 1 : 0;
      return x == y ? a.$1.compareTo(b.$1) : x - y;
    });
    final swim =
        heat * (inside.any((f) => f.text('shape') == 'liquid') ? 1 : 0);
    for (final (i, (_, f, seed)) in bits.indexed) {
      final a = i * 2.399963 + (tray ? 0 : turn * math.pi * .3 * swim);
      final d = math.sqrt((i + .5) / bits.length);
      final u = tray
          ? Offset(
              (i * .754877 + .1) % 1 * 2 - 1,
              (i * .569840 + .3) % 1 * 2 - 1,
            )
          : Offset(math.cos(a), math.sin(a)) * d;
      final isNew = fresh.contains(f.text('name'));
      final fall = isNew
          ? Curves.easeOutCubic.transform(
              (drop * 1.6 - (seed % 9) / 15).clamp(0, 1),
            )
          : 1.0;
      if (fall <= 0) continue;
      canvas
        ..save()
        ..translate(
          c.dx + u.dx * floor.width / 2,
          c.dy +
              u.dy * floor.height / 2 -
              (1 - fall) * 70 +
              2.4 * wave(turn * 3, i * .21) * swim,
        )
        ..rotate(seed * 1.3 + (1 - fall) * 3)
        ..scale(1 + (1 - fall) * .8);
      _bit(canvas, f.text('shape'), tone(f), seed);
      canvas.restore();
    }
  }

  void _bit(Canvas canvas, String shape, Color color, int seed) {
    final low = Color.lerp(color, Colors.black, .32)!;
    final high = Color.lerp(color, Colors.white, .38)!;
    final fill = Paint()..color = color;
    switch (shape) {
      case 'grain':
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(-4.5, -2, 9, 4),
            const Radius.circular(2),
          ),
          Paint()..color = seed.isEven ? color : high,
        );
      case 'leaf':
        final leaf = Path()
          ..moveTo(-12, 0)
          ..quadraticBezierTo(-1, -10, 13, 0)
          ..quadraticBezierTo(-1, 10, -12, 0);
        canvas
          ..drawPath(
            leaf.shift(const Offset(1, 2)),
            Paint()..color = const Color(0x40000000),
          )
          ..drawPath(leaf, fill)
          ..drawLine(
            const Offset(-13, 0),
            const Offset(9, 0),
            Paint()
              ..strokeWidth = 1.2
              ..color = high,
          );
      case 'slice':
        const arc = Rect.fromLTWH(-15, -15, 30, 30);
        canvas
          ..drawArc(
            arc.shift(const Offset(1, 2.5)),
            0,
            math.pi,
            true,
            Paint()..color = const Color(0x40000000),
          )
          ..drawArc(arc, 0, math.pi, true, Paint()..color = high)
          ..drawArc(
            arc.deflate(2),
            0,
            math.pi,
            false,
            Paint()
              ..style = PaintingStyle.stroke
              ..strokeWidth = 4
              ..color = color,
          );
      case 'soft':
        final w = 18.0 + seed % 5 * 2;
        final lump = Path()
          ..moveTo(-w, 2)
          ..cubicTo(-w * 1.1, -13, -w * .5, -21, -w * .1, -17)
          ..cubicTo(w * .4, -23, w * 1.1, -15, w * .95, -3)
          ..cubicTo(w * 1.25, 9, w * .7, 20, w * .15, 16)
          ..cubicTo(-w * .4, 22, -w * 1.1, 14, -w, 2);
        canvas
          ..drawPath(
            lump.shift(const Offset(1, 3)),
            Paint()..color = const Color(0x38000000),
          )
          ..drawPath(
            lump,
            Paint()
              ..shader = LinearGradient(
                begin: Alignment.topLeft,
                end: Alignment.bottomRight,
                colors: [
                  Color.lerp(color, const Color(0xfffff6d8), .62)!,
                  Color.lerp(color, const Color(0xfffff0c0), .3)!,
                  color,
                ],
              ).createShader(lump.getBounds()),
          )
          ..drawArc(
            Rect.fromLTWH(-w * .5, -9, w, 15),
            .3,
            2.2,
            false,
            Paint()
              ..style = PaintingStyle.stroke
              ..strokeWidth = 1.3
              ..strokeCap = StrokeCap.round
              ..color = low.withValues(alpha: .35),
          );
      default:
        final r = (shape == 'bead' ? 7.0 : 14.0) + seed % 3;
        canvas
          ..drawCircle(
            const Offset(1, 2),
            r,
            Paint()..color = const Color(0x45000000),
          )
          ..drawCircle(
            Offset.zero,
            r,
            Paint()
              ..shader = RadialGradient(
                center: const Alignment(-.4, -.4),
                colors: [high, color, low],
              ).createShader(Rect.fromCircle(center: Offset.zero, radius: r)),
          );
    }
  }

  @override
  bool shouldRepaint(VesselArt old) => true;
}
