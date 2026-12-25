import 'dart:math' as math;

import 'sentences.dart';
import 'text_anchor.dart';

final _paragraph = RegExp(r'[^\n]+');
final _sentence = RegExp(r'^\P{Ll}.*\p{Ll}.*[.!?…]["”’)\]]*$', unicode: true);

List<ReadRange> _pieces(String text, int from, int to) {
  final found = <ReadRange>[];
  for (final paragraph in _paragraph.allMatches(text.substring(from, to))) {
    final words = paragraph[0]!;
    var at = 0;
    for (final piece in sentencesOf(words)) {
      final start = words.indexOf(piece, at);
      if (start < 0) break;
      at = start + piece.length;
      final base = from + paragraph.start;
      found.add((start: base + start, end: base + at));
    }
  }
  return found;
}

List<ReadRange> lastLines(
  String text,
  int place, {
  int most = 5,
  int room = 620,
}) {
  final end = place.clamp(0, text.length);
  final from = math.max(0, end - 5000);
  final pieces = _pieces(text, from, end);
  bool whole(ReadRange piece) {
    final words = text.substring(piece.start, piece.end);
    return _sentence.hasMatch(words) && !endsShortened(words);
  }

  final lines = <ReadRange>[];
  var used = 0;
  for (final line
      in (from > 0 ? pieces.skip(1) : pieces)
          .where(whole)
          .toList()
          .reversed
          .take(most)) {
    used += line.end - line.start;
    if (lines.isNotEmpty && used > room) break;
    lines.add(line);
  }
  return lines.reversed.toList();
}

ReadRange? wholeSentence(String text, int start, int end, {int most = 300}) {
  if (!validOffsets(text, start, end) || start >= end) return null;
  final from = start == 0 ? 0 : text.lastIndexOf('\n', start - 1) + 1;
  final below = text.indexOf('\n', end);
  final around = [
    for (final piece in _pieces(text, from, below < 0 ? text.length : below))
      if (piece.end > start && piece.start < end) piece,
  ];
  for (final range in [
    if (around.isNotEmpty) ...[
      (start: around.first.start, end: around.last.end),
      around.first,
    ],
    (start: start, end: end),
  ]) {
    if (range.end - range.start <= most) return range;
  }
  return null;
}

Duration unhurried(String line) =>
    Duration(milliseconds: 1900 + 52 * line.length);
