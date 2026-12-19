import 'dart:ui' as ui;

import 'package:flutter/material.dart';

import 'tones.dart';

TextStyle type(
  double size, {
  bool book = false,
  bool bold = false,
  double tracking = 0,
  FontWeight? weight,
  Color color = white,
  double height = 1.26,
}) => TextStyle(
  fontFamily: book ? 'Newsreader' : 'Inter',
  color: color,
  fontSize: size,
  height: height,
  letterSpacing: tracking,
  fontWeight: weight ?? (bold ? FontWeight.w600 : FontWeight.w400),
  fontVariations: [
    ui.FontVariation('wght', weight?.value.toDouble() ?? (bold ? 600 : 400)),
  ],
);
Widget text(
  String title,
  double size, {
  bool book = false,
  bool bold = false,
  double tracking = 0,
  FontWeight? weight,
  Color color = white,
  double height = 1.26,
  int? lines,
  TextAlign? align,
}) => Builder(
  builder: (context) => Text(
    title,
    style: type(
      size,
      book: book,
      bold: bold || MediaQuery.maybeOf(context)?.boldText == true,
      color: Tones.of(context).resolve(color),
      height: height,
      tracking: tracking,
      weight: MediaQuery.maybeOf(context)?.boldText == true ? null : weight,
    ),
    maxLines: lines,
    textAlign: align,
    overflow: lines == null ? null : TextOverflow.ellipsis,
  ),
);
