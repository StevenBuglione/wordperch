import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'recap.dart';
import 'shell.dart';

class Quiz extends StatelessWidget {
  const Quiz({
    required this.question,
    required this.options,
    required this.picked,
    required this.answer,
    required this.note,
    required this.pick,
    required this.next,
    required this.number,
    required this.total,
    required this.marks,
    super.key,
  });
  final String question, note;
  final List<String> options;
  final int picked, answer, number, total;
  final List<Object?> marks;
  final ValueChanged<int> pick;
  final VoidCallback next;

  @override
  Widget build(BuildContext context) {
    final settled = answer >= 0;
    final right = settled && picked == answer;
    return CardShell(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (total > 1) ...[
            Row(
              spacing: 5,
              children: [
                for (var i = 0; i < total; i++)
                  Expanded(
                    child: AnimatedContainer(
                      duration: motion(context, 320),
                      height: 5,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(4),
                        color: switch (marks.elementAtOrNull(i)) {
                          true => _yes,
                          false => _no,
                          _ =>
                            i == number - 1
                                ? const Color(0x99ffffff)
                                : const Color(0x26ffffff),
                        },
                      ),
                    ),
                  ),
              ],
            ),
            const SizedBox(height: 20),
          ],
          AnimatedSwitcher(
            duration: motion(context, 380),
            switchInCurve: curve,
            transitionBuilder: (child, shown) => FadeTransition(
              opacity: shown,
              child: SlideTransition(
                position: Tween(
                  begin: const Offset(.14, 0),
                  end: Offset.zero,
                ).animate(shown),
                child: child,
              ),
            ),
            layoutBuilder: (current, _) => current ?? const SizedBox.shrink(),
            child: Column(
              key: ValueKey(question),
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 9,
              children: [
                Text(
                  question,
                  style: type(
                    26,
                    book: true,
                    weight: FontWeight.w500,
                    color: cardInk,
                    height: 1.17,
                    tracking: -.35,
                    optical: true,
                  ),
                ),
                const SizedBox(height: 5),
                for (final (i, option) in options.indexed)
                  _Option(
                    option,
                    chosen: picked == i,
                    correct: settled ? answer == i : null,
                    dimmed: settled && answer != i && picked != i,
                    waiting: picked == i && !settled,
                    tap: picked < 0
                        ? () {
                            Haptics.press();
                            pick(i);
                          }
                        : null,
                  ),
              ],
            ),
          ),
          AnimatedSize(
            duration: motion(context, 440),
            curve: curve,
            alignment: Alignment.topCenter,
            child: settled
                ? Padding(
                    padding: const EdgeInsets.only(top: 18),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text(
                          right ? 'That’s it.' : 'Not quite.',
                          style: type(
                            18,
                            weight: FontWeight.w700,
                            color: right ? _yes : _no,
                          ),
                        ),
                        const SizedBox(height: 3),
                        Reveal(
                          note,
                          style: type(
                            16,
                            color: const Color(0xffe4e0e3),
                            height: 1.4,
                          ),
                        ),
                        if (total > 1) ...[
                          const SizedBox(height: 18),
                          BigButton(
                            number == total
                                ? 'See how you did'
                                : 'Next question',
                            next,
                          ),
                        ],
                      ],
                    ),
                  )
                : const SizedBox(width: double.infinity),
          ),
        ],
      ),
    );
  }
}

const _yes = Color(0xff5fd694), _no = Color(0xffff9f6b);

class _Option extends StatelessWidget {
  const _Option(
    this.label, {
    required this.chosen,
    required this.correct,
    required this.dimmed,
    required this.waiting,
    required this.tap,
  });
  final String label;
  final bool chosen, dimmed, waiting;
  final bool? correct;
  final VoidCallback? tap;

  @override
  Widget build(BuildContext context) {
    final color = correct == true
        ? _yes
        : correct == false && chosen
        ? _no
        : Colors.white;
    final marked = correct == true || (correct == false && chosen);
    return Semantics(
      button: true,
      selected: chosen,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: tap,
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            AnimatedOpacity(
              duration: motion(context, 260),
              opacity: dimmed ? .38 : 1,
              child: AnimatedScale(
                scale: chosen && correct == null ? .975 : 1,
                duration: motion(context, 260),
                curve: Curves.easeOutBack,
                child: AnimatedContainer(
                  duration: motion(context, 260),
                  curve: curve,
                  constraints: const BoxConstraints(minHeight: 54),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 16,
                    vertical: 14,
                  ),
                  decoration: BoxDecoration(
                    color: color.withValues(
                      alpha: marked
                          ? .2
                          : chosen
                          ? .2
                          : .075,
                    ),
                    borderRadius: BorderRadius.circular(18),
                    border: Border.all(
                      color: color.withValues(
                        alpha: marked
                            ? .85
                            : chosen
                            ? .5
                            : 0,
                      ),
                      width: 1.4,
                    ),
                  ),
                  child: Row(
                    children: [
                      Expanded(
                        child: Text(
                          label,
                          style: type(
                            17,
                            weight: FontWeight.w500,
                            color: cardInk,
                            height: 1.28,
                          ),
                        ),
                      ),
                      SizedBox(
                        width: 24,
                        height: 24,
                        child: waiting
                            ? const _Thinking()
                            : TweenAnimationBuilder<double>(
                                tween: Tween(end: marked ? 1 : 0),
                                duration: motion(context, 420),
                                curve: Curves.easeOutBack,
                                builder: (context, v, _) => CustomPaint(
                                  painter: _Mark(v, correct == true, color),
                                ),
                              ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
            if (correct == true && chosen)
              const Positioned.fill(
                child: IgnorePointer(child: Burst(color: _yes)),
              ),
          ],
        ),
      ),
    );
  }
}

class _Thinking extends StatelessWidget {
  const _Thinking();
  @override
  Widget build(BuildContext context) => Ambient(
    seconds: 1,
    builder: (context, turn, _) => Row(
      mainAxisAlignment: MainAxisAlignment.center,
      spacing: 3,
      children: [
        for (var i = 0; i < 3; i++)
          Container(
            width: 5,
            height: 5,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: Colors.white.withValues(
                alpha: .3 + .6 * math.max(0, wave(turn, -i * .16)),
              ),
            ),
          ),
      ],
    ),
  );
}

class _Mark extends CustomPainter {
  _Mark(this.shown, this.yes, this.color);
  final double shown;
  final bool yes;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    if (shown <= 0) return;
    final c = size.center(Offset.zero);
    canvas.drawCircle(c, 12 * shown, Paint()..color = color);
    final ink = Paint()
      ..color = const Color(0xff111111)
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2.4
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    final path = Path();
    if (yes) {
      path
        ..moveTo(c.dx - 5, c.dy + .5)
        ..lineTo(c.dx - 1.4, c.dy + 4)
        ..lineTo(c.dx + 5, c.dy - 3.8);
    } else {
      path
        ..moveTo(c.dx - 3.8, c.dy - 3.8)
        ..lineTo(c.dx + 3.8, c.dy + 3.8)
        ..moveTo(c.dx + 3.8, c.dy - 3.8)
        ..lineTo(c.dx - 3.8, c.dy + 3.8);
    }
    for (final m in path.computeMetrics()) {
      canvas.drawPath(m.extractPath(0, m.length * shown.clamp(0, 1)), ink);
    }
  }

  @override
  bool shouldRepaint(_Mark old) => old.shown != shown || old.yes != yes;
}

class Burst extends StatelessWidget {
  const Burst({required this.color, super.key});
  final Color color;
  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: motion(context, 1100),
    curve: Curves.easeOutCubic,
    builder: (context, t, _) => CustomPaint(painter: _BurstPainter(t, color)),
  );
}

class _BurstPainter extends CustomPainter {
  _BurstPainter(this.t, this.color);
  final double t;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    if (t >= 1) return;
    final random = math.Random(9);
    final from = Offset(size.width - 28, size.height / 2);
    for (var i = 0; i < 34; i++) {
      final angle = random.nextDouble() * math.pi * 2;
      final reach = 40 + random.nextDouble() * 110;
      final at =
          from +
          Offset(
            math.cos(angle) * reach * t,
            math.sin(angle) * reach * t * .8 + 60 * t * t,
          );
      canvas.drawCircle(
        at,
        (1.4 + random.nextDouble() * 2.4) * (1 - t * .6),
        Paint()
          ..color = Color.lerp(
            color,
            const Color(0xfffff2b8),
            random.nextDouble(),
          )!.withValues(alpha: 1 - t),
      );
    }
  }

  @override
  bool shouldRepaint(_BurstPainter old) => old.t != t;
}

class Score extends StatelessWidget {
  const Score({
    required this.right,
    required this.total,
    required this.title,
    required this.note,
    super.key,
  });
  final int right, total;
  final String title, note;
  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    return CardShell(
      padding: const EdgeInsets.fromLTRB(20, 30, 20, 26),
      child: Column(
        children: [
          TweenAnimationBuilder<double>(
            tween: Tween(begin: 0, end: total == 0 ? 0 : right / total),
            duration: motion(context, 1500),
            curve: Curves.easeInOutCubic,
            builder: (context, v, _) => SizedBox.square(
              dimension: 190,
              child: CustomPaint(
                painter: _Ring(v, tint),
                child: Center(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        '${(v * total).round()}',
                        style: type(
                          70,
                          book: true,
                          weight: FontWeight.w500,
                          height: .95,
                          tracking: -2,
                          optical: true,
                        ),
                      ),
                      Text('of $total', style: type(16, color: cardQuiet)),
                    ],
                  ),
                ),
              ),
            ),
          ),
          const SizedBox(height: 24),
          Text(
            title,
            textAlign: TextAlign.center,
            style: type(24, weight: FontWeight.w700, tracking: -.5),
          ),
          const SizedBox(height: 6),
          Text(
            note,
            textAlign: TextAlign.center,
            style: type(16, color: const Color(0xffcfcad0), height: 1.4),
          ),
        ],
      ),
    );
  }
}

class _Ring extends CustomPainter {
  _Ring(this.v, this.tint);
  final double v;
  final BookTint tint;
  @override
  void paint(Canvas canvas, Size size) {
    final area = (Offset.zero & size).deflate(10);
    final base = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 13
      ..strokeCap = StrokeCap.round
      ..color = const Color(0x1effffff);
    canvas.drawArc(area, 0, math.pi * 2, false, base);
    if (v <= 0) return;
    final shine = SweepGradient(
      transform: const GradientRotation(-math.pi / 2),
      colors: [tint.accent, tint.glow, tint.accent],
    ).createShader(area);
    for (final (width, blur) in [(16.0, 12.0), (13.0, 0.0)]) {
      canvas.drawArc(
        area,
        -math.pi / 2,
        math.pi * 2 * v,
        false,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = width
          ..strokeCap = StrokeCap.round
          ..shader = shine
          ..maskFilter = blur == 0
              ? null
              : MaskFilter.blur(BlurStyle.normal, blur),
      );
    }
  }

  @override
  bool shouldRepaint(_Ring old) => old.v != v;
}
