import 'title_mark.dart';

List<int> clothRun(List<String> titles, List<int> kin, List<List<int>> rows) {
  final kinds = kin.length;
  final marks = List.filled(titles.length, -1);
  final places = [
    for (final row in rows)
      {for (final (place, book) in row.indexed) book: place},
  ];

  int clash(int book, int cloth) {
    var sum = 0;
    for (final (i, row) in rows.indexed) {
      final here = places[i][book];
      if (here == null) continue;
      for (var step = -3; step <= 3; step++) {
        final near = here + step;
        if (step == 0 || near < 0 || near >= row.length) continue;
        final mark = marks[row[near]];
        if (mark < 0) continue;
        if (mark % kinds == cloth) {
          sum += step.abs() == 1 ? 100 : 6;
        } else if (step.abs() == 1 && kin[mark % kinds] == kin[cloth]) {
          sum += 5;
        }
      }
    }
    return sum;
  }

  for (final book in {for (final row in rows) ...row}) {
    final own = titleMark(titles[book], kinds * 2);
    var best = own % kinds, least = clash(book, best);
    for (var turn = 1; turn < kinds && least > 0; turn++) {
      final cloth = (own + turn * 3) % kinds;
      final now = clash(book, cloth);
      if (now < least) (best, least) = (cloth, now);
    }
    marks[book] = own ~/ kinds * kinds + best;
  }
  return marks;
}
