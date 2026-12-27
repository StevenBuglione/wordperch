import 'package:material_ui/material_ui.dart';

import 'tones.dart';

const hues = [
  Color(0xffffbf54),
  Color(0xff70d9ce),
  Color(0xffc6a3ff),
  Color(0xfffa96ba),
];

const colorNames = ['Original', 'Amber', 'Sea glass', 'Lilac', 'Rose'];

class ReaderPreferences extends ChangeNotifier {
  int font = 0, pivot = 0, line = 0, face = 0, language = 0;
  bool space = false, wordSaved = false, keepTranslation = false;
  final _highlights = <(int, int), int>{};
  Color get pivotColor => pivot == 0 ? gold : hues[pivot - 1];
  Color get lineColor => line == 0 ? gold : hues[line - 1];
  int? mark(int book, int chapter) => _highlights[(book, chapter)];
  void highlight(int book, int chapter, int? index) {
    if (index == null) {
      _highlights.remove((book, chapter));
    } else {
      _highlights[(book, chapter)] = index;
    }
    notifyListeners();
  }

  void change(void Function() set) {
    set();
    notifyListeners();
  }
}
