import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

class Meter extends StatefulWidget {
  const Meter({
    required this.title,
    required this.poet,
    required this.lines,
    required this.show,
    super.key,
  });
  final String title, poet, show;
  final List<Fields> lines;
  @override
  State<Meter> createState() => _MeterState();
}

class _MeterState extends State<Meter> with SingleTickerProviderStateMixin {
  static const beat = 330.0, row = 82.0;
  late final starts = <double>[0];
  late final total = _total();
  late final read = AnimationController(
    vsync: this,
    duration: Duration(milliseconds: (total * beat).round()),
  );

  double _total() {
    var t = 0.0;
    for (final line in widget.lines) {
      t += line.words('beats').length + 1.6;
      starts.add(t);
    }
    return t;
  }

  @override
  void initState() {
    super.initState();
    unawaited(Future<void>.delayed(const Duration(milliseconds: 700), begin));
  }

  void begin() {
    if (!mounted) return;
    if (MediaQuery.disableAnimationsOf(context)) {
      read.value = 1;
    } else {
      unawaited(read.forward());
    }
  }

  void toggle() {
    Haptics.press();
    setState(() {
      if (read.isAnimating) {
        read.stop();
      } else {
        unawaited(read.forward(from: read.value >= 1 ? 0 : read.value));
      }
    });
  }

  @override
  void dispose() {
    read.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final high = row * widget.lines.length + 6;
    return CardShell(
      padding: const EdgeInsets.fromLTRB(18, 16, 8, 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      widget.title,
                      style: type(24, book: true, weight: FontWeight.w500),
                    ),
                    Text(widget.poet, style: type(14, color: cardQuiet)),
                  ],
                ),
              ),
              AnimatedBuilder(
                animation: read,
                builder: (context, _) => IconButton(
                  tooltip: read.isAnimating ? 'Pause' : 'Hear the beat',
                  constraints: const BoxConstraints.tightFor(
                    width: 48,
                    height: 48,
                  ),
                  style: IconButton.styleFrom(backgroundColor: Colors.white),
                  onPressed: toggle,
                  icon: WpGlyph(
                    read.isAnimating
                        ? Icons.pause_rounded
                        : Icons.play_arrow_rounded,
                    color: Colors.black,
                    size: 28,
                  ),
                ),
              ),
              const SizedBox(width: 8),
            ],
          ),
          const SizedBox(height: 10),
          LayoutBuilder(
            builder: (context, box) {
              void seek(Offset p) {
                final n = (p.dy / row).floor().clamp(
                  0,
                  widget.lines.length - 1,
                );
                final count = widget.lines[n].words('beats').length;
                final t = (p.dx / (box.maxWidth - 34)).clamp(0.0, 1.0) * count;
                read.stop();
                read.value = (starts[n] + t) / total;
              }

              return GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTapDown: (d) => seek(d.localPosition),
                onHorizontalDragUpdate: (d) => seek(d.localPosition),
                child: TweenAnimationBuilder<double>(
                  tween: Tween(begin: 0, end: widget.show == 'rhyme' ? 1 : .3),
                  duration: motion(context, 900),
                  builder: (context, rhyme, _) => AnimatedBuilder(
                    animation: read,
                    builder: (context, _) => Ambient(
                      seconds: 4,
                      builder: (context, turn, _) => CustomPaint(
                        size: Size(box.maxWidth, high),
                        painter: _Verse(
                          widget.lines,
                          starts,
                          read.value * total,
                          rhyme,
                          widget.show == 'break',
                          turn,
                        ),
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ],
      ),
    );
  }
}

class _Verse extends CustomPainter {
  const _Verse(
    this.lines,
    this.starts,
    this.now,
    this.rhyme,
    this.broken,
    this.turn,
  );
  final List<Fields> lines;
  final List<double> starts;
  final double now, rhyme, turn;
  final bool broken;

  @override
  void paint(Canvas canvas, Size size) {
    const row = _MeterState.row;
    final ends = <Offset>[];
    for (final (n, line) in lines.indexed) {
      final beats = line.words('beats');
      final base = row * n + 58;
      final odd = broken && line.flag('odd');
      final dim = broken && !line.flag('odd') ? .35 : 1.0;
      final style = type(19.5, book: true, weight: FontWeight.w500);
      final widths = <double>[];
      final painters = <TextPainter>[];
      for (final b in beats) {
        final text = b.replaceAll('*', '').replaceAll('_', ' ');
        final p = TextPainter(
          text: TextSpan(text: text, style: style),
          textDirection: TextDirection.ltr,
        )..layout();
        painters.add(p);
        widths.add(p.width);
      }
      final full = widths.fold<double>(0, (a, b) => a + b);
      final fit = math.min(1.0, (size.width - 40) / full);
      var x = 0.0;
      final pulse = Path();
      for (final (i, b) in beats.indexed) {
        final strong = b.contains('*');
        final t = now - starts[n] - i;
        final lit = t < 0
            ? 0.0
            : math.max(.42, math.exp(-t * .75)) * (strong ? 1 : .55);
        final middle = x + widths[i] * fit / 2;
        final tall = strong ? 27.0 : 9.0;
        final grown = smooth(t * 3 + .3);
        i == 0 ? pulse.moveTo(x, base - 24) : null;
        pulse.cubicTo(
          middle - widths[i] * fit * .28,
          base - 24,
          middle - widths[i] * fit * .2,
          base - 24 - tall * grown,
          middle,
          base - 24 - tall * grown,
        );
        pulse.cubicTo(
          middle + widths[i] * fit * .2,
          base - 24 - tall * grown,
          middle + widths[i] * fit * .28,
          base - 24,
          x + widths[i] * fit,
          base - 24,
        );
        if (lit > .43) {
          canvas.drawCircle(
            Offset(middle, base),
            strong ? 26 : 17,
            glowPaint(
              Color.fromRGBO(255, 138, 50, (lit * .6 * dim).clamp(0, 1)),
              13,
            ),
          );
        }
        final tone = Color.lerp(
          const Color(0xff8c8286),
          strong ? const Color(0xffffe2a8) : const Color(0xfff2e9e4),
          smooth(lit * 1.6),
        )!;
        final p = TextPainter(
          text: TextSpan(
            text: b.replaceAll('*', '').replaceAll('_', ' '),
            style: style.copyWith(color: tone.withValues(alpha: dim)),
          ),
          textDirection: TextDirection.ltr,
        )..layout();
        canvas.save();
        canvas.translate(
          x,
          base - p.height / 2 - (strong ? 3 * math.max(0, lit - .3) : 0),
        );
        canvas.scale(fit);
        p.paint(canvas, Offset.zero);
        canvas.restore();
        x += widths[i] * fit;
      }
      canvas.drawPath(
        pulse,
        linePaint(
          (odd ? const Color(0xff8cc7ff) : const Color(0xffff8f3f)).withValues(
            alpha: .85 * dim,
          ),
          2.2,
        ),
      );
      ends.add(Offset(x + 5, base));
    }
    for (final (n, line) in lines.indexed) {
      final to = line.whole('rhymes', -1);
      if (to < 0) continue;
      final a = ends[n], b = ends[to];
      final reach = math.max(a.dx, b.dx) + 30;
      final near = line.flag('near');
      final path = Path()
        ..moveTo(a.dx, a.dy)
        ..cubicTo(reach, a.dy + 4, reach, b.dy - 4, b.dx, b.dy);
      final m = path.computeMetrics().first;
      final ready = smooth(now - starts[to + 1] + 2);
      final color = near ? const Color(0xff8cc7ff) : const Color(0xffffd28a);
      final part = m.length * ready;
      if (near) {
        for (var d = 0.0; d < part; d += 8) {
          canvas.drawPath(
            m.extractPath(d, d + 3),
            linePaint(color.withValues(alpha: .3 + .7 * rhyme), 2.4),
          );
        }
      } else {
        canvas.drawPath(
          m.extractPath(0, part),
          linePaint(color.withValues(alpha: .3 + .7 * rhyme), 2.4),
        );
      }
      if (rhyme > .6 && ready > .9) {
        canvas.drawCircle(
          m.getTangentForOffset(m.length * turn)!.position,
          4,
          Paint()..color = Colors.white,
        );
      }
    }
  }

  @override
  bool shouldRepaint(_Verse old) => true;
}
