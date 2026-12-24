import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class OpinionPath extends StatelessWidget {
  const OpinionPath({
    required this.notes,
    required this.at,
    required this.move,
    required this.warm,
    required this.cold,
    super.key,
  });
  final List<Fields> notes;
  final int at;
  final ValueChanged<int> move;
  final String warm, cold;

  @override
  Widget build(BuildContext context) {
    final now = notes[at.clamp(0, notes.length - 1)];
    return LayoutBuilder(
      builder: (context, box) {
        final height = box.maxHeight - 176;
        void pick(double y) {
          final n = ((y - 24) / (height - 48) * (notes.length - 1)).round();
          final next = n.clamp(0, notes.length - 1);
          if (next == at) return;
          Haptics.selection();
          move(next);
        }

        return Column(
          children: [
            GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTapDown: (d) => pick(d.localPosition.dy),
              onVerticalDragUpdate: (d) => pick(d.localPosition.dy),
              child: Follow(
                at.toDouble(),
                ms: 760,
                (context, t) => Ambient(
                  seconds: 7,
                  builder: (context, turn, _) => CustomPaint(
                    size: Size(box.maxWidth, height),
                    painter: _River(notes, t, turn, warm, cold),
                  ),
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(22, 6, 22, 0),
              child: AnimatedSwitcher(
                duration: motion(context, 420),
                switchInCurve: const Cubic(.16, 1, .3, 1),
                child: SizedBox(
                  key: ValueKey(at),
                  height: 160,
                  width: double.infinity,
                  child: Paper(
                    padding: const EdgeInsets.fromLTRB(20, 15, 20, 12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 7,
                      children: [
                        Text(
                          'You, after Chapter ${now.whole('chapter')}',
                          style: type(
                            13,
                            color: inkBrown.withValues(alpha: .62),
                          ),
                        ),
                        Text(
                          now.text('text'),
                          style: type(
                            20,
                            book: true,
                            color: inkBrown,
                            height: 1.32,
                          ).copyWith(fontStyle: FontStyle.italic),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _River extends CustomPainter {
  _River(this.notes, this.t, this.turn, this.warm, this.cold);
  final List<Fields> notes;
  final double t, turn;
  final String warm, cold;

  static Color shade(double v) => Color.lerp(
    Color.lerp(
      const Color(0xffffcf7a),
      const Color(0xffc56bd6),
      (v * 2).clamp(0, 1),
    ),
    const Color(0xffff3b3b),
    ((v - .5) * 2).clamp(0, 1),
  )!;

  double feel(double s) {
    final i = s.floor().clamp(0, notes.length - 1);
    final j = math.min(i + 1, notes.length - 1);
    final f = Curves.easeInOut.transform((s - i).clamp(0, 1));
    return notes[i].number('feel') * (1 - f) + notes[j].number('feel') * f;
  }

  @override
  void paint(Canvas canvas, Size size) {
    Offset at(double s) => Offset(
      54 + feel(s) * (size.width - 108) + 4 * wave(turn, s * .2),
      24 + s / (notes.length - 1) * (size.height - 48),
    );
    final end = notes.length - 1.0;
    void ribbon(double from, double to, double alpha, double thick) {
      const step = .02;
      for (var s = from; s < to; s += step) {
        final e = math.min(s + step * 1.6, to);
        canvas.drawLine(
          at(s),
          at(e),
          Paint()
            ..strokeCap = StrokeCap.round
            ..strokeWidth = thick * (.75 + feel(s) * .7)
            ..color = shade(feel(s)).withValues(alpha: alpha),
        );
      }
    }

    ribbon(0, end, .16, 5);
    final path = Path()..moveTo(at(0).dx, at(0).dy);
    for (var s = 0.0; s <= t; s += .04) {
      final p = at(s);
      path.lineTo(p.dx, p.dy);
    }
    canvas.drawPath(
      path,
      glowPaint(shade(feel(t)), 16, .5)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 22,
    );
    ribbon(0, t, 1, 11);
    final quiet = type(13, color: const Color(0xffbab4ba));
    drawWords(
      canvas,
      warm,
      const Offset(20, 2),
      quiet,
      anchor: Alignment.topLeft,
    );
    drawWords(
      canvas,
      cold,
      Offset(size.width - 20, 2),
      quiet,
      anchor: Alignment.topRight,
    );
    for (final (i, note) in notes.indexed) {
      final p = at(i.toDouble());
      final near = (1 - (t - i).abs()).clamp(0.0, 1.0);
      final reached = i <= t + .3;
      canvas.drawCircle(
        p,
        7 + near * 10,
        Paint()..color = const Color(0xff0f0d10),
      );
      canvas.drawCircle(
        p,
        4.5 + near * 9,
        Paint()
          ..color = reached
              ? Color.lerp(shade(feel(i.toDouble())), Colors.white, near * .75)!
              : const Color(0x44ffffff),
      );
      final right = p.dx < size.width / 2;
      drawWords(
        canvas,
        '${note.whole('chapter')}  ${note.text('word')}',
        p + Offset(right ? 28 : -28, 0),
        type(
          15,
          weight: near > .5 ? FontWeight.w700 : FontWeight.w500,
          color: Colors.white.withValues(
            alpha: reached ? .72 + near * .28 : .34,
          ),
          height: 1.1,
        ),
        anchor: right ? Alignment.centerLeft : Alignment.centerRight,
      );
    }
  }

  @override
  bool shouldRepaint(_River old) => true;
}
