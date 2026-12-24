typedef TableLine<T> = ({T? label, T value});
typedef TableGroup<T> = ({T? name, List<List<TableLine<T>>> entries});

List<TableGroup<T>> readableTable<T>(
  List<T> heads,
  List<List<T>> rows,
  String Function(T cell) wordsOf,
) {
  bool filled(T cell) => wordsOf(cell).trim().isNotEmpty;
  T? headOf(int column) => switch (heads.elementAtOrNull(column)) {
    final T head? when filled(head) => head,
    _ => null,
  };
  final groups = <TableGroup<T>>[];
  final single = rows.every((row) => row.length < 2) && heads.length < 2;
  for (final row in rows) {
    if (!row.any(filled)) continue;
    final entry = [
      for (final (column, cell) in row.indexed)
        if ((column > 0 || single) && filled(cell))
          (label: headOf(column), value: cell),
    ];
    final name = !single && filled(row.first) ? row.first : null;
    if (name != null || groups.isEmpty) {
      groups.add((name: name, entries: [if (entry.isNotEmpty) entry]));
    } else if (entry.isNotEmpty) {
      groups.last.entries.add(entry);
    }
  }
  return groups;
}

bool tableFits(
  Iterable<double> widths, {
  required double gap,
  required double room,
}) => widths.fold(-gap, (sum, width) => sum + width + gap) <= room;

final _rule = RegExp(r'^\s*\|?\s*:?-+:?\s*(\|\s*:?-*:?\s*)*$');

String settledAnswer(String arriving) {
  final lines = arriving.split('\n');
  var start = lines.length;
  while (start > 0 && lines[start - 1].contains('|')) {
    start--;
  }
  if (arriving.endsWith('\n') && start == lines.length) {
    start--;
    while (start > 0 && lines[start - 1].contains('|')) {
      start--;
    }
  }
  final table = lines.sublist(start);
  if (table.isEmpty || !table.first.contains('|')) return arriving;
  final piped = table.first.trimLeft().startsWith('|');
  final ruled = table.length > 1 && _rule.hasMatch(table[1]);
  if (!piped && !ruled || table.length > 3) return arriving;
  return lines.sublist(0, start).join('\n').trimRight();
}

final _leftward = RegExp('[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFC]');
final _letter = RegExp(r'\p{L}', unicode: true);

bool readsRightToLeft(String words) {
  final first = _letter.firstMatch(words)?[0];
  return first != null && _leftward.hasMatch(first);
}
