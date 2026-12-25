import 'dart:math' as math;

import 'sentences.dart';

final _paragraph = RegExp(r'\n+');
final _sentence = RegExp(r'^\P{Ll}.*\p{Ll}.*[.!?…]["”’)\]]*$', unicode: true);

List<String> lastLines(String text, int place, {int most = 5, int room = 620}) {
  final end = place.clamp(0, text.length);
  final from = math.max(0, end - 5000);
  final paragraphs = text.substring(from, end).split(_paragraph);
  final pieces = [
    for (final paragraph in paragraphs) ...sentencesOf(paragraph.trim()),
  ];
  final whole = [
    for (final piece in from > 0 ? pieces.skip(1) : pieces)
      if (_sentence.hasMatch(piece) && !endsShortened(piece)) piece,
  ];
  final lines = <String>[];
  var used = 0;
  for (final line in whole.reversed.take(most)) {
    used += line.length;
    if (lines.isNotEmpty && used > room) break;
    lines.add(line);
  }
  return lines.reversed.toList();
}

Duration unhurried(String line) =>
    Duration(milliseconds: 1900 + 52 * line.length);
