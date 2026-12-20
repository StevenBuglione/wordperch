import 'dart:math' as math;

typedef ReadRange = ({int start, int end});

bool validOffsets(String text, int start, int end) {
  bool boundary(int at) =>
      at == 0 ||
      at == text.length ||
      !(text.codeUnitAt(at - 1) & 0xfc00 == 0xd800 &&
          text.codeUnitAt(at) & 0xfc00 == 0xdc00);
  return start >= 0 &&
      end >= start &&
      end <= text.length &&
      boundary(start) &&
      boundary(end);
}

String? anchorQuote(String text, num start, num end) {
  if (!start.isFinite || !end.isFinite || start % 1 != 0 || end % 1 != 0) {
    return null;
  }
  final a = start.toInt(), b = end.toInt();
  return validOffsets(text, a, b) ? text.substring(a, b) : null;
}

ReadRange? selectedWords(String text, ReadRange selection) {
  final value = anchorQuote(text, selection.start, selection.end);
  if (value == null) return null;
  final trimmed = value.trimLeft();
  final length = trimmed.trimRight().length;
  if (length == 0) return null;
  final start = selection.end - trimmed.length;
  return (start: start, end: start + length);
}

String? voiceExcerpt(String text, ReadRange? range, {required int firstBody}) {
  if (range == null) return null;
  final start = firstBody > range.start && firstBody < range.end
      ? firstBody
      : range.start;
  final content = anchorQuote(text, start, range.end)?.trim();
  if (content == null || content.isEmpty) return null;
  final end = RegExp(r'[.!?。！？](?=\s|$)|\n').firstMatch(content)?.end;
  return content.substring(0, end).trim();
}

List<ReadRange>? mergeReadRanges(String text, Iterable<ReadRange> spans) {
  final ordered = spans.toList()..sort((a, b) => a.start.compareTo(b.start));
  final out = <ReadRange>[];
  for (final span in ordered) {
    if (span.start == span.end || !validOffsets(text, span.start, span.end)) {
      return null;
    }
    if (out.isEmpty || span.start > out.last.end) {
      out.add(span);
    } else {
      out.last = (start: out.last.start, end: math.max(out.last.end, span.end));
    }
  }
  return out;
}

int confirmedPrefixEnd(String text, List<int> pairs) {
  if (pairs.length.isOdd) return -1;
  final ranges = mergeReadRanges(text, [
    for (var i = 0; i < pairs.length; i += 2)
      (start: pairs[i], end: pairs[i + 1]),
  ]);
  if (ranges == null) return -1;
  return ranges.isNotEmpty && ranges.first.start == 0 ? ranges.first.end : 0;
}

final _letter = RegExp(r'\p{L}', unicode: true);
final _part = RegExp(r"[\p{L}\p{Nd}'’-]", unicode: true);
const _terminators = '.!?\n';
({ReadRange word, ReadRange sentence})? wordAt(String text, int at) {
  if (text.isEmpty) return null;
  int a = at.clamp(0, text.length - 1), b = a;
  if (!_letter.hasMatch(text[a])) return null;
  while (a > 0 && _part.hasMatch(text[a - 1])) {
    a--;
  }
  while (b + 1 < text.length && _part.hasMatch(text[b + 1])) {
    b++;
  }
  while (a < b && !_letter.hasMatch(text[a])) {
    a++;
  }
  while (b > a && !_letter.hasMatch(text[b])) {
    b--;
  }
  int start = a, end = b;
  while (start > 0 && !_terminators.contains(text[start - 1])) {
    start--;
  }
  while (end < text.length && !_terminators.contains(text[end])) {
    end++;
  }
  return (
    word: (start: a, end: b + 1),
    sentence: (start: start, end: math.min(text.length, end + 1)),
  );
}
