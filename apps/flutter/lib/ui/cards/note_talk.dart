import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class NoteTalk extends StatelessWidget {
  const NoteTalk({
    required this.note,
    required this.other,
    required this.question,
    required this.reply,
    super.key,
  });
  final Fields note, other;
  final String question, reply;

  @override
  Widget build(BuildContext context) {
    final open = question.isNotEmpty;
    return SingleChildScrollView(
      padding: const EdgeInsets.fromLTRB(22, 18, 22, 20),
      child: Follow(
        open ? 1 : 0,
        ms: 900,
        (context, t) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(height: 120 * (1 - t.clamp(0, 1))),
            Stack(
              clipBehavior: Clip.none,
              children: [
                if (t > 0)
                  Positioned(
                    left: 0,
                    right: 0,
                    top: 0,
                    child: Opacity(
                      opacity: t.clamp(0, 1),
                      child: Transform.rotate(
                        angle: .03 * (1 - t) - .022,
                        child: _sheet(
                          other,
                          const Color(0xffdfe8f4),
                          const Color(0x996fa8ff),
                          t,
                        ),
                      ),
                    ),
                  ),
                Padding(
                  padding: EdgeInsets.only(top: 158 * t.clamp(0, 1.02)),
                  child: Transform.rotate(
                    angle: .014 * t,
                    child: _sheet(
                      note,
                      const Color(0xfff8eedd),
                      const Color(0xb3ffc857),
                      t,
                    ),
                  ),
                ),
                if (t > .02)
                  Positioned.fill(
                    child: IgnorePointer(
                      child: Ambient(
                        seconds: 3,
                        builder: (context, turn, _) =>
                            CustomPaint(painter: _Thread(t, turn)),
                      ),
                    ),
                  ),
              ],
            ),
            if (open) ...[
              const SizedBox(height: 26),
              Reveal(
                question,
                key: ValueKey(question),
                delay: 700,
                style: type(
                  25,
                  book: true,
                  weight: FontWeight.w500,
                  height: 1.24,
                  optical: true,
                ),
              ),
            ],
            if (reply.isNotEmpty) ...[
              const SizedBox(height: 18),
              Entrance(
                child: Row(
                  spacing: 10,
                  children: [
                    const WpGlyph(
                      Icons.check_circle_rounded,
                      size: 22,
                      color: Color(0xff8fe0b5),
                    ),
                    Expanded(
                      child: Text(
                        reply,
                        style: type(16, color: const Color(0xffd9e8df)),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _sheet(Fields f, Color tone, Color marker, double t) {
    final words = f.text('text'), mark = f.text('mark');
    final at = mark.isEmpty ? -1 : words.indexOf(mark);
    final lit = TextStyle(
      backgroundColor: marker.withValues(alpha: marker.a * t.clamp(0, 1)),
    );
    return Paper(
      tone: tone,
      padding: const EdgeInsets.fromLTRB(20, 16, 20, 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          Text(
            f.text('when'),
            style: type(13, color: inkBrown.withValues(alpha: .62)),
          ),
          Text.rich(
            TextSpan(
              style: type(
                20,
                book: true,
                color: inkBrown,
                height: 1.36,
              ).copyWith(fontStyle: FontStyle.italic),
              children: at < 0
                  ? [TextSpan(text: words)]
                  : [
                      TextSpan(text: words.substring(0, at)),
                      TextSpan(text: mark, style: lit),
                      TextSpan(text: words.substring(at + mark.length)),
                    ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Thread extends CustomPainter {
  _Thread(this.t, this.turn);
  final double t, turn;
  @override
  void paint(Canvas canvas, Size size) {
    final from = Offset(size.width - 40, 118);
    final to = Offset(size.width - 64, 206 * t + 62);
    final path = Path()
      ..moveTo(from.dx, from.dy)
      ..cubicTo(
        size.width + 26,
        from.dy + 24,
        size.width + 26,
        to.dy - 30,
        to.dx,
        to.dy,
      );
    final metric = path.computeMetrics().first;
    final reach = ((t - .3) / .7).clamp(0.0, 1.0);
    final line = metric.extractPath(0, metric.length * reach);
    canvas.drawPath(
      line,
      Paint()
        ..color = const Color(0xffff7a59)
        ..style = PaintingStyle.stroke
        ..strokeCap = StrokeCap.round
        ..strokeWidth = 2.6,
    );
    if (reach < 1) return;
    final spot = metric.getTangentForOffset(metric.length * turn)!.position;
    canvas.drawCircle(spot, 7, glowPaint(const Color(0xffffb199), 5));
    canvas.drawCircle(from, 4.5, Paint()..color = const Color(0xffff7a59));
    canvas.drawCircle(to, 4.5, Paint()..color = const Color(0xffff7a59));
  }

  @override
  bool shouldRepaint(_Thread old) => old.t != t || old.turn != turn;
}

class LiveProse extends StatelessWidget {
  const LiveProse({
    required this.text,
    required this.facts,
    required this.chapter,
    super.key,
  });
  final String text;
  final List<Fields> facts;
  final int chapter;

  @override
  Widget build(BuildContext context) {
    final now =
        facts.where((f) => f.whole('chapter') <= chapter).lastOrNull ??
        const {};
    final style = type(
      20,
      book: true,
      color: const Color(0xfff1ebe4),
      height: 1.5,
      optical: true,
    );
    final spans = <InlineSpan>[];
    text.splitMapJoin(
      RegExp(r'\{(\w+)\}'),
      onMatch: (m) {
        final key = m[1]!;
        final value = key == 'chapter' ? '$chapter' : now.text(key, '…');
        spans.add(
          WidgetSpan(
            alignment: PlaceholderAlignment.baseline,
            baseline: TextBaseline.alphabetic,
            child: AnimatedSwitcher(
              duration: motion(context, 420),
              transitionBuilder: (child, shown) => FadeTransition(
                opacity: shown,
                child: SlideTransition(
                  position: Tween(
                    begin: const Offset(0, .5),
                    end: Offset.zero,
                  ).animate(shown),
                  child: child,
                ),
              ),
              child: Text(
                value,
                key: ValueKey(value),
                style: style.copyWith(
                  color: BookTint.of(context).glow,
                  decoration: TextDecoration.underline,
                  decorationStyle: TextDecorationStyle.dotted,
                  decorationColor: BookTint.of(context).accent,
                ),
              ),
            ),
          ),
        );
        return '';
      },
      onNonMatch: (s) {
        spans.add(TextSpan(text: s));
        return '';
      },
    );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 6),
      child: Text.rich(TextSpan(style: style, children: spans)),
    );
  }
}
