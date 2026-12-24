import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

const heldColors = {
  'held': Color(0xff9fdc7a),
  'revised': Color(0xffffc766),
  'dropped': Color(0xffb5a08e),
  'open': Color(0xff8cc7ff),
};

const _boughs = [
  (Offset(.5, .12), false),
  (Offset(.79, .22), false),
  (Offset(.21, .22), false),
  (Offset(.13, .47), true),
  (Offset(.87, .47), true),
  (Offset(.82, .81), true),
  (Offset(.18, .81), true),
];

class HeldTree extends StatelessWidget {
  const HeldTree({
    required this.claims,
    required this.at,
    required this.choose,
    super.key,
  });
  final List<Fields> claims;
  final int at;
  final ValueChanged<int> choose;

  static const high = 306.0;

  @override
  Widget build(BuildContext context) {
    final now = claims[at.clamp(0, claims.length - 1)];
    final state = now.text('state');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        LayoutBuilder(
          builder: (context, box) => GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTapDown: (d) {
              var best = 0;
              var gap = double.infinity;
              for (final (i, (spot, _))
                  in _boughs.take(claims.length).indexed) {
                final p = Offset(spot.dx * box.maxWidth, spot.dy * high);
                final far = (p - d.localPosition).distance;
                if (far < gap) {
                  gap = far;
                  best = i;
                }
              }
              Haptics.selection();
              choose(best);
            },
            child: TweenAnimationBuilder<double>(
              tween: Tween(begin: 0, end: 1),
              duration: motion(context, 2600),
              curve: Curves.easeOutCubic,
              builder: (context, grown, _) => Ambient(
                seconds: 8,
                builder: (context, turn, _) => CustomPaint(
                  size: Size(box.maxWidth, high),
                  painter: _Tree(claims, at, grown, turn),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: 10),
        SizedBox(
          height: 232,
          child: AnimatedSwitcher(
            duration: motion(context, 360),
            layoutBuilder: (a, b) =>
                Stack(alignment: Alignment.topLeft, children: [...b, ?a]),
            child: Column(
              key: ValueKey(at),
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  switch (state) {
                    'held' => 'Still stands',
                    'revised' => 'Rewritten since',
                    'dropped' => 'Didn’t last',
                    _ => 'Still argued about',
                  },
                  style: type(
                    14.5,
                    weight: FontWeight.w700,
                    color: heldColors[state] ?? Colors.white,
                  ),
                ),
                const SizedBox(height: 4),
                Text(
                  now.text('claim'),
                  style: type(
                    24,
                    book: true,
                    weight: FontWeight.w500,
                    height: 1.18,
                  ),
                ),
                const SizedBox(height: 8),
                Text(
                  now.text('since'),
                  style: type(16, color: const Color(0xffdedbd4), height: 1.42),
                ),
                const SizedBox(height: 10),
                Text(
                  now.text('source'),
                  style: type(13, color: cardQuiet, height: 1.35),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _Tree extends CustomPainter {
  const _Tree(this.claims, this.at, this.grown, this.turn);
  final List<Fields> claims;
  final int at;
  final double grown, turn;

  @override
  void paint(Canvas canvas, Size size) {
    final w = size.width, h = size.height;
    final root = Offset(w * .5, h + 6);
    canvas.drawOval(
      Rect.fromCenter(center: Offset(w / 2, h * .42), width: w, height: h * .9),
      glowPaint(const Color(0x2ea9d47e), 50),
    );
    for (var i = 0; i < 5; i++) {
      final x = (i - 2) * 30.0;
      canvas.drawPath(
        Path()
          ..moveTo(root.dx, h - 34)
          ..quadraticBezierTo(root.dx + x * .3, h - 8, root.dx + x, h + 4),
        linePaint(const Color(0xff4a3728), 9.0 - (i - 2).abs() * 2),
      );
    }
    for (final (i, c) in claims.take(_boughs.length).indexed) {
      final (spot, below) = _boughs[i];
      final state = c.text('state');
      final chosen = i == at;
      final color = heldColors[state] ?? Colors.white;
      final sway = 3.5 * wave(turn, i * .21);
      final tip = Offset(spot.dx * w + sway, spot.dy * h);
      final path = Path()
        ..moveTo(root.dx + (i - 2.5) * 2.4, root.dy)
        ..cubicTo(
          root.dx + (i - 2.5) * 5,
          h * .66,
          root.dx + (tip.dx - root.dx) * .35,
          h * (.52 + .12 * scatter(i)),
          tip.dx,
          tip.dy,
        );
      final m = path.computeMetrics().first;
      final reach = m.length * (grown * 1.3 - i * .05).clamp(0.0, 1.0);
      final cut = state == 'dropped' ? .9 : 1.0;
      final bark = Color.lerp(
        const Color(0xff6b4f38),
        state == 'dropped' ? const Color(0xff7a736d) : const Color(0xff8a6a48),
        .5,
      )!;
      for (var d = 0.0; d < reach * cut; d += 7) {
        final t = d / m.length;
        canvas.drawPath(
          m.extractPath(d, math.min(d + 8, reach * cut)),
          linePaint(
            chosen ? Color.lerp(bark, color, .5)! : bark,
            mixed(11, 2.4, t),
          ),
        );
      }
      if (reach < m.length * .98) continue;
      final n = state == 'dropped' ? 0 : (state == 'open' ? 12 : 18);
      for (var k = 0; k < n; k++) {
        final t = .52 + .48 * (k + 1) / n;
        final spot = m.getTangentForOffset(m.length * t)!;
        final side = k.isEven ? 1 : -1;
        final fade = state == 'open'
            ? .45 + .5 * (.5 + .5 * wave(turn * 2, k * .13 + i * .3))
            : 1.0;
        final fresh = state == 'revised' && t > .74;
        final leaf = state == 'revised' && !fresh
            ? const Color(0xff6f8a55)
            : color;
        canvas.save();
        canvas.translate(spot.position.dx, spot.position.dy);
        canvas.rotate(
          -spot.angle +
              side * (.7 + .4 * scatter(k + i * 9)) +
              .1 * wave(turn * 2, k * .09),
        );
        final long = (12 + 8 * scatter(k + i * 5)) * (chosen ? 1.2 : 1);
        canvas.drawPath(
          Path()
            ..quadraticBezierTo(long * .5, -long * .4, long, 0)
            ..quadraticBezierTo(long * .5, long * .4, 0, 0),
          Paint()
            ..color = Color.lerp(
              leaf,
              Colors.black,
              .3 * scatter(k * 3 + i),
            )!.withValues(alpha: fade * (chosen ? 1 : .72)),
        );
        canvas.restore();
      }
      final end = m.getTangentForOffset(m.length * cut)!.position;
      if (state == 'dropped') {
        final fall = (turn + .1) % 1;
        final p = Offset(
          mixed(end.dx, tip.dx, .5) + 20 * wave(turn * 2),
          mixed(end.dy, h, fall),
        );
        canvas.drawOval(
          Rect.fromCenter(center: p, width: 13, height: 6),
          Paint()
            ..color = const Color(
              0xffa9794c,
            ).withValues(alpha: math.sin(fall * math.pi)),
        );
      }
      if (chosen) {
        canvas.drawCircle(end, 27, glowPaint(color.withValues(alpha: .7), 15));
      }
      canvas.drawCircle(end, chosen ? 17 : 14, Paint()..color = color);
      putWords(
        canvas,
        '${i + 1}',
        end,
        size: 14.5,
        side: 0,
        weight: FontWeight.w700,
        color: const Color(0xff17200f),
      );
      putWords(
        canvas,
        c.text('short'),
        end + Offset(0, below ? 29 : -29),
        size: 13.5,
        side: 0,
        weight: FontWeight.w600,
        lifted: true,
        color: chosen ? Colors.white : const Color(0xffcfd4c6),
      );
    }
  }

  @override
  bool shouldRepaint(_Tree old) => true;
}
