import 'dart:math';

import '../wire_values.dart' show Json;

typedef Mark = ({int end, Json look});

const linkScheme = 'wordperch:page/';

List<Mark> readMarks(Object? rows) => [
  if (rows is List)
    for (final row in rows)
      if (row case {'end': final int end})
        (
          end: end,
          look: switch (row['marks']) {
            final Json look => look,
            _ => const {},
          },
        ),
];

List<Json> writeMarks(List<Mark> marks) => [
  for (final mark in marks)
    {'end': mark.end, if (mark.look.isNotEmpty) 'marks': mark.look},
];

List<Mark> _tidy(List<Mark> marks, int length) {
  final next = <Mark>[];
  var from = 0;
  for (final mark in marks) {
    final end = min(mark.end, length);
    if (end <= from) continue;
    next.add((end: end, look: mark.look));
    from = end;
  }
  return next.any((mark) => mark.look.isNotEmpty) ? next : const [];
}

List<Mark> marksAfter(List<Mark> marks, String before, String after) {
  if (marks.isEmpty || before == after) return marks;
  final most = min(before.length, after.length);
  var head = 0;
  while (head < most && before.codeUnitAt(head) == after.codeUnitAt(head)) {
    head++;
  }
  var tail = 0;
  while (tail < most - head &&
      before.codeUnitAt(before.length - 1 - tail) ==
          after.codeUnitAt(after.length - 1 - tail)) {
    tail++;
  }
  final shift = after.length - before.length;
  return _tidy([
    for (final mark in marks)
      (
        end: mark.end <= head
            ? mark.end
            : mark.end >= before.length - tail
            ? mark.end + shift
            : min(mark.end, after.length - tail),
        look: mark.look,
      ),
  ], after.length);
}

List<Mark> marksWithin(List<Mark> marks, int from, int to) => _tidy([
  for (final mark in marks) (end: mark.end - from, look: mark.look),
], to - from);

List<Mark> marksJoined(
  List<Mark> first,
  int length,
  List<Mark> second,
  int more,
) => first.isEmpty && second.isEmpty
    ? const []
    : _tidy([
        ...first,
        (end: length, look: const <String, dynamic>{}),
        for (final mark in second) (end: mark.end + length, look: mark.look),
      ], length + more);

List<Mark> marksOver(
  List<Mark> marks,
  int length,
  int from,
  int to,
  Json look,
) {
  Json at(int spot) =>
      marks.where((mark) => mark.end > spot).firstOrNull?.look ?? const {};
  final cuts = <int>{
    from,
    to,
    length,
    for (final mark in marks) mark.end,
  }.where((cut) => cut > 0 && cut <= length).toList()..sort();
  final pieces = [
    for (final (i, cut) in cuts.indexed)
      (
        start: i == 0 ? 0 : cuts[i - 1],
        mark: (end: cut, look: at(i == 0 ? 0 : cuts[i - 1])),
      ),
  ];
  bool inside(int spot) => spot >= from && spot < to;
  final has = pieces
      .where((piece) => inside(piece.start))
      .every(
        (piece) => look.entries.every(
          (entry) => piece.mark.look[entry.key] == entry.value,
        ),
      );
  return _tidy([
    for (final piece in pieces)
      (
        end: piece.mark.end,
        look: !inside(piece.start)
            ? piece.mark.look
            : has
            ? {
                for (final entry in piece.mark.look.entries)
                  if (!look.containsKey(entry.key)) entry.key: entry.value,
              }
            : {...piece.mark.look, ...look},
      ),
  ], length);
}
