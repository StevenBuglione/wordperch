import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../domain/edge_layout.dart';
import 'edge_cover.dart';
import 'glide.dart';
import 'look.dart';

class EdgeGeometry {
  EdgeGeometry({
    required this.layout,
    required this.size,
    required this.left,
    required this.open,
    required this.at,
    required this.parted,
    this.lens,
  }) {
    final count = layout.slices.length;
    final gap = open * parted + (lens == null ? 0 : lensed);
    final apart = between * (1 - open * .6);
    final room =
        size.height -
        board * 2 -
        14 -
        rest -
        apart * (layout.starts.length - 1) -
        gap;
    pitch = room / count;
    final near = [
      for (var i = 0; i < count; i++)
        1 + open * 2.2 * math.exp(-(i - at).abs() / 3.2),
    ];
    final share = room / near.fold(0, (sum, much) => sum + much);
    group = math.max(1, (3.2 / math.max(.1, share)).ceil());
    var y = board + 7.0;
    var chapter = 0;
    for (var i = 0; i < count; i++) {
      if (chapter + 1 < layout.starts.length &&
          i == layout.starts[chapter + 1]) {
        chapter++;
        y += apart;
      }
      if (open > 0 && i == at.round()) {
        gapTop = y;
        y += open * parted;
      }
      if (lens == i) {
        gapTop = y;
        y += lensed;
      }
      final own = share * near[i];
      ys.add(y + own / 2);
      y += own;
    }
    place = y + 5;
  }
  static const board = 5.0, between = 7.0, lensed = 62.0;
  static const inset = 34.0;
  final EdgeLayout layout;
  final Size size;
  final double left, open, at, parted;
  final int? lens;
  final ys = <double>[];
  late final double pitch;
  double gapTop = 0, place = 0;

  late final int group;

  double get rest =>
      left <= 0 ? 0 : (46 + 40 * left.clamp(0, 1)) * (1 - open * .55);

  double shown(int i) => i % group == 0 || (i - at).abs() < 5 ? 1 : 1 - open;

  double much(int i, double Function(int) of) {
    if (open <= 0 || group == 1 || (i - at).abs() < 5) return of(i);
    var most = of(i);
    for (var k = i + 1; k < i + group && k < ys.length; k++) {
      most = math.max(most, of(k));
    }
    return of(i) + (most - of(i)) * open;
  }

  int nearest(double y) {
    var best = 0;
    for (var i = 1; i < ys.length; i++) {
      if ((ys[i] - y).abs() < (ys[best] - y).abs()) best = i;
    }
    return best;
  }
}

class EdgePainter extends CustomPainter {
  EdgePainter(
    this.g,
    this.glide,
    this.look,
    this.arrival, {
    required this.start,
    required this.here,
    this.reading,
    this.scan = 0,
  });
  final EdgeGeometry g;
  final Glide<Object> glide;
  final StageLook look;
  final double arrival, scan;
  final int? reading;
  final Rect start;
  final String here;

  static double _between(double a, double b, double t) => a + (b - a) * t;

  @override
  void paint(Canvas canvas, Size size) {
    final spread = EdgeCover.fan(arrival);
    final from = Offset(start.center.dx, start.bottom - EdgeGeometry.board);
    final thick = 10 + 26 * EdgeCover.tilt(arrival);
    double fan(double y) {
      final closed = from.dy + y / size.height * thick;
      return closed + (y - closed) * spread;
    }

    final x1 = _between(
      from.dx + start.width / 2,
      size.width - StageLook.margin,
      spread,
    );
    final x0 = _between(
      from.dx - start.width / 2,
      StageLook.margin + EdgeGeometry.inset,
      spread,
    );
    final width = x1 - x0;
    final seen = Curves.easeOut.transform(((arrival - .05) * 5).clamp(0, 1));

    final board = Paint()
      ..shader = ui.Gradient.linear(Offset(x0, 0), Offset(x1, 0), [
        look.second.withValues(alpha: .85 * seen),
        look.first.withValues(alpha: .85 * seen),
      ]);
    void cover(double y) => canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromLTWH(x0 - 4, y, width + 8, EdgeGeometry.board),
        const Radius.circular(2.5),
      ),
      board,
    );
    cover(fan(0));
    cover(fan(size.height - EdgeGeometry.board));

    final fine = _between(
      math.min(StageLook.stroke, g.pitch * .42 * (.4 + .6 * spread)),
      1,
      g.open,
    );
    final page = Paint()
      ..strokeWidth = fine
      ..strokeCap = StrokeCap.round;
    final faint = look.paper ? .2 : .15;
    final dim = 1 - .55 * g.open;
    for (final (i, y) in g.ys.indexed) {
      final line = fan(y);
      final slice = g.layout.slices[i];
      final under = slice.chapter == reading
          ? .16 +
                .5 *
                    math.exp(-math.pow((slice.from - scan * 1.4 + .2) * 4.2, 2))
          : 0.0;
      canvas.drawLine(
        Offset(x0, line),
        Offset(x1, line),
        page
          ..color = look.ink.withValues(
            alpha: (faint + under) * seen * g.shown(i),
          ),
      );
    }

    if (g.left > 0) {
      final from = g.place + 15;
      final until = size.height - EdgeGeometry.board - 7;
      final count = math.max(4, ((until - from) / 3.4).floor());
      for (var i = 0; i <= count; i++) {
        final y = fan(from + (until - from) * i / count);
        canvas.drawLine(
          Offset(x0, y),
          Offset(x1, y),
          page..color = look.ink.withValues(alpha: faint * .56 * seen),
        );
      }
    }

    final middleX = x0 + width / 2;
    for (var i = 0; i < g.ys.length; i++) {
      final y = fan(g.ys[i]);
      if (g.shown(i) <= .01) continue;
      final a = g.much(i, (k) => glide.of((0, k)));
      final b = g.much(i, (k) => glide.of((1, k)));
      final both = g.much(i, (k) => glide.of((2, k)));
      final near = g.open > 0
          ? 1 - ((i - g.at).abs() / 5).clamp(0.0, 1.0)
          : 0.0;
      final strength = (dim + (1 - dim) * near) * g.shown(i);
      if (both > .02) {
        final reach = width / 2 * both;
        canvas.drawLine(
          Offset(middleX - reach, y),
          Offset(middleX + reach, y),
          Paint()
            ..strokeWidth = fine + math.min(both, g.pitch * .2) * (1 - g.open)
            ..strokeCap = StrokeCap.round
            ..shader = ui.Gradient.linear(
              Offset(x0, y),
              Offset(x1, y),
              [
                look.first.withValues(alpha: strength),
                look.ink.withValues(alpha: strength),
                look.second.withValues(alpha: strength),
              ],
              const [0, .5, 1],
            ),
        );
      }
      if (a * (1 - both) > .01) {
        canvas.drawLine(
          Offset(x0, y),
          Offset(x0 + width * a, y),
          page..color = look.first.withValues(alpha: strength),
        );
      }
      if (b * (1 - both) > .01) {
        canvas.drawLine(
          Offset(x1 - width * b, y),
          Offset(x1, y),
          page..color = look.second.withValues(alpha: strength),
        );
      }
    }

    final words = ((arrival - .55) / .45).clamp(0.0, 1.0);
    if (words <= 0) return;
    void write(String label, TextStyle style, Offset at, {bool end = false}) {
      final painter = TextPainter(
        text: TextSpan(text: label, style: style),
        textDirection: TextDirection.ltr,
        maxLines: 1,
      )..layout();
      painter
        ..paint(
          canvas,
          at - Offset(end ? painter.width : 0, painter.height / 2),
        )
        ..dispose();
    }

    final opened = g.open > 0 ? g.layout.slices[g.at.round()].chapter : null;
    for (final (i, chapter) in g.layout.chapters.indexed) {
      if (chapter.number == opened) {
        write(
          '${chapter.number}',
          look.small(look.ink.withValues(alpha: words * g.open)),
          Offset(StageLook.margin, g.gapTop + g.parted * g.open / 2),
        );
      }
      if (g.open >= 1) continue;
      final start = g.layout.starts[i];
      final last = i + 1 < g.layout.starts.length
          ? g.layout.starts[i + 1]
          : g.ys.length;
      if ((last - start) * g.pitch < 13) continue;
      write(
        '${chapter.number}',
        look.small(look.quiet.withValues(alpha: words * (1 - g.open))),
        Offset(StageLook.margin, fan(g.ys[start]) + 2),
      );
    }
    if (g.left > 0) {
      final y = fan(g.place);
      canvas.drawLine(
        Offset(x0, y),
        Offset(x1, y),
        page..color = look.ink.withValues(alpha: words),
      );
      canvas.drawCircle(
        Offset(x0, y),
        4.5,
        Paint()..color = look.ink.withValues(alpha: words),
      );
      final label = TextPainter(
        text: TextSpan(
          text: here,
          style: look.small(look.ink.withValues(alpha: words)),
        ),
        textDirection: TextDirection.ltr,
      )..layout();
      canvas.drawRect(
        Rect.fromCenter(
          center: Offset(x1 - label.width / 2 - 2, y),
          width: label.width + 20,
          height: 4,
        ),
        Paint()..color = look.canvas,
      );
      label
        ..paint(canvas, Offset(x1 - label.width, y - label.height / 2))
        ..dispose();
    }
  }

  @override
  bool shouldRepaint(EdgePainter old) => true;
}
