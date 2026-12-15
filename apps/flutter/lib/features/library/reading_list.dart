import 'package:flutter/foundation.dart';
import 'package:collection/collection.dart';
import '../../catalog/samples.dart';
import '../../domain/book.dart';

typedef Position = ({int chapter, int word});
typedef Completion = ({int book, int rank});

/// Per-profile reading order. Inspecting a cover never starts its book.
class ReadingList extends ChangeNotifier {
  ReadingList(this.books);
  ReadingList.sample(this.books) {
    _seed();
  }

  void resetSample() {
    _empty();
    _seed();
    revision++;
    notifyListeners();
  }

  void _seed() {
    _started.addAll([0, 1, 3, 15]);
    _completed.addAll([13, 14]);
    _positions[0] = (chapter: 6, word: 0);
    _positions[15] = (chapter: 0, word: 5);
  }

  final List<Book> books;
  int revision = 0;
  final _started = <int>[];
  final _completed = <int>{};
  final _positions = <int, Position>{};
  final bookmarks = <({int id, Position position})>{};
  int? get lastRead => _started.firstOrNull;
  List<int> get alsoReading => _started.skip(1).toList();
  bool started(int id) => _started.contains(id);
  bool finished(int id) => _completed.contains(id);
  Position at(int id) => _positions[id] ?? (chapter: 0, word: 0);

  void _empty() {
    _started.clear();
    _completed.clear();
    _positions.clear();
    bookmarks.clear();
  }

  void clear() {
    _empty();
    revision++;
    notifyListeners();
  }

  void begin(int id, {int? chapter}) {
    if (_completed.remove(id)) _positions.remove(id);
    _started.remove(id);
    _started.insert(0, id);
    if (chapter != null && chapter != at(id).chapter) {
      _positions[id] = (chapter: chapter, word: 0);
    }
    revision++;
    notifyListeners();
  }

  void record(int id, Position mark) {
    if (mark == at(id)) return;
    _positions[id] = mark;
  }

  Completion? finish(int id) {
    if (!_completed.add(id)) return null;
    final rank = _started.indexOf(id);
    _started.remove(id);
    revision++;
    notifyListeners();
    return (book: id, rank: rank);
  }

  void undo(Completion receipt) {
    if (!_completed.remove(receipt.book)) return;
    if (receipt.rank >= 0) {
      _started.insert(receipt.rank.clamp(0, _started.length), receipt.book);
    }
    revision++;
    notifyListeners();
  }

  int progress(int id) {
    if (finished(id)) return 100;
    if (!started(id)) return 0;
    final p = at(id);
    if (id == 0) {
      final left = p.chapter == durations.length - 1
          ? 12
          : durations.skip(p.chapter).sum;
      return (durations.sum - left) * 100 ~/ durations.sum;
    }
    final last = books[id].line.split(' ').length - 1;
    return last == 0 ? 0 : (p.word * 100 ~/ last).clamp(0, 99);
  }

  List<int> volumes(String name) => [
    for (final (i, b) in books.indexed)
      if (b.series == name) i,
  ]..sortBy<num>((i) => books[i].volume!);
  int? current(List<int> ids) =>
      _started.firstWhereOrNull(ids.contains) ??
      ids.firstWhereOrNull((id) => !finished(id));
  int? next(List<int> ids, int active) =>
      ids.skip(ids.indexOf(active) + 1).firstWhereOrNull((id) => !finished(id));
}
