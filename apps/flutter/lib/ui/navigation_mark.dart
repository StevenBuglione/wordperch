import 'package:flutter/material.dart';
import 'wp_glyph.dart';
import 'wp_symbol.dart';

class NavigationMark extends StatelessWidget {
  const NavigationMark(this.icon, this.color, this.size, {super.key});
  final IconData icon;
  final Color color;
  final double size;

  static final _marks = <IconData, Path>{
    Icons.home_outlined: decodeVector([
      'M2.1 10.75c0-.83.34-1.52 1.03-2.07L10.46 2.6a2.42 2.42 0 0 1 3.08 0l7.33 6.08c.69.55 1.03 1.24 1.03 2.07v9.14c0 1.4-.76 2.15-2.1 2.15h-3.97c-.86 0-1.28-.43-1.28-1.27v-5.42c0-.86-.48-1.31-1.27-1.31h-2.56c-.79 0-1.27.45-1.27 1.31v5.42c0 .84-.42 1.27-1.28 1.27H4.2c-1.34 0-2.1-.75-2.1-2.15Z',
    ]),
    Icons.auto_stories_outlined:
        decodeVector([
            'M7.3 2h4.3q1.08 0 1.08 1.08v17.84q0 1.08-1.08 1.08H7.3q-1.08 0-1.08-1.08V3.08Q6.22 2 7.3 2ZM7.5 5.4v1.25h3.9V5.4zm0 12v1.25h3.9V17.4z',
          ])
          ..fillType = PathFillType.evenOdd
          ..addRRect(
            RRect.fromLTRBR(.65, 2, 4.95, 22, const Radius.circular(1.08)),
          )
          ..addPath(
            (Path()..addRRect(
                  RRect.fromLTRBR(
                    0,
                    0,
                    5.35,
                    19.65,
                    const Radius.circular(1.18),
                  ),
                ))
                .transform(Matrix4.rotationZ(-.245).storage),
            const Offset(13.55, 3),
          ),
    Icons.chat_bubble_outline_rounded: decodeVector([
      'M16 5.7c5.1.75 7.8 4.1 7.8 8 0 2.12-1.02 4.3-2.79 5.6.16 1 .65 1.76 1.2 2.55.34.5-.08.94-.7.81a10.8 10.8 0 0 1-4.36-1.98c-2.8.66-5.8.32-8.11-1.35 5.67-.43 10.13-4.24 10.13-9.21 0-1.42-.5-2.85-1.17-3.97Z',
      'M9.33 1.7C4.1 1.7.2 5.17.2 9.45c0 2.37 1.18 4.35 3.12 5.85-.06.8-.42 1.42-1.16 2.5-.27.44.03.88.62.76 1.55-.29 2.95-.9 4.22-1.86.72.15 1.54.24 2.33.24 4.9 0 8.71-3.25 8.71-7.49 0-4.42-3.81-7.75-8.71-7.75ZM4.87 8.15a1.19 1.19 0 1 0 .02 0Zm4.25 0a1.19 1.19 0 1 0 .02 0Zm4.25 0a1.19 1.19 0 1 0 .02 0Z',
    ])..fillType = PathFillType.evenOdd,
    Icons.edit_note_rounded: decodeVector([
      'M5.8 1.3h12.4q3 0 3 3v15.4q0 3-3 3H5.8q-2.35 0-2.35-2.4V3.7q0-2.4 2.35-2.4Zm.39 1.08v19.2h1.4V2.38ZM12 1.28v9.9l2.81-2.26 2.81 2.26v-9.9Z',
    ])..fillType = PathFillType.evenOdd,
  };

  @override
  Widget build(BuildContext context) {
    final path = _marks[icon];
    return path == null
        ? WpGlyph(icon, size: size, color: color)
        : CustomPaint(
            size: Size.square(size),
            painter: _MarkPainter(path, color),
          );
  }
}

class _MarkPainter extends CustomPainter {
  const _MarkPainter(this.path, this.color);
  final Path path;
  final Color color;
  @override
  void paint(Canvas canvas, Size size) {
    canvas.save();
    canvas.scale(size.width / 24);
    canvas.drawPath(path, Paint()..color = color);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_MarkPainter old) =>
      old.color != color || old.path != path;
}
