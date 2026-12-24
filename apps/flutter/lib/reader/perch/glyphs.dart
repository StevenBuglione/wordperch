import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/painting.dart';

import 'palette.dart';

const perchText =
    'itwasthebestoftimesitwastheageofwisdomcallmeishmaelitisatruthuniversallyacknowledged';

enum GlyphFace { gold, hot, soft }

class Glyphs {
  Glyphs(PerchPalette palette) : _sheet = _draw(palette);

  static const _cell = 128.0, _across = 8, _capacity = 1400;
  static final _letters = perchText.split('').toSet().toList(growable: false);
  static final int _gulls = _letters.length * GlyphFace.values.length;
  static final int _star = _gulls + 4;

  final ui.Image _sheet;
  final _places = Float32List(_capacity * 4);
  final _cells = Float32List(_capacity * 4);
  final _tints = Int32List(_capacity);
  int _count = 0;

  static bool knows(String letter) => _letters.contains(letter);
  static String at(int index) => perchText[index % perchText.length];

  static ui.Image _draw(PerchPalette palette) {
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder);
    final rows = (_star / _across).floor() + 1;
    void cell(int index, VoidCallback draw) {
      canvas
        ..save()
        ..translate(
          index % _across * _cell,
          (index ~/ _across).toDouble() * _cell,
        )
        ..clipRect(const Rect.fromLTWH(0, 0, _cell, _cell));
      draw();
      canvas.restore();
    }

    void write(String letter, Color ink, {Color? halo, double blur = 0}) {
      void layer(Color color, double sigma) {
        final words = TextPainter(
          textDirection: TextDirection.ltr,
          text: TextSpan(
            text: letter,
            style: TextStyle(
              fontFamily: 'Newsreader',
              fontSize: 64,
              fontVariations: const [
                ui.FontVariation('wght', 500),
                ui.FontVariation.opticalSize(64),
              ],
              foreground: Paint()
                ..color = color
                ..maskFilter = sigma == 0
                    ? null
                    : MaskFilter.blur(BlurStyle.normal, sigma),
            ),
          ),
        )..layout();
        words
          ..paint(
            canvas,
            Offset((_cell - words.width) / 2, (_cell - words.height) / 2),
          )
          ..dispose();
      }

      for (var pass = 0; pass < (halo == null ? 1 : 2); pass++) {
        if (halo != null) layer(halo, 13);
        layer(ink, blur);
      }
    }

    for (final (i, letter) in _letters.indexed) {
      final first = i * GlyphFace.values.length;
      cell(first, () => write(letter, palette.letter, halo: palette.halo));
      cell(first + 1, () => write(letter, palette.hot, halo: palette.hotHalo));
      cell(
        first + 2,
        () => write(letter, palette.letter, halo: palette.halo, blur: 3),
      );
    }
    for (final (i, beat) in const [-.95, -.35, .25, .75].indexed) {
      cell(_gulls + i, () {
        canvas
          ..scale(_cell / 48)
          ..drawPath(
            Path()
              ..moveTo(3, 24 + beat * 15)
              ..quadraticBezierTo(14, 18 + beat * 3, 24, 26)
              ..quadraticBezierTo(34, 18 + beat * 3, 45, 24 + beat * 15),
            Paint()
              ..style = PaintingStyle.stroke
              ..color = palette.gull
              ..strokeWidth = 4.4
              ..strokeCap = StrokeCap.round
              ..strokeJoin = StrokeJoin.round,
          );
      });
    }
    cell(_star, () {
      const middle = Offset(_cell / 2, _cell / 2);
      canvas.drawCircle(
        middle,
        _cell / 2,
        Paint()
          ..shader = ui.Gradient.radial(
            middle,
            _cell / 2,
            [
              for (final share in const [1.0, .75, .16, 0.0])
                palette.star.withValues(alpha: share),
            ],
            const [0, .22, .4, 1],
          ),
      );
    });
    final picture = recorder.endRecording();
    final sheet = picture.toImageSync(
      (_across * _cell).toInt(),
      (rows * _cell).toInt(),
    );
    picture.dispose();
    return sheet;
  }

  void letter(
    String letter,
    double x,
    double y,
    double size,
    double turn,
    double shown, [
    GlyphFace face = GlyphFace.gold,
  ]) => _add(
    _letters.indexOf(letter) * GlyphFace.values.length + face.index,
    x,
    y,
    size,
    turn,
    shown,
  );

  void gull(
    int beat,
    double x,
    double y,
    double size,
    double turn,
    double shown,
  ) => _add(_gulls + beat % 4, x, y, size, turn, shown);

  void star(double x, double y, double radius, double shown) =>
      _add(_star, x, y, radius * 4, 0, shown);

  void _add(
    int cell,
    double x,
    double y,
    double size,
    double turn,
    double shown,
  ) {
    if (shown <= .01 || size < .5 || _count == _capacity) return;
    final scale = size * 2 / _cell, at = _count * 4;
    final c = math.cos(turn) * scale, s = math.sin(turn) * scale;
    const middle = _cell / 2;
    _places[at] = c;
    _places[at + 1] = s;
    _places[at + 2] = x - c * middle + s * middle;
    _places[at + 3] = y - s * middle - c * middle;
    final left = cell % _across * _cell;
    final top = (cell ~/ _across).toDouble() * _cell;
    _cells[at] = left;
    _cells[at + 1] = top;
    _cells[at + 2] = left + _cell;
    _cells[at + 3] = top + _cell;
    _tints[_count++] =
        ((shown >= 1 ? 255 : (shown * 255).round()) << 24) | 0xffffff;
  }

  void flush(Canvas canvas, [BlendMode blend = BlendMode.srcOver]) {
    if (_count == 0) return;
    canvas.drawRawAtlas(
      _sheet,
      Float32List.sublistView(_places, 0, _count * 4),
      Float32List.sublistView(_cells, 0, _count * 4),
      Int32List.sublistView(_tints, 0, _count),
      BlendMode.modulate,
      null,
      Paint()
        ..blendMode = blend
        ..filterQuality = FilterQuality.medium,
    );
    _count = 0;
  }

  void dispose() => _sheet.dispose();
}
