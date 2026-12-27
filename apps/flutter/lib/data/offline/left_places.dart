import '../api.dart';
import '../progress.dart';
import 'notes.dart' show retryNote;
import 'saved_copy.dart';
import 'storage.dart';

bool _validPlace(Json place) =>
    place['bookId'] is String &&
    place['editionId'] is String &&
    place['operation'] is String &&
    place['href'] is String &&
    place['offset'] is int &&
    place['revision'] is int;

class LeftPlaces {
  LeftPlaces(QueueStore store, String owner, this.api, this.reader)
    : _places = StoredQueue(store, 'places.left.$owner', _validPlace);
  final StoredQueue _places;
  final Api api;
  final String reader;

  Future<void> keep(SavedCopy copy) => _places.update((places) {
    final place = copy.place!;
    places
      ..removeWhere((left) => left['bookId'] == copy.id)
      ..add({
        'bookId': copy.id,
        'editionId': copy.edition,
        'operation': operationId(),
        'href': place.href,
        'offset': place.offset,
        'revision': place.revision,
      });
  });

  Future<int> send({
    required Future<bool> Function(String book) refused,
    required Future<bool> Function() mine,
  }) async {
    await _places.refresh();
    var sent = 0;
    for (final place in _places.items) {
      if (await refused(place['bookId'] as String)) continue;
      if (!await mine()) return sent;
      try {
        if (await _save(place)) sent++;
      } on ApiFailure catch (failure) {
        if (retryNote(failure) || failure.code == 'book_not_found') continue;
      }
      await _places.update(
        (places) => places.removeWhere((left) => same.equals(left, place)),
      );
    }
    return sent;
  }

  Future<bool> _save(Json place) async {
    final progress = Progress(api, place['editionId'] as String, reader);
    final remote = await progress.current();
    if (remote != null && remote.revision != place['revision']) return false;
    final result = await progress.save(
      href: place['href'] as String,
      offset: place['offset'] as int,
      revision: remote?.revision ?? 0,
      key: place['operation'] as String,
    );
    return !result.moved;
  }
}
