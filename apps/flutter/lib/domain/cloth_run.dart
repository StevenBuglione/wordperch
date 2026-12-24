import 'title_mark.dart';

List<int> clothRun(List<String> titles, List<int> kin) {
  final kinds = kin.length;
  final marks = <int>[];
  for (final title in titles) {
    final own = titleMark(title, kinds * 2);
    final last = marks.reversed.take(3).map((mark) => mark % kinds).toList();
    bool clear(int cloth) =>
        !last.contains(cloth) &&
        (last.isEmpty || kin[cloth] != kin[last.first]);
    var cloth = own % kinds;
    for (var turn = 0; turn < kinds && !clear(cloth); turn++) {
      cloth = (cloth + 3) % kinds;
    }
    marks.add(own ~/ kinds * kinds + cloth);
  }
  return marks;
}
