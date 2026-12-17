import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'package:qr/qr.dart';

/// A four-module quiet area and integer device pixels keep the edges
/// of adjacent squares aligned at non-integer browser zoom levels.
class ScanCode extends StatelessWidget {
  const ScanCode(this.url, this.label, {super.key, this.side = 200});
  final String url, label;
  final double side;
  @override
  Widget build(BuildContext context) {
    if (url.length > 2048) return const SizedBox.shrink();
    return Semantics(
      label: label,
      image: true,
      child: RepaintBoundary(
        child: CustomPaint(
          size: Size.square(side),
          painter: _Matrix(url, MediaQuery.devicePixelRatioOf(context)),
        ),
      ),
    );
  }
}

class _Matrix extends CustomPainter {
  const _Matrix(this.link, this.scale);
  final String link;
  final double scale;
  @override
  void paint(Canvas canvas, Size size) {
    final code = QrImage(
      QrCode.fromData(data: link, errorCorrectLevel: QrErrorCorrectLevel.M),
    );
    final width = code.moduleCount;
    final step =
        math.max(1, (size.shortestSide * scale / (width + 8)).floor()) / scale;
    final x = (scale * (size.width - width * step) / 2).round() / scale;
    final y = (scale * (size.height - width * step) / 2).round() / scale;
    final brush = Paint()
      ..isAntiAlias = false
      ..color = Colors.white;
    canvas.drawRect(Offset.zero & size, brush);
    brush.color = Colors.black;
    for (var row = 0; row < width; row++) {
      for (var col = 0; col < width; col++) {
        if (code.isDark(row, col)) {
          canvas.drawRect(
            Rect.fromLTWH(x + col * step, y + row * step, step, step),
            brush,
          );
        }
      }
    }
  }

  @override
  bool shouldRepaint(_Matrix old) => old.link != link || old.scale != scale;
}
