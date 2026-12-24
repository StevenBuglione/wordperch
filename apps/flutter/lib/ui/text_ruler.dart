import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'typography.dart';

class TextRuler {
  TextRuler(BuildContext context)
    : scaler = MediaQuery.textScalerOf(context),
      _bold = MediaQuery.boldTextOf(context),
      _painter = TextPainter(
        textDirection: Directionality.of(context),
        textScaler: MediaQuery.textScalerOf(context),
      );
  final TextScaler scaler;
  final bool _bold;
  final TextPainter _painter;

  TextStyle _style(
    double size,
    FontWeight? weight,
    double tracking,
    double height,
    bool book,
  ) => type(
    size,
    weight: _bold && (weight?.value ?? 400) < 600 ? FontWeight.w600 : weight,
    bold: _bold,
    tracking: tracking,
    height: height,
    book: book,
    optical: true,
  );

  double height(
    String words,
    double size, {
    required double room,
    FontWeight? weight,
    double tracking = 0,
    double height = 1.26,
    bool book = false,
    int? lines,
    bool whole = false,
  }) {
    final fit = whole
        ? this.fit(
            words,
            size,
            room: room,
            weight: weight,
            tracking: tracking,
            book: book,
          )
        : 1.0;
    final scaled = scaler.scale(size) * fit;
    _painter
      ..textScaler = fit == 1 ? scaler : TextScaler.noScaling
      ..maxLines = lines
      ..ellipsis = lines == null ? null : '\u2026'
      ..text = TextSpan(
        text: words,
        style: _style(
          fit == 1 ? size : scaled,
          weight,
          tracking * fit,
          height,
          book,
        ),
      )
      ..layout(maxWidth: math.max(0, room));
    return _painter.height;
  }

  double fit(
    String words,
    double size, {
    required double room,
    FontWeight? weight,
    double tracking = 0,
    bool book = false,
  }) {
    final scaled = scaler.scale(size);
    if (scaled <= size * 1.2) return 1;
    var widest = 0.0;
    _painter
      ..textScaler = scaler
      ..maxLines = null
      ..ellipsis = null;
    for (final word in words.split(RegExp(r'[ -]'))) {
      _painter
        ..text = TextSpan(
          text: word,
          style: _style(size, weight, tracking, 1.26, book),
        )
        ..layout();
      widest = math.max(widest, _painter.width);
    }
    return widest <= room ? 1 : math.max(room / widest * .98, size / scaled);
  }

  void dispose() => _painter.dispose();
}
