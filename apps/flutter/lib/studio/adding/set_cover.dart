import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../front/books.dart';
import '../front/jackets.dart';
import 'scenes.dart';

const coverSize = Size(420, 630);

enum Lettering { capitals, quiet, bold }

class CoverSetting {
  const CoverSetting(
    this.scene,
    this.ink, {
    this.lettering = Lettering.quiet,
    this.top = 52,
    this.size = 60,
    this.across = 340,
    this.foot = 584,
    this.footInk,
  });
  final Scene scene;
  final Color ink;
  final Color? footInk;
  final Lettering lettering;
  final double top, size, across, foot;

  TextStyle get _title => switch (lettering) {
    Lettering.capitals => type(
      size,
      book: true,
      optical: true,
      weight: FontWeight.w600,
      height: 1,
      tracking: size * .03,
      color: ink,
    ),
    Lettering.quiet => type(
      size,
      book: true,
      optical: true,
      weight: FontWeight.w400,
      height: .98,
      tracking: -size * .025,
      color: ink,
    ),
    Lettering.bold => type(
      size,
      optical: true,
      weight: FontWeight.w800,
      height: .95,
      tracking: -size * .045,
      color: ink,
    ),
  };

  void _write(Canvas c, String words, TextStyle style, double y) {
    final line = TextPainter(
      text: TextSpan(text: words, style: style),
      textAlign: TextAlign.center,
      textDirection: TextDirection.ltr,
    )..layout(maxWidth: across);
    line
      ..paint(c, Offset((coverSize.width - line.width) / 2, y))
      ..dispose();
  }

  Future<ui.Image> print(FrontBook book) => Jackets.drawn(coverSize, (c, s) {
    c.clipRect(Offset.zero & s);
    scene(c, s);
    final capitals = lettering == Lettering.capitals;
    _write(c, capitals ? book.title.toUpperCase() : book.title, _title, top);
    _write(
      c,
      book.author.toUpperCase(),
      type(
        17,
        weight: FontWeight.w600,
        tracking: 2.6,
        color: footInk ?? ink,
        optical: true,
      ),
      foot,
    );
  });
}
