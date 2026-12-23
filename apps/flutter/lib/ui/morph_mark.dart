import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

enum MorphShape { live, send, stop }

typedef _Stroke = ({Offset a, Offset b, Offset c});

class MorphMark extends StatelessWidget {
  const MorphMark(this.from, this.to, this.progress, this.color, {super.key});
  final MorphShape from, to;
  final double progress;
  final Color color;

  @override
  Widget build(BuildContext context) => CustomPaint(
    size: const Size.square(24),
    painter: _MorphPainter(from, to, progress, color),
  );
}

class _MorphPainter extends CustomPainter {
  const _MorphPainter(this.from, this.to, this.progress, this.color);
  final MorphShape from, to;
  final double progress;
  final Color color;

  static const _count = 5;
  static final _shapes = <MorphShape, List<_Stroke>>{
    MorphShape.live: [
      _page(-1, 18.6, 9),
      _page(-1, 13, 6.3),
      (
        a: const Offset(9.2, 7),
        b: const Offset(12, 9.2),
        c: const Offset(14.8, 7),
      ),
      _page(1, 13, 6.3),
      _page(1, 18.6, 9),
    ],
    MorphShape.send: [
      _line(5.9, 11.2, 12, 5.1),
      _line(12, 5.1, 12, 19),
      _line(12, 5.1, 12, 19),
      _line(12, 5.1, 12, 19),
      _line(18.1, 11.2, 12, 5.1),
    ],
    MorphShape.stop: [
      for (var i = 0; i < _count; i++)
        _line(8.1, 8.1 + i * 1.95, 15.9, 8.1 + i * 1.95),
    ],
  };
  static const _weights = {
    MorphShape.live: 1.8,
    MorphShape.send: 2.2,
    MorphShape.stop: 2.6,
  };

  static _Stroke _line(double ax, double ay, double cx, double cy) => (
    a: Offset(ax, ay),
    b: Offset((ax + cx) / 2, (ay + cy) / 2),
    c: Offset(cx, cy),
  );

  static _Stroke _page(double side, double spine, double reach) => (
    a: Offset(12, spine),
    b: Offset(12 + side * reach * .42, spine - reach * .56),
    c: Offset(12 + side * reach, spine - reach * .3),
  );

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    final before = _shapes[from]!, after = _shapes[to]!;
    final paint = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round
      ..strokeWidth = ui.lerpDouble(_weights[from], _weights[to], progress)!;
    for (var i = 0; i < _count; i++) {
      final a = Offset.lerp(before[i].a, after[i].a, progress)!;
      final b = Offset.lerp(before[i].b, after[i].b, progress)!;
      final c = Offset.lerp(before[i].c, after[i].c, progress)!;
      canvas.drawPath(
        Path()
          ..moveTo(a.dx, a.dy)
          ..quadraticBezierTo(b.dx, b.dy, c.dx, c.dy),
        paint,
      );
    }
  }

  @override
  bool shouldRepaint(_MorphPainter old) =>
      old.from != from ||
      old.to != to ||
      old.progress != progress ||
      old.color != color;
}
