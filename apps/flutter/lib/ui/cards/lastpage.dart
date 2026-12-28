import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/quotation.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'source.dart';
import 'world_paint.dart';

class LastPage extends StatefulWidget {
  const LastPage({
    required this.arcs,
    required this.total,
    required this.at,
    required this.choose,
    super.key,
  });
  final List<Fields> arcs;
  final int total, at;
  final ValueChanged<int> choose;
  @override
  State<LastPage> createState() => _LastPageState();
}

class _LastPageState extends State<LastPage> {
  static const high = 330.0;

  void pick(Offset p, double width) {
    var best = 0;
    var gap = double.infinity;
    for (final (i, a) in widget.arcs.indexed) {
      for (final m in _Arcs.arc(
        a,
        widget.total,
        Size(width, high),
      ).computeMetrics()) {
        for (var d = 0.0; d <= m.length; d += 12) {
          final far = (m.getTangentForOffset(d)!.position - p).distance;
          if (far < gap) {
            gap = far;
            best = i;
          }
        }
      }
    }
    Haptics.selection();
    widget.choose(best);
  }

  @override
  Widget build(BuildContext context) {
    final now = widget.arcs.elementAtOrNull(widget.at);
    final tint = BookTint.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        LayoutBuilder(
          builder: (context, box) => GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTapDown: (d) => pick(d.localPosition, box.maxWidth),
            onHorizontalDragUpdate: (d) => pick(d.localPosition, box.maxWidth),
            child: TweenAnimationBuilder<double>(
              tween: Tween(begin: 0, end: 1),
              duration: motion(context, 3600),
              builder: (context, open, _) => Ambient(
                seconds: 5,
                builder: (context, turn, _) => CustomPaint(
                  size: Size(box.maxWidth, high),
                  painter: _Arcs(
                    widget.arcs,
                    widget.total,
                    widget.at,
                    open,
                    turn,
                    tint,
                  ),
                ),
              ),
            ),
          ),
        ),
        const SizedBox(height: 8),
        if (now != null)
          AnimatedSwitcher(
            duration: motion(context, 380),
            child: Column(
              key: ValueKey(widget.at),
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _side(
                  'Chapter ${now.whole('from')}',
                  now.text('before'),
                  SourceKind.notes,
                  now.text('mark'),
                  tint.glow,
                ),
                Padding(
                  padding: const EdgeInsets.only(left: 9),
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: Container(
                      width: 2,
                      height: 20,
                      color: const Color(0x44ffffff),
                    ),
                  ),
                ),
                _side(
                  'Chapter ${now.whole('to')}',
                  now.text('after'),
                  SourceKind.book,
                  null,
                  Colors.white,
                ),
              ],
            ),
          ),
      ],
    );
  }

  Widget _side(
    String chapter,
    String words,
    SourceKind kind,
    String? detail,
    Color dot,
  ) => Row(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 14,
    children: [
      Padding(
        padding: const EdgeInsets.only(top: 4, left: 4),
        child: Container(
          width: 12,
          height: 12,
          decoration: BoxDecoration(shape: BoxShape.circle, color: dot),
        ),
      ),
      Expanded(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 3,
          children: [
            Text(
              chapter,
              style: type(14, weight: FontWeight.w600, color: cardQuiet),
            ),
            Text(words, style: type(20, book: true, height: 1.34)),
            SourceMark(kind, detail: detail),
          ],
        ),
      ),
    ],
  );
}

class _Arcs extends CustomPainter {
  const _Arcs(this.arcs, this.total, this.at, this.open, this.turn, this.tint);
  final List<Fields> arcs;
  final int total, at;
  final double open, turn;
  final BookTint tint;

  static Offset spot(int chapter, int total, Size size) {
    final t = (chapter - .5) / total;
    final page = (t - .5).abs() * 2;
    return Offset(
      14 + (size.width - 28) * t,
      size.height -
          60 -
          15 * math.sin((1 - page) * math.pi) * (page < 1 ? 1 : 0),
    );
  }

  static Path arc(Fields a, int total, Size size) {
    final from = spot(a.whole('from'), total, size);
    final to = spot(a.whole('to'), total, size);
    final lift = math.min(size.height - 96, (to.dx - from.dx) * .98);
    return Path()
      ..moveTo(from.dx, from.dy)
      ..cubicTo(
        from.dx + (to.dx - from.dx) * .12,
        from.dy - lift * 1.3,
        to.dx - (to.dx - from.dx) * .12,
        to.dy - lift * 1.3,
        to.dx,
        to.dy,
      );
  }

  @override
  void paint(Canvas canvas, Size size) {
    final spread = smooth(open * 3);
    final cx = size.width / 2;
    final low = size.height - 12;
    for (final side in [-1.0, 1.0]) {
      for (var i = 5; i >= 0; i--) {
        final reach = (cx - 4) * spread;
        final edge = Path()
          ..moveTo(cx, low - 46 + i * 2.6)
          ..cubicTo(
            cx + side * reach * .3,
            low - 66 + i * 2.8,
            cx + side * reach * .75,
            low - 58 + i * 2.6,
            cx + side * reach,
            low - 44 + i * 2.6,
          )
          ..lineTo(cx + side * reach, low - 8 + i * 1.4)
          ..cubicTo(
            cx + side * reach * .75,
            low - 22 + i * 1.6,
            cx + side * reach * .3,
            low - 30 + i * 1.6,
            cx,
            low - 8 + i * 1.4,
          )
          ..close();
        canvas.drawPath(
          edge,
          Paint()
            ..color = Color.lerp(
              const Color(0xfff6e8cf),
              const Color(0xff8f6b48),
              i / 6,
            )!,
        );
      }
    }
    canvas.drawRect(
      Rect.fromLTWH(cx - 14, low - 58, 28, 54),
      Paint()
        ..shader = const LinearGradient(
          colors: [Color(0x00000000), Color(0x66361f10), Color(0x00000000)],
        ).createShader(Rect.fromLTWH(cx - 14, low - 58, 28, 54)),
    );
    canvas.drawOval(
      Rect.fromCenter(
        center: Offset(cx, low - 58),
        width: size.width * spread,
        height: 120,
      ),
      glowPaint(tint.glow.withValues(alpha: .16 * open), 40),
    );
    for (var i = 0; i < 26; i++) {
      final t = (turn + scatter(i)) % 1;
      canvas.drawCircle(
        Offset(
          size.width * scatter(i + 20) + 8 * wave(turn, scatter(i)),
          low - 60 - t * (size.height - 70),
        ),
        1 + scatter(i + 7),
        Paint()
          ..color = tint.glow.withValues(
            alpha: .5 * math.sin(t * math.pi) * open,
          ),
      );
    }
    for (var layer = 0; layer < 2; layer++) {
      for (final (i, a) in arcs.indexed) {
        final chosen = i == at;
        if (chosen != (layer == 1)) continue;
        final grown = smooth(open * 3.2 - 1 - i * .28);
        if (grown <= 0) continue;
        final m = arc(a, total, size).computeMetrics().first;
        final part = m.extractPath(0, m.length * grown);
        final color = Color.lerp(
          tint.accent,
          const Color(0xffffd08a),
          i / arcs.length,
        )!;
        if (chosen) {
          canvas.drawPath(part, glowPaint(color.withValues(alpha: .8), 9, 10));
        }
        canvas.drawPath(
          part,
          linePaint(
            chosen
                ? Color.lerp(color, Colors.white, .5)!
                : color.withValues(alpha: .55),
            chosen ? 3.6 : 2,
          ),
        );
        if (chosen) {
          canvas.drawCircle(
            m.getTangentForOffset(m.length * ((turn * 2) % 1))!.position,
            5,
            Paint()..color = Colors.white,
          );
        }
        for (final (n, chapter) in [a.whole('from'), a.whole('to')].indexed) {
          if (n == 1 && grown < .98) continue;
          final p = spot(chapter, total, size);
          canvas.drawCircle(
            p,
            chosen ? 6.5 : 4,
            Paint()..color = const Color(0xff8c2a22),
          );
          if (chosen) {
            canvas.drawCircle(p, 3, Paint()..color = Colors.white);
          }
        }
      }
    }
  }

  @override
  bool shouldRepaint(_Arcs old) => true;
}

class ThenNow extends StatelessWidget {
  const ThenNow({
    required this.title,
    required this.then,
    required this.now,
    required this.when,
    required this.verdict,
    super.key,
  });
  final String title, then, now, when, verdict;
  @override
  Widget build(BuildContext context) => CardShell(
    title: title,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        TweenAnimationBuilder<double>(
          tween: Tween(begin: 0, end: 1),
          duration: motion(context, 1500),
          curve: const Interval(.5, 1, curve: Curves.easeInOut),
          builder: (context, t, child) => CustomPaint(
            foregroundPainter: _Strike(verdict == 'changed' ? t : 0),
            child: child,
          ),
          child: Text(
            quotedIn(Localizations.localeOf(context).languageCode, then),
            style: type(
              20,
              book: true,
              color: const Color(0xffaaa3a6),
              height: 1.3,
            ),
          ),
        ),
        Text('You, at $when', style: type(13, color: cardQuiet, height: 1.6)),
        const SizedBox(height: 12),
        Reveal(
          now,
          delay: 900,
          style: type(25, book: true, weight: FontWeight.w500, height: 1.2),
        ),
        if (verdict == 'right') ...[
          const SizedBox(height: 12),
          const Pill(
            'You called it',
            color: Color(0xff7fe0a0),
            icon: Icons.check_rounded,
          ),
        ],
      ],
    ),
  );
}

class _Strike extends CustomPainter {
  const _Strike(this.t);
  final double t;
  @override
  void paint(Canvas canvas, Size size) {
    if (t == 0) return;
    final path = Path()
      ..moveTo(-2, size.height * .56)
      ..cubicTo(
        size.width * .3,
        size.height * .42,
        size.width * .6,
        size.height * .66,
        size.width * .92,
        size.height * .48,
      );
    final m = path.computeMetrics().first;
    canvas.drawPath(
      m.extractPath(0, m.length * t),
      linePaint(const Color(0xffff6a5c), 2.4),
    );
  }

  @override
  bool shouldRepaint(_Strike old) => old.t != t;
}
