import 'dart:typed_data';

class CoverPrint {
  const CoverPrint._(this._cells);

  factory CoverPrint.read(ByteData rgba, int width) {
    final height = rgba.lengthInBytes ~/ 4 ~/ width;
    final sums = Float64List(_across * _down * 3);
    final counts = Int32List(_across * _down);
    for (var y = 0; y < height; y++) {
      for (var x = 0; x < width; x++) {
        final cell = y * _down ~/ height * _across + x * _across ~/ width;
        counts[cell]++;
        for (var c = 0; c < 3; c++) {
          sums[cell * 3 + c] += rgba.getUint8((y * width + x) * 4 + c);
        }
      }
    }
    return CoverPrint._([
      for (var i = 0; i < sums.length; i++)
        counts[i ~/ 3] == 0 ? 0 : (sums[i] / counts[i ~/ 3]).round(),
    ]);
  }

  static const _across = 12, _down = 18, _slack = 6;
  final List<int> _cells;

  bool matches(CoverPrint other) {
    for (var i = 0; i < _cells.length; i++) {
      if ((_cells[i] - other._cells[i]).abs() > _slack) return false;
    }
    return true;
  }
}

typedef CoverOwner = ({CoverPrint print, String author, String? series});

Set<int> borrowedCovers(List<CoverOwner> books, {int strangers = 3}) {
  final groups = <List<int>>[];
  for (var i = 0; i < books.length; i++) {
    final group = groups
        .where((g) => books[g.first].print.matches(books[i].print))
        .firstOrNull;
    group == null ? groups.add([i]) : group.add(i);
  }
  return {
    for (final group in groups)
      if (_strangers(books, group) >= strangers) ...group,
  };
}

int _strangers(List<CoverOwner> books, List<int> group) {
  final writers = <String>{}, series = <String>{};
  for (final i in group) {
    if (books[i].series case final name? when !series.add(name)) continue;
    writers.add(books[i].author.trim().toLowerCase());
  }
  return writers.length;
}
