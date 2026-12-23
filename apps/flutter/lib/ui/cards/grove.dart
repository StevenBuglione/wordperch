import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

class Grove extends StatelessWidget {
  const Grove({
    required this.people,
    required this.ties,
    required this.steps,
    required this.step,
    required this.focus,
    required this.choose,
    super.key,
  });
  final List<Fields> people, ties, steps;
  final int step;
  final List<String> focus;
  final ValueChanged<String> choose;

  static const high = 344.0;

  @override
  Widget build(BuildContext context) {
    final now = steps.elementAtOrNull(step);
    final picked = [
      for (final p in people)
        if (focus.contains(p.text('id')) && p.whole('step') <= step) p,
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        CardShell(
          padding: EdgeInsets.zero,
          child: LayoutBuilder(
            builder: (context, box) => SizedBox(
              height: high,
              child: Stack(
                children: [
                  Positioned.fill(
                    child: TweenAnimationBuilder<double>(
                      tween: Tween(begin: -1, end: step.toDouble()),
                      duration: motion(context, 1100),
                      curve: Curves.easeInOutCubic,
                      builder: (context, grown, _) => Ambient(
                        seconds: 9,
                        builder: (context, turn, _) => CustomPaint(
                          painter: _Branches(
                            people,
                            ties,
                            grown,
                            turn,
                            focus,
                            BookTint.of(context),
                          ),
                        ),
                      ),
                    ),
                  ),
                  for (final p in people) _leaf(context, p, box.maxWidth),
                ],
              ),
            ),
          ),
        ),
        const SizedBox(height: 14),
        AnimatedSwitcher(
          duration: motion(context, 320),
          child: picked.isEmpty
              ? Padding(
                  key: ValueKey('step$step'),
                  padding: const EdgeInsets.symmetric(horizontal: 6),
                  child: Text(
                    now?.text('note') ?? '',
                    style: type(
                      19,
                      book: true,
                      color: const Color(0xffe9e4e2),
                      height: 1.4,
                    ),
                  ),
                )
              : Row(
                  key: ValueKey(focus.join()),
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 18,
                  children: [
                    for (final p in picked) Expanded(child: _About(p)),
                  ],
                ),
        ),
      ],
    );
  }

  Widget _leaf(BuildContext context, Fields p, double width) {
    final id = p.text('id');
    final born = p.whole('step') <= step;
    final gone = p.whole('gone', 999) <= step;
    final chosen = focus.contains(id);
    final faded = focus.isNotEmpty && !chosen;
    final size = p.number('size', 50);
    return Positioned(
      left: p.number('x') * width - 52,
      top: p.number('y') * high - size / 2,
      width: 104,
      child: AnimatedOpacity(
        duration: motion(context, 700),
        opacity: !born
            ? 0
            : faded
            ? .28
            : gone && !chosen
            ? .62
            : 1,
        child: AnimatedScale(
          scale: !born
              ? .2
              : chosen
              ? 1.14
              : 1,
          duration: motion(context, 800),
          curve: Curves.easeOutBack,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: born
                ? () {
                    Haptics.press();
                    choose(id);
                  }
                : null,
            child: Column(
              children: [
                Medallion(
                  letter: p.text('letter', p.text('name').characters.first),
                  color: Color(p.whole('color', 0xff6f8f6a)),
                  size: size,
                  ring: chosen,
                ),
                const SizedBox(height: 4),
                Text(
                  p.text('name'),
                  textAlign: TextAlign.center,
                  style: type(13, weight: FontWeight.w600, height: 1.15)
                      .copyWith(
                        shadows: const [
                          Shadow(color: Color(0xff14180f), blurRadius: 5),
                          Shadow(color: Color(0xff14180f), blurRadius: 3),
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

class _About extends StatelessWidget {
  const _About(this.p);
  final Fields p;
  @override
  Widget build(BuildContext context) {
    final color = Color(p.whole('color', 0xff6f8f6a));
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Container(
          width: 30,
          height: 4,
          decoration: BoxDecoration(
            color: Color.lerp(color, Colors.white, .25),
            borderRadius: BorderRadius.circular(4),
          ),
        ),
        const SizedBox(height: 9),
        Text(
          p.text('full', p.text('name')),
          style: type(17, weight: FontWeight.w700, tracking: -.2, height: 1.2),
        ),
        const SizedBox(height: 3),
        Text(
          p.text('about'),
          style: type(14.5, color: const Color(0xffcfc9c8), height: 1.4),
        ),
      ],
    );
  }
}

class _Branches extends CustomPainter {
  _Branches(
    this.people,
    this.ties,
    this.grown,
    this.turn,
    this.focus,
    this.tint,
  );
  final List<Fields> people, ties;
  final double grown, turn;
  final List<String> focus;
  final BookTint tint;

  @override
  void paint(Canvas canvas, Size size) {
    final spots = {
      for (final p in people)
        p.text('id'): Offset(
          p.number('x') * size.width,
          p.number('y') * size.height,
        ),
    };
    final ground = Paint()
      ..shader =
          RadialGradient(
            colors: [
              tint.accent.withValues(alpha: .2),
              tint.accent.withValues(alpha: 0),
            ],
          ).createShader(
            Rect.fromCircle(
              center: Offset(size.width / 2, size.height * .5),
              radius: size.width * .7,
            ),
          );
    canvas.drawRect(Offset.zero & size, ground);
    for (final (n, tie) in ties.indexed) {
      final reach = smooth(grown - tie.whole('step') + 1);
      if (reach <= 0) continue;
      final ends = tie.words('from').map((id) => spots[id]!).toList();
      final to = spots[tie.text('to')]!;
      final kind = tie.text('kind');
      final sway = 3 * wave(turn, n * .13);
      final path = Path();
      if (kind == 'child') {
        final from = ends.length == 1
            ? ends.first + const Offset(0, 46)
            : Offset.lerp(ends[0], ends[1], .5)! + const Offset(0, 15);
        path
          ..moveTo(from.dx, from.dy)
          ..cubicTo(
            from.dx + sway,
            from.dy + (to.dy - from.dy) * .55,
            to.dx - sway,
            from.dy + (to.dy - from.dy) * .45,
            to.dx,
            to.dy,
          );
      } else {
        final low = to.dy - ends.first.dy;
        final from = ends.first + Offset(0, low > 40 ? 40 : 0);
        final tip = to + Offset(0, low < -40 ? 40 : 0);
        final bend = tie.number('bend', 15);
        path
          ..moveTo(from.dx, from.dy)
          ..quadraticBezierTo(
            (from.dx + tip.dx) / 2,
            (from.dy + tip.dy) / 2 + bend * 2 + sway,
            tip.dx,
            tip.dy,
          );
      }
      final color = switch (kind) {
        'child' => const Color(0xffa9be84),
        'love' => const Color(0xffff8fb1),
        _ => const Color(0xffe9c98a),
      };
      final dim = focus.isEmpty ? 1.0 : .4;
      final metric = path.computeMetrics().first;
      final part = metric.extractPath(0, metric.length * reach);
      canvas.drawPath(part, linePaint(color.withValues(alpha: .1 * dim), 13));
      if (kind == 'love') {
        for (var d = 0.0; d < metric.length * reach; d += 9) {
          canvas.drawPath(
            metric.extractPath(d, d + 3.5),
            linePaint(color.withValues(alpha: .85 * dim), 2),
          );
        }
      } else if (kind == 'child') {
        for (var d = 0.0; d < metric.length * reach; d += 9) {
          final t = d / metric.length;
          canvas.drawPath(
            metric.extractPath(d, d + 10),
            linePaint(color.withValues(alpha: .8 * dim), mixed(6, 2, t)),
          );
        }
        for (var i = 1; i < 5; i++) {
          final t = i / 5;
          if (t > reach) continue;
          final spot = metric.getTangentForOffset(metric.length * t)!;
          canvas.save();
          canvas.translate(spot.position.dx, spot.position.dy);
          canvas.rotate(
            (i.isEven ? 1 : -1) * 1.0 + .12 * wave(turn, i * .2 + n * .1),
          );
          canvas.drawPath(
            Path()
              ..quadraticBezierTo(7, -5, 15, 0)
              ..quadraticBezierTo(7, 5, 0, 0),
            Paint()
              ..color = Color.lerp(
                const Color(0xff7ea35d),
                const Color(0xffd9e59a),
                scatter(i + n * 7),
              )!.withValues(alpha: .85 * dim),
          );
          canvas.restore();
        }
      } else {
        canvas.drawPath(part, linePaint(color.withValues(alpha: dim), 2.6));
        if (reach > .7) {
          final mid = metric.getTangentForOffset(metric.length / 2)!.position;
          final pop = math.min(1.0, (reach - .7) / .3);
          for (final x in [-4.0, 4.0]) {
            canvas.drawCircle(
              mid + Offset(x, 0),
              6 * pop,
              linePaint(color.withValues(alpha: dim), 2.2),
            );
          }
        }
      }
    }
  }

  @override
  bool shouldRepaint(_Branches old) => true;
}
