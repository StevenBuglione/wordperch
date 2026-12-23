import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import '../../ui/wp_symbol.dart';

enum Mark {
  note([
    'M9 18V5l12-2v13',
    'M3 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0',
    'M15 16a3 3 0 1 0 6 0a3 3 0 1 0 -6 0',
  ]),
  noNote([
    'M9 18v-9',
    'M9 5l12-2v13',
    'M3 18a3 3 0 1 0 6 0a3 3 0 1 0 -6 0',
    'M18 13a3 3 0 0 1 3 3',
    'M3 3l18 18',
  ]),
  speaker([
    'M6 2h12a2 2 0 0 1 2 2v16a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-16a2 2 0 0 1 2 -2z',
    'M8 14a4 4 0 1 0 8 0a4 4 0 1 0 -8 0',
    'M12 6h.01',
  ]),
  soft(['M11 5 6 9H3v6h3l5 4z']),
  loud([
    'M11 5 6 9H3v6h3l5 4z',
    'M15.5 8.5a5 5 0 0 1 0 7',
    'M19 5a10 10 0 0 1 0 14',
  ]);

  const Mark(this.commands);
  final List<String> commands;
}

class MarkGlyph extends StatelessWidget {
  const MarkGlyph(this.mark, {this.size = 22, this.color, super.key});
  final Mark mark;
  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) => Center(
    widthFactor: 1,
    heightFactor: 1,
    child: CustomPaint(
      size: Size.square(size),
      painter: _MarkPainter(mark, color ?? Tones.of(context).ink),
    ),
  );
}

class _MarkPainter extends CustomPainter {
  const _MarkPainter(this.mark, this.color);
  final Mark mark;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.scale(size.width / 24);
    canvas.drawPath(
      decodeVector(mark.commands),
      Paint()
        ..color = color
        ..style = PaintingStyle.stroke
        ..strokeCap = StrokeCap.round
        ..strokeJoin = StrokeJoin.round
        ..strokeWidth = 2,
    );
  }

  @override
  bool shouldRepaint(_MarkPainter old) =>
      old.mark != mark || old.color != color;
}
