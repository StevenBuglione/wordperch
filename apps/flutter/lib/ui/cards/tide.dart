import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';

class Tide extends StatelessWidget {
  const Tide({
    required this.beats,
    required this.chapter,
    required this.place,
    required this.move,
    this.title = 'The tension so far',
    this.low = 'Calm',
    this.high = 'Dread',
    super.key,
  });
  final List<Beat> beats;
  final int chapter, place;
  final ValueChanged<int> move;
  final String title, low, high;

  @override
  Widget build(BuildContext context) {
    if (beats.isEmpty) return const SizedBox.shrink();
    final beat = beats.lastWhere(
      (b) => b.chapter <= chapter,
      orElse: () => beats.first,
    );
    final last = beats.last.chapter;
    return CardShell(
      title: title,
      detail: 'Drag along the curve',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          LayoutBuilder(
            builder: (context, box) {
              void pick(Offset at) {
                final next = (at.dx / box.maxWidth * (last - 1) + 1)
                    .round()
                    .clamp(1, place);
                if (next == chapter) return;
                Haptics.selection();
                move(next);
              }

              return GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTapDown: (d) => pick(d.localPosition),
                onHorizontalDragUpdate: (d) => pick(d.localPosition),
                child: TweenAnimationBuilder<double>(
                  tween: Tween(end: chapter.toDouble()),
                  duration: motion(context, 300),
                  curve: curve,
                  builder: (context, at, _) => CustomPaint(
                    size: Size(box.maxWidth, 158),
                    painter: _TidePainter(
                      beats,
                      at,
                      place,
                      last,
                      BookTint.of(context),
                      low,
                      high,
                    ),
                  ),
                ),
              );
            },
          ),
          const SizedBox(height: 12),
          AnimatedSwitcher(
            duration: motion(context, 240),
            layoutBuilder: (current, previous) => Stack(
              alignment: Alignment.topLeft,
              children: [...previous, ?current],
            ),
            child: SizedBox(
              key: ValueKey(beat.chapter),
              height: 66,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 3,
                children: [
                  Text(
                    'Chapter ${beat.chapter} · ${beat.title}',
                    style: type(
                      15.5,
                      weight: FontWeight.w600,
                      color: cardInk,
                      tracking: -.1,
                    ),
                  ),
                  Text(
                    beat.note,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: type(14.5, color: cardQuiet, height: 1.34),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _TidePainter extends CustomPainter {
  _TidePainter(
    this.beats,
    this.at,
    this.place,
    this.last,
    this.tint,
    this.low,
    this.high,
  );
  final List<Beat> beats;
  final double at;
  final int place, last;
  final BookTint tint;
  final String low, high;

  @override
  void paint(Canvas canvas, Size size) {
    const top = 14.0;
    final floor = size.height - 20;
    double x(num chapter) => (chapter - 1) / (last - 1) * size.width;
    double y(double level) => floor - level * (floor - top);
    final points = [for (final b in beats) Offset(x(b.chapter), y(b.level))];
    final line = Path()..moveTo(points.first.dx, points.first.dy);
    for (var i = 0; i < points.length - 1; i++) {
      final a = points[i], b = points[i + 1];
      final mid = (a.dx + b.dx) / 2;
      line.cubicTo(mid, a.dy, mid, b.dy, b.dx, b.dy);
    }
    final edge = x(place) + 4;
    final area = Path.from(line)
      ..lineTo(points.last.dx, floor)
      ..lineTo(0, floor)
      ..close();
    canvas.save();
    canvas.clipRect(Rect.fromLTRB(0, 0, edge, size.height));
    canvas.drawPath(
      area,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            tint.accent.withValues(alpha: .55),
            tint.accent.withValues(alpha: .02),
          ],
        ).createShader(Offset.zero & size),
    );
    final ink = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3
      ..strokeCap = StrokeCap.round
      ..shader = LinearGradient(
        begin: Alignment.bottomCenter,
        end: Alignment.topCenter,
        colors: [const Color(0xff8fa8ff), tint.glow, tint.accent],
      ).createShader(Rect.fromLTRB(0, top, size.width, floor));
    canvas.drawPath(line, ink);
    canvas.restore();

    final mist = Rect.fromLTRB(edge, 0, size.width, floor);
    final rule = Paint()
      ..color = const Color(0x24ffffff)
      ..strokeWidth = 1.2
      ..strokeCap = StrokeCap.round;
    for (var i = edge + 8; i < size.width; i += 7) {
      final h = 5.0 + ((i * 13) % 9);
      canvas.drawLine(
        Offset(i, floor - 26 - h),
        Offset(i, floor - 26 + h),
        rule,
      );
    }
    _write(canvas, 'Ahead', mist.center.dx, floor - 62, center: true);

    canvas.drawLine(
      Offset(0, floor),
      Offset(size.width, floor),
      Paint()..color = cardLine,
    );
    _write(canvas, high, 0, 0);
    _write(canvas, low, 0, floor - 16);
    _write(canvas, '1', 0, floor + 5);
    _write(canvas, '$last', size.width, floor + 5, end: true);
    _write(canvas, 'You’re here', x(place), floor + 5, center: true);

    final cursorX = x(at);
    var cursor = Offset(cursorX, floor);
    for (final m in line.computeMetrics()) {
      var lo = 0.0, hi = m.length;
      for (var i = 0; i < 18; i++) {
        final mid = (lo + hi) / 2;
        final p = m.getTangentForOffset(mid)!.position;
        p.dx < cursorX ? lo = mid : hi = mid;
      }
      cursor = m.getTangentForOffset(lo)!.position;
    }
    canvas.drawLine(
      Offset(cursor.dx, cursor.dy + 8),
      Offset(cursor.dx, floor),
      Paint()
        ..color = const Color(0x66ffffff)
        ..strokeWidth = 1,
    );
    canvas.drawCircle(
      cursor,
      15,
      Paint()
        ..color = tint.accent.withValues(alpha: .35)
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 9),
    );
    canvas.drawCircle(cursor, 8, Paint()..color = Colors.white);
    canvas.drawCircle(cursor, 4.6, Paint()..color = tint.accent);
  }

  void _write(
    Canvas canvas,
    String words,
    double x,
    double y, {
    bool center = false,
    bool end = false,
  }) {
    final painter = TextPainter(
      text: TextSpan(
        text: words,
        style: type(11, color: cardQuiet, weight: FontWeight.w500, height: 1.2),
      ),
      textDirection: ui.TextDirection.ltr,
    )..layout();
    final shift = center
        ? painter.width / 2
        : end
        ? painter.width
        : 0;
    painter.paint(canvas, Offset(x - shift, y));
  }

  @override
  bool shouldRepaint(_TidePainter old) =>
      old.at != at || old.place != place || old.beats != beats;
}
