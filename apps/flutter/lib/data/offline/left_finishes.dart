import '../api.dart';
import 'notes.dart' show retryNote;
import 'storage.dart';

bool _validFinish(Json left) =>
    left['bookId'] is String && left['at'] is int && left['over'] is bool;

class LeftFinishes {
  LeftFinishes(QueueStore store, String owner)
    : _queue = StoredQueue(store, 'places.left.finished.$owner', _validFinish);
  final StoredQueue _queue;

  Future<void> keep(String book, {required bool over, DateTime? at}) {
    final when = (at ?? DateTime.now()).millisecondsSinceEpoch ~/ 1000;
    return _queue.update(
      (all) => all.add({'bookId': book, 'at': when, 'over': over}),
    );
  }

  Future<void> send(
    Api api, {
    required Future<bool> Function(String book) refused,
    required Future<bool> Function() mine,
  }) async {
    await _queue.refresh();
    for (final left in _queue.items) {
      final book = left['bookId'] as String, over = left['over'] as bool;
      if (await refused(book)) continue;
      if (!await mine()) return;
      try {
        await api.call(
          Operation.readerMarkBook,
          path: {'id': book},
          finishedAt: over ? left['at'] as int : null,
          body: {'finished': over},
        );
      } on ApiFailure catch (failure) {
        if (retryNote(failure)) return;
        if (failure.code == 'book_not_found') continue;
      }
      await _queue.update(
        (all) => all.removeAt(all.indexWhere((one) => same.equals(one, left))),
      );
    }
  }
}
