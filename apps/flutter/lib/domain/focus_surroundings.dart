import 'dart:math' as math;

typedef FocusSurroundings = ({String before, String after});

final _space = RegExp(r'\s+');
final _paragraph = RegExp(r'\n\s*\n');

FocusSurroundings focusSurroundings(
  String text,
  int start,
  int end, {
  required int before,
  required int after,
}) {
  if (start < 0 || end > text.length || start > end) {
    return (before: '', after: '');
  }
  final earlier = text
      .substring(math.max(0, start - before * 3), start)
      .split(_paragraph)
      .last;
  final later = text
      .substring(end, math.min(text.length, end + after * 3))
      .split(_paragraph)
      .first;
  return (
    before: _nearest(earlier, before, last: true),
    after: _nearest(later, after, last: false),
  );
}

String _nearest(String text, int limit, {required bool last}) {
  final words = text.trim().split(_space);
  final kept = <String>[];
  var used = 0;
  for (final word in last ? words.reversed : words) {
    if (word.isEmpty) continue;
    if (used + word.length > limit) break;
    kept.add(word);
    used += word.length + 1;
  }
  return (last ? kept.reversed : kept).join(' ');
}
