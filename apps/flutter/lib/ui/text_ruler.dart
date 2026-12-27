import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'typography.dart';
import 'unbroken.dart' show smallestWords;

typedef _Face = ({
  double size,
  FontWeight? weight,
  double tracking,
  double height,
  bool book,
});

const _smallest = .7;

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
  final _lines = <_Face, double>{};
  final _letters = <_Face, Map<int, double>>{};

  static bool _latin(String words) => words.codeUnits.every(
    (unit) =>
        unit >= 0x20 && unit < 0x7f ||
        unit >= 0xa0 && unit < 0x180 ||
        unit >= 0x2010 && unit <= 0x2026,
  );

  double width(
    String words,
    double size, {
    FontWeight weight = FontWeight.w400,
    double tracking = 0,
  }) => _lay(words, (
    size: size,
    weight: weight,
    height: 1.2,
    tracking: tracking,
    book: false,
  )).width;

  bool _surelyOneLine(String words, _Face face, double room) {
    final letters = _letters[face] ??= {};
    var width = 2.0;
    for (final unit in words.codeUnits) {
      width += letters[unit] ??= _lay(String.fromCharCode(unit), face).width;
      if (width * 1.01 > room) return false;
    }
    return true;
  }

  bool _eachSurelyFits(String words, _Face face, double room) =>
      _latin(words) &&
      words.split(' ').every((word) => _surelyOneLine(word, face, room));

  Size _lay(String words, _Face face) {
    _painter
      ..textScaler = scaler
      ..maxLines = null
      ..ellipsis = null
      ..text = TextSpan(
        text: words,
        style: _style(
          face.size,
          face.weight,
          face.tracking,
          face.height,
          face.book,
        ),
      )
      ..layout();
    return _painter.size;
  }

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
    if (fit == 1 && _latin(words)) {
      final face = (
        size: size,
        weight: weight,
        tracking: tracking,
        height: height,
        book: book,
      );
      if (lines == 1 || _surelyOneLine(words, face, room)) {
        return _lines[face] ??= _lay('Ag', face).height;
      }
    }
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
          fit == 1 ? tracking : tracking * scaled / size,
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
    if (_eachSurelyFits(words, (
      size: size,
      weight: weight,
      tracking: tracking,
      height: 1.26,
      book: book,
    ), room)) {
      return 1;
    }
    final scaled = scaler.scale(size);
    final least = math.min(
      1.0,
      math.max(size * _smallest, smallestWords) / scaled,
    );
    final widest = _widest(words, size, scaler, weight, tracking, book);
    if (widest <= room) return 1;
    final close = math.max(room / widest * .98, least);
    final drawn = _widest(
      words,
      scaled * close,
      TextScaler.noScaling,
      weight,
      tracking * scaled / size * close,
      book,
    );
    return drawn <= room ? close : math.max(close * room / drawn * .98, least);
  }

  double _widest(
    String words,
    double size,
    TextScaler scaler,
    FontWeight? weight,
    double tracking,
    bool book,
  ) {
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
    return widest;
  }

  void dispose() => _painter.dispose();
}
