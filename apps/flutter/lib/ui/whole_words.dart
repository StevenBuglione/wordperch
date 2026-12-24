import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'tones.dart';
import 'typography.dart';

class WholeWords extends StatelessWidget {
  const WholeWords(
    this.words,
    this.size, {
    required this.room,
    this.weight,
    this.tracking = 0,
    this.height = 1.2,
    this.color,
    this.lines,
    this.align,
    this.book = false,
    super.key,
  });
  final String words;
  final double size, room, tracking, height;
  final FontWeight? weight;
  final Color? color;
  final int? lines;
  final TextAlign? align;
  final bool book;

  Widget _at(double size, double tracking) => Builder(
    builder: (context) => text(
      words,
      size,
      weight: weight,
      tracking: tracking,
      height: height,
      color: color ?? Tones.of(context).ink,
      lines: lines,
      align: align,
      book: book,
      optical: true,
    ),
  );

  double _longest(BuildContext context, TextScaler scaler) {
    final bold = MediaQuery.boldTextOf(context);
    final measure = TextPainter(
      textDirection: Directionality.of(context),
      textScaler: scaler,
    );
    var most = 0.0;
    for (final word in words.split(RegExp(r'[ -]'))) {
      measure
        ..text = TextSpan(
          text: word,
          style: type(
            size,
            weight: weight,
            bold: bold,
            tracking: tracking,
            book: book,
            optical: true,
          ),
        )
        ..layout();
      most = math.max(most, measure.width);
    }
    measure.dispose();
    return most;
  }

  @override
  Widget build(BuildContext context) {
    final scaler = MediaQuery.textScalerOf(context);
    final scaled = scaler.scale(size);
    if (scaled <= size * 1.2) return _at(size, tracking);
    final widest = _longest(context, scaler);
    if (widest <= room) return _at(size, tracking);
    final fit = math.max(room / widest * .98, size / scaled);
    return MediaQuery.withNoTextScaling(
      child: _at(scaled * fit, tracking * fit),
    );
  }
}
