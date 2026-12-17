import 'package:flutter/material.dart';
import '../kit.dart';
import 'wp_symbol.dart';

/// Original role illustrations from the reference Playground's PersonBadge.
/// These describe known roles, never an inferred likeness.
enum StoryMark {
  quill(
    'Author',
    'M5 27 Q11 18 20 11 M9 22 C6 14 14 6 27 4 L24 12 L20 14 L23 14 C21 19 16 22 9 22',
    'M11 18 L12 13 M15 16 L19 16 M15 13 L16 10 M13 26 Q21 24 26 26',
  ),
  compass(
    'Map reader',
    'M16 3 L18.6 13.4 L29 16 L18.6 18.6 L16 29 L13.4 18.6 L3 16 L13.4 13.4 Z M6.5 13 A10 10 0 0 1 13 6.5 M19 6.5 A10 10 0 0 1 25.5 13 M25.5 19 A10 10 0 0 1 19 25.5 M13 25.5 A10 10 0 0 1 6.5 19',
    'M9 9 L12 12 M23 9 L20 12 M23 23 L20 20 M9 23 L12 20 M16 5 V27 M5 16 H27',
  ),
  arch(
    'Gatekeeper',
    'M6 22 V14 A10 10 0 0 1 26 14 V22 M10 22 V14 A6 6 0 0 1 22 14 V22 M4 23 Q8 21 12 23 T20 23 T28 23 M7 27 Q10 26 13 27 T20 27 T25 27',
    'M5 14 H11 M21 14 H27 M16 4 V8 M9 7 L12 10 M23 7 L20 10 M13 11 V21 M19 11 V21 M11 16 H21',
  ),
  map(
    'Mapmaker',
    'M4 9 L12 5 L20 9 L28 5 L28 23 L20 27 L12 23 L4 27 Z M12 5 V23 M20 9 V27',
    'M7 21 C7 15 14 18 16 14 S21 15 25 10 M7 12 L10 11 M23 21 L26 19 M23 18 L26 22',
  ),
  book(
    'Character',
    'M16 9 Q11 5 4 7 V24 Q11 22 16 26 Q21 22 28 24 V7 Q21 5 16 9 V26',
    'M8 12 L12 13 M24 12 L20 13',
  );

  const StoryMark(this.role, this._outline, this._detail);
  final String role, _outline, _detail;

  static StoryMark from(String? mark) =>
      values.where((value) => value.name == mark).firstOrNull ?? book;
}

/// Names and actions belong to the enclosing control, outside the artwork.
class PersonBadge extends StatelessWidget {
  const PersonBadge(this.mark, this.diameter, {super.key});
  final StoryMark mark;
  final double diameter;

  @override
  Widget build(BuildContext context) => CustomPaint(
    size: Size.square(diameter),
    painter: _BadgePainter(
      mark,
      Theme.of(context).brightness == Brightness.dark,
    ),
  );
}

class _BadgePainter extends CustomPainter {
  const _BadgePainter(this.mark, this.dark);
  final StoryMark mark;
  final bool dark;
  static final _paths = <StoryMark, (Path, Path)>{};

  @override
  void paint(Canvas canvas, Size size) {
    final (outline, detail) = _paths.putIfAbsent(
      mark,
      () => (decodeVector([mark._outline]), decodeVector([mark._detail])),
    );
    final tint = mark == StoryMark.quill ? gold : white;
    Color wash(double opacity) => tint.withValues(alpha: opacity);
    final d = size.shortestSide;
    final center = size.center(Offset.zero);
    final bounds = Rect.fromCircle(center: center, radius: d / 2);
    canvas.drawCircle(
      center,
      d / 2,
      Paint()
        ..shader = RadialGradient(
          center: const Alignment(-.32, -1),
          radius: 1,
          colors: [wash(dark ? .20 : .13), wash(.035), wash(.10)],
        ).createShader(bounds),
    );
    canvas.drawCircle(
      center,
      (d - 1) / 2,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1
        ..shader = LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [wash(.64), wash(.09), wash(.36)],
        ).createShader(bounds),
    );
    final unit = d / 52;
    final stroke = (1.1 / unit).clamp(1.45, double.infinity);
    canvas.save();
    canvas.translate(center.dx, center.dy);
    canvas.scale(unit);
    canvas.translate(-16, -16);
    canvas.drawPath(
      outline,
      Paint()
        ..style = PaintingStyle.stroke
        ..color = tint
        ..strokeWidth = stroke
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round,
    );
    canvas.drawPath(
      detail,
      Paint()
        ..style = PaintingStyle.stroke
        ..color = wash(.86)
        ..strokeWidth = stroke * .77
        ..strokeCap = StrokeCap.round,
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(_BadgePainter old) => old.mark != mark || old.dark != dark;
}
