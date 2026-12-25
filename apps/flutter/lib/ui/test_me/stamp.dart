import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

class TextStamp {
  TextStamp(TextPainter words, this.ratio)
    : size = words.size,
      _room = words.height * .25 {
    final recorder = ui.PictureRecorder();
    words.paint(Canvas(recorder)..scale(ratio), Offset(_room, _room));
    final picture = recorder.endRecording();
    _image = picture.toImageSync(
      ((size.width + _room * 2) * ratio).ceil(),
      ((size.height + _room * 2) * ratio).ceil(),
    );
    picture.dispose();
  }

  final Size size;
  final double ratio, _room;
  late final ui.Image _image;

  void paint(Canvas canvas, Offset at, {double scale = 1, double alpha = 1}) {
    if (alpha <= 0) return;
    final wide = _image.width.toDouble(), high = _image.height.toDouble();
    final shown = scale / ratio;
    canvas.drawImageRect(
      _image,
      Rect.fromLTWH(0, 0, wide, high),
      Rect.fromLTWH(
        at.dx - _room * scale,
        at.dy - _room * scale,
        wide * shown,
        high * shown,
      ),
      Paint()
        ..color = Colors.black.withValues(alpha: alpha.clamp(0.0, 1.0))
        ..filterQuality = FilterQuality.medium,
    );
  }

  void dispose() => _image.dispose();
}
