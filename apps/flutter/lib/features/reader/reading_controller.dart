import 'dart:async';
import 'package:flutter/material.dart';
import '../../books.dart';
import '../../kit.dart';
import '../library/reading_list.dart';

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

/// One controller per open reader. The shelf, bookmarks and lookup tools share the same position.
class ReadingController extends ChangeNotifier {
  ReadingController(
    this.session,
    this.id, {
    this.narrated = false,
    this.rate = 0,
  }) : chapter = session.reading.at(id).chapter,
       reading = session.reading;
  final Session session;
  final int id, chapter;
  final ReadingList reading;
  final bool narrated;
  int rate;
  Timer? _timer;
  bool get active => _timer != null;
  String get title => books[id].title;
  String get heading => id == 0 ? chapters[chapter] : 'Preview';
  late final String text = id == 0 ? excerpts[chapter] : books[id].line;
  late final words = text.split(RegExp(r'\s+'));
  int get last => words.length - 1;
  int get word => reading.at(id).word.clamp(0, last);
  String get current => words[word];
  int get wpm => session.wpm;
  int get remaining => ((last - word) * 60 / wpm).ceil();
  double get progress => last == 0 ? 1 : word / last;
  bool get bookmarked => reading.bookmarks.contains((
    id: id,
    position: (chapter: chapter, word: word),
  ));
  void bookmark() {
    final key = (id: id, position: (chapter: chapter, word: word));
    if (!reading.bookmarks.remove(key)) reading.bookmarks.add(key);
    notifyListeners();
  }

  void _put(int value) {
    reading.record(id, (chapter: chapter, word: value.clamp(0, last)));
  }

  void seek(int value) {
    _stop();
    _put(value);
    notifyListeners();
  }

  void sentence(int sign) {
    bool starts(int i) =>
        i == 0 || RegExp(r'''[.!?…]["’”']?$''').hasMatch(words[i - 1]);
    for (int i = word + sign; i >= 0 && i <= last; i += sign) {
      if (starts(i)) {
        seek(i);
        return;
      }
    }
    seek(sign < 0 ? 0 : last);
  }

  void pace(int speed) {
    session.wpm = speed.clamp(150, 900);
    if (active) _schedule();
    notifyListeners();
  }

  void changeRate(int value) {
    rate = value;
    if (active) _schedule();
    notifyListeners();
  }

  void _schedule() {
    _stop();
    final ms = narrated ? 470 - 70 * rate : (60000 / wpm).round();
    _timer = Timer.periodic(Duration(milliseconds: ms), (_) {
      if (word == last || reading.at(id).chapter != chapter) {
        pause();
        return;
      }
      _put(word + 1);
      notifyListeners();
    });
  }

  void _stop() {
    _timer?.cancel();
    _timer = null;
  }

  void pause() {
    if (!active) return;
    _stop();
    notifyListeners();
  }

  void toggle() {
    if (active) {
      pause();
      return;
    }
    if (word == last) _put(0);
    _schedule();
    notifyListeners();
  }

  @override
  void dispose() {
    _stop();
    super.dispose();
  }
}
