import 'package:material_ui/material_ui.dart';

import '../../domain/focus_design.dart';
import '../../domain/focus_line.dart';
import 'palette.dart';

typedef FocalRange = ({int start, int end});

final _letters = RegExp(r'[\p{L}\p{N}]', unicode: true);
final _words = RegExp(r'\S+');

FocalRange? recognitionRange(String value, {required bool phrase}) {
  if (phrase) {
    final words = _words.allMatches(value).toList();
    if (words.length != 3) return null;
    return (start: words[1].start, end: words[1].end);
  }
  final glyphs = value.characters.toList();
  final indices = <int>[];
  for (final (i, g) in glyphs.indexed) {
    if (_letters.hasMatch(g)) indices.add(i);
  }
  if (indices.isEmpty) return null;
  final chosen = focusPivotIndex(indices.length);
  final at = indices[chosen];
  final prefix = glyphs.take(at).join().length;
  return (start: prefix, end: prefix + glyphs[at].length);
}

TextSpan mobileWordSpan(
  FocusPaint paint,
  String face,
  String value,
  double points, {
  required bool phrase,
}) {
  final style = paint.design;
  TextStyle weight(int n) => TextStyle(
    fontWeight: FontWeight.values[n - 1],
    fontVariations: [FontVariation('wght', n * 100.0)],
  );
  final range = paint.highlight
      ? recognitionRange(value, phrase: phrase)
      : null;
  return TextSpan(
    style: weight(paint.weight).copyWith(
      fontFamily: face,
      fontSize: points,
      letterSpacing: points * style.value(FocusDial.tracking) / 100,
      color: paint.text,
    ),
    children: range == null
        ? [TextSpan(text: value)]
        : [
            TextSpan(text: value.substring(0, range.start)),
            TextSpan(
              text: value.substring(range.start, range.end),
              style: weight(
                style.value(FocusDial.accentWeight),
              ).copyWith(color: paint.accent),
            ),
            TextSpan(text: value.substring(range.end)),
          ],
  );
}
