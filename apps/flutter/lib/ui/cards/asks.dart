import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'vignette.dart';

class NightDial extends StatelessWidget {
  const NightDial({required this.minutes, required this.change, super.key});
  final int minutes;
  final ValueChanged<int> change;

  void _pick(Offset point, Size size) {
    final from = point - Offset(size.width / 2, size.height - 34);
    final angle = math.atan2(-from.dy, from.dx).clamp(0.0, math.pi);
    final next = (((1 - angle / math.pi) * 85 / 5).round() * 5 + 5).clamp(
      5,
      90,
    );
    if (next == minutes) return;
    Haptics.select();
    change(next);
  }

  @override
  Widget build(BuildContext context) => Entrance(
    child: Semantics(
      slider: true,
      label: 'Minutes tonight',
      value: '$minutes minutes',
      onIncrease: () => change((minutes + 5).clamp(5, 90)),
      onDecrease: () => change((minutes - 5).clamp(5, 90)),
      child: LayoutBuilder(
        builder: (context, box) {
          final size = Size(box.maxWidth, 236);
          return GestureDetector(
            onPanDown: (d) => _pick(d.localPosition, size),
            onPanUpdate: (d) => _pick(d.localPosition, size),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(30),
              child: SizedBox.fromSize(
                size: size,
                child: Stack(
                  children: [
                    TweenAnimationBuilder<double>(
                      tween: Tween(end: (minutes - 5) / 85),
                      duration: motion(context, 200),
                      builder: (context, at, _) =>
                          CustomPaint(size: size, painter: _NightPainter(at)),
                    ),
                    Positioned(
                      left: 0,
                      right: 0,
                      bottom: 26,
                      child: Column(
                        children: [
                          Text(
                            '$minutes',
                            style: type(
                              62,
                              book: true,
                              height: .95,
                              optical: true,
                            ),
                          ),
                          Text(
                            'minutes tonight',
                            style: type(15.5, weight: FontWeight.w500),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          );
        },
      ),
    ),
  );
}

class _NightPainter extends CustomPainter {
  _NightPainter(this.at);
  final double at;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.drawRect(
      Offset.zero & size,
      Paint()
        ..shader = ui.Gradient.linear(Offset.zero, Offset(0, size.height), [
          Color.lerp(const Color(0xff5a4a8c), const Color(0xff060818), at)!,
          Color.lerp(const Color(0xfff09a63), const Color(0xff1f2552), at)!,
        ]),
    );
    final random = math.Random(2);
    for (var i = 0; i < 60; i++) {
      canvas.drawCircle(
        Offset(
          random.nextDouble() * size.width,
          random.nextDouble() * size.height * .8,
        ),
        .6 + random.nextDouble(),
        Paint()..color = Colors.white.withValues(alpha: at * .8),
      );
    }
    final c = Offset(size.width / 2, size.height - 34);
    final r = math.min(size.width / 2 - 32, size.height - 66);
    final frame = Rect.fromCircle(center: c, radius: r);
    canvas
      ..drawArc(
        frame,
        math.pi,
        math.pi,
        false,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 3
          ..strokeCap = StrokeCap.round
          ..color = const Color(0x4dffffff),
      )
      ..drawArc(
        frame,
        math.pi,
        math.pi * at,
        false,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 4
          ..strokeCap = StrokeCap.round
          ..color = Colors.white,
      );
    final spot = c + Offset.fromDirection(math.pi + math.pi * at, r);
    final sun = Color.lerp(
      const Color(0xffffd98a),
      const Color(0xfff5f3ff),
      at,
    )!;
    canvas
      ..drawCircle(
        spot,
        46,
        Paint()
          ..shader = ui.Gradient.radial(spot, 46, [
            sun.withValues(alpha: .6),
            sun.withValues(alpha: 0),
          ]),
      )
      ..drawCircle(spot, 18, Paint()..color = sun);
    if (at > .4) {
      canvas
        ..save()
        ..clipPath(Path()..addOval(Rect.fromCircle(center: spot, radius: 18)))
        ..drawCircle(
          spot.translate(-30 + 20 * at, -7),
          18,
          Paint()
            ..color = const Color(
              0xff141a3e,
            ).withValues(alpha: ((at - .4) * 3).clamp(0, 1)),
        )
        ..restore();
    }
  }

  @override
  bool shouldRepaint(_NightPainter old) => old.at != at;
}

class ScenePick extends StatelessWidget {
  const ScenePick({
    required this.options,
    required this.picked,
    required this.pick,
    super.key,
  });
  final List<Fields> options;
  final int picked;
  final ValueChanged<int> pick;
  @override
  Widget build(BuildContext context) => Entrance(
    child: Row(
      spacing: 12,
      children: [
        for (final (i, option) in options.indexed)
          Expanded(
            child: GestureDetector(
              onTap: () {
                Haptics.commit();
                pick(i);
              },
              child: AnimatedScale(
                duration: motion(context, 420),
                curve: Curves.easeOutBack,
                scale: picked < 0
                    ? 1
                    : picked == i
                    ? 1.03
                    : .93,
                child: AnimatedOpacity(
                  duration: motion(context, 300),
                  opacity: picked < 0 || picked == i ? 1 : .38,
                  child: Container(
                    height: 262,
                    clipBehavior: Clip.antiAlias,
                    foregroundDecoration: BoxDecoration(
                      borderRadius: BorderRadius.circular(28),
                      border: Border.all(
                        color: Colors.white,
                        width: picked == i ? 2.5 : 0,
                        style: picked == i
                            ? BorderStyle.solid
                            : BorderStyle.none,
                      ),
                    ),
                    decoration: BoxDecoration(
                      borderRadius: BorderRadius.circular(28),
                    ),
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        Vignette(option['scene']),
                        const DecoratedBox(
                          decoration: BoxDecoration(
                            gradient: LinearGradient(
                              begin: Alignment.center,
                              end: Alignment.bottomCenter,
                              colors: [Color(0x00000000), Color(0xd9000000)],
                            ),
                          ),
                        ),
                        Positioned(
                          left: 16,
                          right: 12,
                          bottom: 16,
                          child: Text(
                            option.text('text'),
                            style: type(
                              17,
                              weight: FontWeight.w600,
                              height: 1.25,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    ),
  );
}
