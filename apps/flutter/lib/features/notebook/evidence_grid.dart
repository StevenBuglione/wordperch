import 'paper.dart';

/// Immutable rectangular model. Operations return a fresh snapshot so a table
/// revision can share one undo history with the surrounding document.
class EvidenceGrid {
  EvidenceGrid._(this.rows);
  factory EvidenceGrid.from(Iterable<Iterable<String>> data) {
    final rows = data.map((r) => r.toList()).toList();
    while (rows.length < 2) {
      rows.add([]);
    }
    final width = rows.fold<int>(1, (n, r) => r.length > n ? r.length : n);
    return EvidenceGrid._([
      for (final r in rows)
        List<String>.unmodifiable([...r, ...List.filled(width - r.length, '')]),
    ]);
  }
  factory EvidenceGrid.blank() => EvidenceGrid.from([
    ['Observation', 'Evidence'],
    ['', ''],
  ]);
  factory EvidenceGrid.read(Piece value) => EvidenceGrid.from([
    for (final row in value.meta['cells'] as List? ?? [])
      (row as List).cast<String>(),
  ]);
  final List<List<String>> rows;
  int get width => rows.first.length;
  Piece get block => Piece(
    BlockKind.table,
    content: rows.map((r) => r.join('\t')).join('\n'),
    meta: {'cells': rows},
  );
  EvidenceGrid _edit(void Function(List<List<String>>) operation) {
    final copy = [for (final row in rows) row.toList()];
    operation(copy);
    return EvidenceGrid.from(copy);
  }

  EvidenceGrid cell(int r, int c, String value) =>
      _edit((copy) => copy[r][c] = value);
  EvidenceGrid paste(String lines) => lines.trim().isEmpty
      ? this
      : EvidenceGrid.from([
          ...rows,
          for (final line
              in lines
                  .replaceAll('\r\n', '\n')
                  .replaceAll('\r', '\n')
                  .replaceFirst(RegExp(r'\n+$'), '')
                  .split('\n'))
            line.split('\t'),
        ]);
  EvidenceGrid addRow([int? index]) => _edit(
    (copy) => copy.insert((index ?? copy.length).clamp(1, copy.length), []),
  );
  EvidenceGrid addColumn(int at) => _edit((copy) {
    for (final r in copy) {
      r.insert((at + 1).clamp(0, r.length), '');
    }
  });
  EvidenceGrid move(int at, int by, {required bool row}) {
    final to = at + by;
    if (row && (at == 0 || to < 1 || to >= rows.length) ||
        !row && (to < 0 || to >= width)) {
      return this;
    }
    return _edit((copy) {
      if (row) {
        copy.insert(to, copy.removeAt(at));
      } else {
        for (final r in copy) {
          r.insert(to, r.removeAt(at));
        }
      }
    });
  }

  EvidenceGrid remove(int at, {required bool row}) => _edit((copy) {
    if (row) {
      if (at > 0 && copy.length > 2) copy.removeAt(at);
    } else if (width > 1) {
      for (final r in copy) {
        r.removeAt(at);
      }
    }
  });
}
