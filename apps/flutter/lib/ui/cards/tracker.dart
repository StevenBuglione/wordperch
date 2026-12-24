import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'source.dart';

class Tracker extends StatelessWidget {
  const Tracker({
    required this.name,
    required this.unit,
    required this.hits,
    required this.total,
    required this.place,
    required this.scanned,
    required this.picked,
    required this.pick,
    super.key,
  });
  final String name, unit;
  final List<Fields> hits;
  final int total, place, picked;
  final double scanned;
  final ValueChanged<int> pick;

  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    final found = hits.where((h) => h.number('chapter') <= scanned).length;
    final open = picked < 0 || picked >= found ? null : hits[picked];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Entrance(
          child: LayoutBuilder(
            builder: (context, box) {
              final size = Size.square(box.maxWidth);
              return GestureDetector(
                onTapUp: (d) => _tap(d.localPosition, size, found),
                onPanUpdate: (d) => _tap(d.localPosition, size, found),
                child: TweenAnimationBuilder<double>(
                  tween: Tween(end: scanned),
                  duration: motion(context, 300),
                  builder: (context, now, _) => Ambient(
                    seconds: 10,
                    builder: (context, turn, _) => CustomPaint(
                      size: size,
                      painter: _TrackerPainter(
                        hits: hits,
                        total: total,
                        place: place,
                        scanned: now,
                        picked: picked,
                        turn: turn,
                        tint: tint,
                      ),
                      child: SizedBox.fromSize(
                        size: size,
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            Text(
                              '$found',
                              style: type(
                                92,
                                book: true,
                                weight: FontWeight.w400,
                                height: .95,
                                optical: true,
                              ),
                            ),
                            Text(
                              found == 1 ? unit : '${unit}s',
                              style: type(
                                17,
                                weight: FontWeight.w600,
                                color: tint.glow,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
        const SizedBox(height: 16),
        Center(
          child: Text(
            name,
            textAlign: TextAlign.center,
            style: type(22, weight: FontWeight.w700, tracking: -.5),
          ),
        ),
        const SizedBox(height: 14),
        AnimatedSwitcher(
          duration: motion(context, 320),
          child: SizedBox(
            key: ValueKey(picked),
            height: 132,
            child: open == null
                ? Center(
                    child: Text(
                      scanned < place
                          ? 'Reading Chapter ${scanned.ceil().clamp(1, place)}'
                          : 'Tap a light to see what it found',
                      style: type(16, color: cardQuiet),
                    ),
                  )
                : Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 14),
                    child: Column(
                      spacing: 10,
                      children: [
                        Text(
                          open.text('text'),
                          textAlign: TextAlign.center,
                          style: type(
                            19,
                            book: true,
                            height: 1.36,
                            optical: true,
                          ),
                        ),
                        SourceMark(
                          SourceKind.named(open.text('from', 'book')),
                          detail: 'Chapter ${open.whole('chapter')}',
                        ),
                      ],
                    ),
                  ),
          ),
        ),
      ],
    );
  }

  void _tap(Offset point, Size size, int found) {
    final away = point - size.center(Offset.zero);
    var angle = away.direction + math.pi / 2;
    if (angle < 0) angle += math.pi * 2;
    var best = -1;
    var near = .4;
    for (var i = 0; i < found; i++) {
      final gap = (_angle(hits[i].number('chapter'), total) - angle).abs();
      if (gap < near) {
        near = gap;
        best = i;
      }
    }
    if (best < 0 || best == picked) return;
    Haptics.selection();
    pick(best);
  }
}

double _angle(double chapter, int total) =>
    (chapter - .5) / total * math.pi * 2;

class _TrackerPainter extends CustomPainter {
  _TrackerPainter({
    required this.hits,
    required this.total,
    required this.place,
    required this.scanned,
    required this.picked,
    required this.turn,
    required this.tint,
  });
  final List<Fields> hits;
  final int total, place, picked;
  final double scanned, turn;
  final BookTint tint;

  @override
  void paint(Canvas canvas, Size size) {
    final c = size.center(Offset.zero);
    final r = size.width / 2 - 8;
    canvas
      ..drawCircle(
        c,
        r,
        Paint()
          ..shader = ui.Gradient.sweep(
            c,
            [
              const Color(0xff4c4650),
              const Color(0xff1f1b22),
              const Color(0xff6b626c),
              const Color(0xff1d1920),
              const Color(0xff4c4650),
            ],
            [0, .3, .52, .8, 1],
          ),
      )
      ..drawCircle(c, r - 5, Paint()..color = const Color(0xff0c0a0e))
      ..drawCircle(
        c,
        r - 6,
        Paint()
          ..shader = ui.Gradient.radial(c.translate(0, -r * .4), r * 1.5, [
            tint.deep,
            const Color(0xff0c0a0e),
          ]),
      );
    for (var i = 0; i < total * 4; i++) {
      final angle = i / (total * 4) * math.pi * 2 - math.pi / 2;
      final major = i % 4 == 0;
      final read = i / 4 <= scanned;
      canvas.drawLine(
        c + Offset.fromDirection(angle, r - 14),
        c + Offset.fromDirection(angle, r - (major ? 27 : 20)),
        Paint()
          ..strokeWidth = major ? 2 : 1
          ..color = Colors.white.withValues(
            alpha: read
                ? major
                      ? .85
                      : .38
                : .13,
          ),
      );
    }
    final hand = scanned / total * math.pi * 2 - math.pi / 2;
    canvas.drawPath(
      Path()
        ..moveTo(c.dx, c.dy)
        ..arcTo(
          Rect.fromCircle(center: c, radius: r - 30),
          hand - .7,
          .7,
          false,
        )
        ..close(),
      Paint()
        ..shader = ui.Gradient.sweep(
          c,
          [
            tint.accent.withValues(alpha: 0),
            tint.accent.withValues(alpha: .26),
          ],
          const [0, 1],
          TileMode.clamp,
          hand - .7,
          hand,
        ),
    );
    canvas.drawLine(
      c + Offset.fromDirection(hand, r * .4),
      c + Offset.fromDirection(hand, r - 12),
      Paint()
        ..strokeWidth = 2.4
        ..strokeCap = StrokeCap.round
        ..color = tint.accent,
    );
    for (final (i, hit) in hits.indexed) {
      final chapter = hit.number('chapter');
      if (chapter > scanned) continue;
      final angle = _angle(chapter, total) - math.pi / 2;
      final fresh = (1 - (scanned - chapter) / 1.5).clamp(0.0, 1.0);
      final chosen = i == picked;
      final at = c + Offset.fromDirection(angle, r - 46);
      final reach =
          (chosen ? 25 : 14) + fresh * 26 + 2 * wave(turn * 3, i * .2);
      canvas
        ..drawCircle(
          at,
          reach,
          Paint()
            ..shader = ui.Gradient.radial(at, reach, [
              tint.glow.withValues(alpha: .8),
              tint.accent.withValues(alpha: 0),
            ]),
        )
        ..drawCircle(at, chosen ? 7.5 : 5, Paint()..color = Colors.white);
      if (chosen) {
        canvas.drawLine(
          at,
          c + Offset.fromDirection(angle, r * .46),
          Paint()
            ..strokeWidth = 1.4
            ..color = Colors.white.withValues(alpha: .7),
        );
      }
    }
    canvas.drawArc(
      Rect.fromCircle(center: c, radius: r - 9),
      -2.4,
      1.1,
      false,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 2
        ..strokeCap = StrokeCap.round
        ..color = const Color(0x30ffffff),
    );
  }

  @override
  bool shouldRepaint(_TrackerPainter old) => true;
}
