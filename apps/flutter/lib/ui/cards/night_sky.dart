import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'shell.dart';

const _month = 29.530588;

double moonAge(DateTime when) {
  final days =
      when.toUtc().difference(DateTime.utc(2000, 1, 6, 18, 14)).inMinutes /
      1440;
  return days % _month;
}

String moonName(double age) => switch (age / _month) {
  < .03 || > .97 => 'New moon',
  < .22 => 'Waxing crescent',
  < .28 => 'First quarter',
  < .47 => 'Waxing gibbous',
  < .53 => 'Full moon',
  < .72 => 'Waning gibbous',
  < .78 => 'Last quarter',
  _ => 'Waning crescent',
};

class NightSky extends StatelessWidget {
  const NightSky({
    required this.today,
    required this.ahead,
    required this.move,
    required this.note,
    super.key,
  });
  final DateTime today;
  final int ahead;
  final ValueChanged<int> move;
  final String note;

  @override
  Widget build(BuildContext context) {
    final when = today.add(Duration(days: ahead));
    final age = moonAge(when);
    final light = (1 - math.cos(age / _month * math.pi * 2)) / 2;
    final full = ((_month / 2 - age) % _month).round();
    return Entrance(
      child: GestureDetector(
        onHorizontalDragUpdate: (d) {
          final next = (ahead + d.delta.dx / 7).round().clamp(0, 29);
          if (next == ahead) return;
          Haptics.selection();
          move(next);
        },
        child: ClipRRect(
          borderRadius: BorderRadius.circular(32),
          child: SizedBox(
            height: 500,
            child: Stack(
              fit: StackFit.expand,
              children: [
                TweenAnimationBuilder<double>(
                  tween: Tween(end: age),
                  duration: motion(context, 260),
                  builder: (context, age, _) => Ambient(
                    seconds: 20,
                    builder: (context, turn, _) => CustomPaint(
                      painter: _SkyPainter(age / _month, light, turn),
                    ),
                  ),
                ),
                Positioned(
                  left: 24,
                  right: 24,
                  top: 22,
                  child: Text(
                    ahead == 0
                        ? 'Tonight'
                        : ahead == 1
                        ? 'Tomorrow night'
                        : 'In $ahead nights',
                    style: type(17, weight: FontWeight.w600),
                  ),
                ),
                Positioned(
                  left: 24,
                  right: 24,
                  bottom: 22,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 6,
                    children: [
                      Text(
                        moonName(age),
                        style: type(34, weight: FontWeight.w700, tracking: -1),
                      ),
                      Text(
                        full == 0
                            ? '${(light * 100).round()}% lit. This is the night.'
                            : '${(light * 100).round()}% lit. Full in $full ${full == 1 ? 'night' : 'nights'}.',
                        style: type(17, weight: FontWeight.w500),
                      ),
                      Text(
                        note,
                        style: type(
                          16,
                          color: const Color(0xd9dfe6ff),
                          height: 1.4,
                        ),
                      ),
                      const SizedBox(height: 4),
                      SizedBox(
                        height: 46,
                        child: LayoutBuilder(
                          builder: (context, box) {
                            void pick(double dx) {
                              final next = (dx / box.maxWidth * 29)
                                  .round()
                                  .clamp(0, 29);
                              if (next == ahead) return;
                              Haptics.selection();
                              move(next);
                            }

                            return GestureDetector(
                              behavior: HitTestBehavior.opaque,
                              onTapDown: (d) => pick(d.localPosition.dx),
                              onHorizontalDragUpdate: (d) =>
                                  pick(d.localPosition.dx),
                              child: CustomPaint(
                                size: Size(box.maxWidth, 46),
                                painter: _NightsPainter(moonAge(today), ahead),
                              ),
                            );
                          },
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

void _moon(Canvas canvas, Offset c, double r, double phase) {
  canvas.drawCircle(c, r, Paint()..color = const Color(0xff26304f));
  final waxing = phase < .5;
  final bulge = math.cos(phase * math.pi * 2);
  final frame = Rect.fromCircle(center: c, radius: r);
  final lit = Path()
    ..addArc(frame, waxing ? -math.pi / 2 : math.pi / 2, math.pi)
    ..close();
  final oval = Path()
    ..addOval(
      Rect.fromCenter(center: c, width: r * 2 * bulge.abs(), height: r * 2),
    );
  final shape = Path.combine(
    bulge > 0 ? PathOperation.difference : PathOperation.union,
    lit,
    oval,
  );
  canvas.drawPath(
    shape,
    Paint()
      ..shader = ui.Gradient.radial(c.translate(-r * .2, -r * .3), r * 1.5, [
        const Color(0xfffffdf4),
        const Color(0xffc9cddd),
      ]),
  );
  if (r < 20) return;
  canvas
    ..save()
    ..clipPath(shape);
  for (final (x, y, s) in const [
    (-.3, -.25, .27),
    (.2, -.36, .17),
    (.33, .12, .22),
    (-.12, .3, .3),
    (-.52, .1, .14),
    (.1, .02, .12),
  ]) {
    canvas.drawCircle(
      c + Offset(x, y) * r,
      s * r,
      Paint()
        ..maskFilter = MaskFilter.blur(BlurStyle.normal, r * .05)
        ..color = const Color(0x2e5a6688),
    );
  }
  canvas.restore();
}

class _SkyPainter extends CustomPainter {
  _SkyPainter(this.phase, this.light, this.turn);
  final double phase, light, turn;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = ui.Gradient.linear(Offset.zero, Offset(0, size.height), [
          const Color(0xff050817),
          Color.lerp(const Color(0xff131c3a), const Color(0xff34457c), light)!,
        ]),
    );
    final random = math.Random(8);
    for (var i = 0; i < 90; i++) {
      canvas.drawCircle(
        Offset(
          random.nextDouble() * size.width,
          random.nextDouble() * size.height * .8,
        ),
        .5 + random.nextDouble() * .9,
        Paint()
          ..color = Colors.white.withValues(
            alpha: (1 - light * .6) * (.5 + .4 * wave(turn * 5, i * .13)),
          ),
      );
    }
    final c = Offset(size.width / 2, size.height * .32);
    final r = size.width * .23;
    canvas.drawCircle(
      c,
      r * 2.4,
      Paint()
        ..shader = ui.Gradient.radial(c, r * 2.4, [
          const Color(0xffcfdcff).withValues(alpha: .5 * light),
          const Color(0x00cfdcff),
        ]),
    );
    _moon(canvas, c, r, phase);
  }

  @override
  bool shouldRepaint(_SkyPainter old) => true;
}

class _NightsPainter extends CustomPainter {
  _NightsPainter(this.age, this.ahead);
  final double age;
  final int ahead;
  @override
  void paint(Canvas canvas, Size size) {
    for (var i = 0; i < 30; i += 3) {
      final near = (ahead - i).abs() < 2;
      _moon(
        canvas,
        Offset(12 + i / 27 * (size.width - 24), size.height / 2),
        near ? 13 : 9,
        ((age + i) % _month) / _month,
      );
    }
  }

  @override
  bool shouldRepaint(_NightsPainter old) => old.ahead != ahead;
}
