import 'dart:math' as math;
import 'text_anchor.dart';

typedef SearchReach = ({String? href, int offset, bool done});
typedef TextHit = ({String before, String match, String after, int start});

/// How much of the book search may cover. Never let a later checkpoint extend a
/// confirmed reading boundary. Without a reach response, only earlier blocks
/// are eligible, excluding the one containing the saved place.
int searchableLength({
  required int chapter,
  required int start,
  required int end,
  required int placeChapter,
  required int placeOffset,
  required SearchReach? reach,
  required int throughChapter,
}) {
  if (reach == null) {
    return chapter < placeChapter ||
            chapter == placeChapter && end <= placeOffset
        ? end - start
        : 0;
  }
  if (reach.done || chapter < throughChapter) return end - start;
  if (throughChapter < 0 || chapter != throughChapter) return 0;
  return (reach.offset - start).clamp(0, end - start);
}

Iterable<TextHit> findInBlock(String source, String query, int limit) sync* {
  if (query.length < 2 || limit < 1) return;
  var through = math.min(limit, source.length);
  if (!validOffsets(source, 0, through)) through--;
  final text = source.substring(0, through);
  final literal = RegExp(
    RegExp.escape(query),
    caseSensitive: false,
    unicode: true,
  );
  for (final match in literal.allMatches(text)) {
    final start = match.start, end = match.end;
    final paragraph = text.lastIndexOf('\n', start) + 1;
    final next = text.indexOf('\n', end);
    final stop = next < 0 ? text.length : next;
    int from = math.max(paragraph, start - 60), to = math.min(stop, end + 80);
    if (from > paragraph) {
      final space = text.indexOf(' ', from);
      if (space >= from && space < start) from = space;
      if (!validOffsets(text, from, start)) from++;
    }
    if (!validOffsets(text, end, to)) to--;
    yield (
      before:
          (from > paragraph ? '…' : '') +
          text.substring(from, start).trimLeft(),
      match: text.substring(start, end),
      after: text.substring(end, to) + (to < stop ? '…' : ''),
      start: start,
    );
  }
}
