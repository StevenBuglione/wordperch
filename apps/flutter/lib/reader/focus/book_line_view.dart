import 'dart:math' as math;
import 'dart:ui' show clampDouble, lerpDouble;

import 'package:flutter/rendering.dart';

import '../../domain/book_line.dart';

class BookLinePainter extends CustomPainter {
  const BookLinePainter(
    this.line, {
    required this.section,
    required this.read,
    required this.wide,
    required this.ink,
    this.coming = -1,
    this.next = 0,
  });
  final BookLine line;
  final int section, coming;
  final double read, wide, next;
  final Color ink;

  static const thin = 3.0, thick = 5.0;

  @override
  void paint(Canvas canvas, Size size) {
    final count = line.spans.length;
    final gap = math.min(4.0, size.width / count * .34) * math.min(1, wide * 3);
    final height = lerpDouble(thin, thick, wide)!;
    final top = (size.height - height) / 2;
    final corner = Radius.circular(height / 2);
    canvas.save();
    canvas.clipRect(Offset.zero & size);
    for (var i = 0; i < count; i++) {
      final span = line.place(i, section, wide);
      final left = span.start * size.width + (i == 0 ? 0 : gap / 2);
      final right = span.end * size.width - (i == count - 1 ? 0 : gap / 2);
      if (right < 0 || left > size.width) continue;
      final box = Rect.fromLTRB(
        left,
        top,
        math.max(right, left + 1.5),
        top + height,
      );
      final glow = i == coming ? next : 0.0;
      canvas.drawRRect(
        RRect.fromRectAndRadius(box, corner),
        Paint()..color = ink.withValues(alpha: .2 + .26 * glow),
      );
      final filled = i < section
          ? 1.0
          : i == section
          ? clampDouble(read, 0, 1)
          : 0.0;
      if (filled <= 0) continue;
      canvas.save();
      canvas.clipRRect(RRect.fromRectAndRadius(box, corner));
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(box.left, top, box.width * filled, height),
          corner,
        ),
        Paint()..color = ink,
      );
      canvas.restore();
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(BookLinePainter old) =>
      old.line != line ||
      old.section != section ||
      old.coming != coming ||
      old.read != read ||
      old.wide != wide ||
      old.next != next ||
      old.ink != ink;
}
