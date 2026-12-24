import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

class Untangle extends StatelessWidget {
  const Untangle({
    required this.events,
    required this.at,
    required this.straight,
    required this.move,
    super.key,
  });
  final List<Fields> events;
  final int at;
  final bool straight;
  final ValueChanged<int> move;

  static const top = 50.0, step = 25.5;

  int _rank(int i) {
    final day = events[i].whole('day');
    var rank = 0;
    for (final (j, e) in events.indexed) {
      final other = e.whole('day');
      if (other < day || other == day && j < i) rank++;
    }
    return rank;
  }

  void _pick(Offset p, double width) {
    final row = ((p.dy - top) / step).round().clamp(0, events.length - 1);
    final left = p.dx < width / 2 && !straight;
    var next = row;
    if (!left) {
      for (var i = 0; i < events.length; i++) {
        if (_rank(i) == row) next = i;
      }
    }
    if (next == at) return;
    Haptics.selection();
    move(next);
  }

  @override
  Widget build(BuildContext context) {
    final now = events[at.clamp(0, events.length - 1)];
    final high = top + step * (events.length - 1) + 20;
    return CardShell(
      padding: EdgeInsets.zero,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SizedBox(
            height: 116,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(18, 16, 18, 0),
              child: AnimatedSwitcher(
                duration: motion(context, 260),
                layoutBuilder: (a, b) =>
                    Stack(alignment: Alignment.topLeft, children: [...b, ?a]),
                child: Column(
                  key: ValueKey(at),
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      '${now.text('date')}, told by ${now.text('teller')}',
                      style: type(
                        13.5,
                        weight: FontWeight.w600,
                        color: Color.lerp(
                          hueFor(now.text('voice')),
                          Colors.white,
                          .35,
                        )!,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      now.text('title'),
                      style: type(
                        23,
                        book: true,
                        weight: FontWeight.w500,
                        height: 1.15,
                      ),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      now.text('meanwhile'),
                      style: type(14, color: cardQuiet, height: 1.34),
                    ),
                  ],
                ),
              ),
            ),
          ),
          LayoutBuilder(
            builder: (context, box) => GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTapDown: (d) => _pick(d.localPosition, box.maxWidth),
              onVerticalDragUpdate: (d) => _pick(d.localPosition, box.maxWidth),
              child: TweenAnimationBuilder<double>(
                tween: Tween(end: straight ? 1 : 0),
                duration: motion(context, 1400),
                curve: Curves.easeInOutCubic,
                builder: (context, mix, _) => TweenAnimationBuilder<double>(
                  tween: Tween(begin: 0, end: 1),
                  duration: motion(context, 1800),
                  curve: Curves.easeOutCubic,
                  builder: (context, drawn, _) => Ambient(
                    seconds: 3,
                    builder: (context, turn, _) => CustomPaint(
                      size: Size(box.maxWidth, high),
                      painter: _Rails(
                        events,
                        [for (var i = 0; i < events.length; i++) _rank(i)],
                        at,
                        mix,
                        drawn,
                        turn,
                      ),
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
}

class _Rails extends CustomPainter {
  _Rails(this.events, this.rank, this.at, this.mix, this.drawn, this.turn);
  final List<Fields> events;
  final List<int> rank;
  final int at;
  final double mix, drawn, turn;

  @override
  void paint(Canvas canvas, Size size) {
    const inset = 76.0;
    const left = inset, top = Untangle.top, step = Untangle.step;
    final right = size.width - inset - 8;
    putWords(
      canvas,
      mix > .5 ? 'Untangled' : 'As it’s told',
      const Offset(18, 18),
      weight: FontWeight.w600,
      color: cardQuiet,
    );
    putWords(
      canvas,
      'As it happened',
      Offset(size.width - 18, 18),
      side: 1,
      weight: FontWeight.w600,
      color: cardQuiet,
    );
    final low = top + step * (events.length - 1);
    final rail = linePaint(const Color(0x24ffffff), 2);
    canvas.drawLine(const Offset(left, top), Offset(left, low), rail);
    canvas.drawLine(Offset(right, top), Offset(right, low), rail);
    for (var layer = 0; layer < 2; layer++) {
      for (var i = 0; i < events.length; i++) {
        if ((i == at) != (layer == 1)) continue;
        final color = hueFor(events[i].text('voice'));
        final a = Offset(
          left,
          top + step * mixed(i.toDouble(), rank[i].toDouble(), mix),
        );
        final b = Offset(right, top + step * rank[i]);
        final span = right - left;
        final path = Path()
          ..moveTo(a.dx, a.dy)
          ..cubicTo(
            a.dx + span * .48,
            a.dy,
            b.dx - span * .48,
            b.dy,
            b.dx,
            b.dy,
          );
        final metric = path.computeMetrics().first;
        final grown = ((drawn * 1.6) - i * .04).clamp(0.0, 1.0);
        final part = metric.extractPath(0, metric.length * grown);
        final chosen = i == at;
        if (chosen) {
          canvas.drawPath(part, glowPaint(color.withValues(alpha: .7), 9, 9));
        }
        canvas.drawPath(
          part,
          linePaint(
            chosen
                ? Color.lerp(color, Colors.white, .4)!
                : color.withValues(alpha: .5),
            chosen ? 4 : 2.2,
          ),
        );
        if (chosen) {
          final head = metric.getTangentForOffset(metric.length * turn);
          if (head != null) {
            canvas.drawCircle(
              head.position,
              4.5,
              Paint()..color = Colors.white,
            );
          }
        }
        for (final p in [a, b]) {
          canvas.drawCircle(p, chosen ? 7.5 : 4.2, Paint()..color = color);
          if (chosen) {
            canvas.drawCircle(p, 3.6, Paint()..color = Colors.white);
          }
        }
        final tone = chosen ? Colors.white : const Color(0xffa39ea3);
        final weight = chosen ? FontWeight.w700 : FontWeight.w500;
        putWords(
          canvas,
          'Ch ${events[i].whole('chapter')}',
          Offset(left - 16, a.dy),
          side: 1,
          color: tone,
          weight: weight,
        );
        putWords(
          canvas,
          events[i].text('date'),
          Offset(right + 16, b.dy),
          color: tone,
          weight: weight,
        );
      }
    }
  }

  @override
  bool shouldRepaint(_Rails old) => true;
}
