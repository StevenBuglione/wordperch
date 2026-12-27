import 'package:flutter/widgets.dart';

import 'worded_end.dart';

class FitWords extends StatelessWidget {
  const FitWords(
    this.words,
    this.style, {
    required this.beside,
    this.align,
    super.key,
  });
  final String words;
  final TextStyle style;
  final double beside;
  final TextAlign? align;

  Widget _said([TextScaler? scaler]) =>
      Text(words, style: style, textAlign: align, textScaler: scaler);

  static double longest(String words, TextStyle style, TextScaler scaler) {
    final painter = TextPainter(
      textDirection: TextDirection.ltr,
      textScaler: scaler,
      maxLines: 1,
    );
    var wide = 0.0;
    for (final word in words.split(RegExp(r'\s+'))) {
      painter
        ..text = TextSpan(text: word, style: style)
        ..layout();
      if (painter.width > wide) wide = painter.width;
    }
    painter.dispose();
    return wide;
  }

  @override
  Widget build(BuildContext context) {
    if (!stacksRows(context)) return _said();
    final scaler = MediaQuery.textScalerOf(context);
    final full = DefaultTextStyle.of(context).style.merge(style);
    final wide = longest(words, full, scaler) + 1;
    final room = MediaQuery.sizeOf(context).width - beside;
    if (wide <= room) return _said();
    final size = full.fontSize ?? 14;
    return _said(TextScaler.linear(scaler.scale(size) / size * room / wide));
  }
}
