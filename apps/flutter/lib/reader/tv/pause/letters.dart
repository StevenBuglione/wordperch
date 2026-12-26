import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

typedef PressedLetter = ({TextPainter sign, double grain});

class LetterSheet {
  LetterSheet(List<PressedLetter> letters, double density) {
    var x = 0.0, y = 0.0, row = 0.0, wide = 0.0;
    for (final (:sign, :grain) in letters) {
      final fine = grain * density;
      final pad = sign.height * _pad;
      final width = ((sign.width + 2 * pad) * fine).ceilToDouble();
      final height = (sign.height * fine).ceilToDouble();
      if (x > 0 && x + width > _widest) {
        x = 0;
        y += row + _gap;
        row = 0;
      }
      _cuts.add(Rect.fromLTWH(x, y, width, height));
      _fine.add(fine);
      _hearts.add(
        Offset(
          (sign.width / 2 + pad) * fine,
          sign.computeDistanceToActualBaseline(TextBaseline.alphabetic) * fine,
        ),
      );
      x += width + _gap;
      wide = math.max(wide, x);
      row = math.max(row, height);
    }
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    for (final (i, (:sign, grain: _)) in letters.indexed) {
      canvas
        ..save()
        ..translate(_cuts[i].left, _cuts[i].top)
        ..scale(_fine[i]);
      sign.paint(canvas, Offset(sign.height * _pad, 0));
      canvas.restore();
    }
    final picture = recorder.endRecording();
    image = picture.toImageSync(
      math.max(1, wide.ceil()),
      math.max(1, (y + row).ceil()),
    );
    picture.dispose();
  }

  static const _widest = 2048.0, _gap = 2.0, _pad = .16;
  final _cuts = <Rect>[], _hearts = <Offset>[], _fine = <double>[];
  late final ui.Image image;

  void draw(
    Canvas canvas,
    Iterable<({int letter, Offset at, double scale, double strength})> signs,
  ) {
    final turns = <RSTransform>[], cuts = <Rect>[], colors = <Color>[];
    for (final sign in signs) {
      if (sign.strength <= 0) continue;
      final heart = _hearts[sign.letter];
      turns.add(
        RSTransform.fromComponents(
          rotation: 0,
          scale: sign.scale / _fine[sign.letter],
          anchorX: heart.dx,
          anchorY: heart.dy,
          translateX: sign.at.dx,
          translateY: sign.at.dy,
        ),
      );
      cuts.add(_cuts[sign.letter]);
      colors.add(Color.fromRGBO(255, 255, 255, sign.strength));
    }
    if (cuts.isEmpty) return;
    canvas.drawAtlas(
      image,
      turns,
      cuts,
      colors,
      BlendMode.modulate,
      null,
      Paint()..filterQuality = FilterQuality.medium,
    );
  }

  void dispose() => image.dispose();
}
