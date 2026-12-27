import 'dart:convert';

import '../api.dart';
import '../progress.dart';
import '../which_reading.dart';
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
    : _places = StoredQueue(store, keyFor(owner), _validPlace);
  final StoredQueue _places;
  final Api api;
  final String reader;

  static String keyFor(String owner) => 'places.left.$owner';

  static String? adding(String? kept, Iterable<SavedCopy> copies) {
    final places = (jsonDecode(kept ?? '[]') as List).cast<Json>().toList();
    for (final copy in copies) {
      _put(places, copy);
    }
    return places.isEmpty ? null : jsonEncode(places);
  }

  static void _put(List<Json> places, SavedCopy copy) {
    final place = copy.place!, order = copy.order;
    places
      ..removeWhere((left) => left['bookId'] == copy.id)
      ..add({
        'bookId': copy.id,
        'editionId': copy.edition,
        'operation': operationId(),
        'href': place.href,
        'offset': place.offset,
        'revision': place.revision,
        ...copy.reading.kept,
        'order': order,
        if (copy.layout != null && place.href == order.lastOrNull)
          'finished': true,
      });
  }

  Future<void> keep(SavedCopy copy) =>
      _places.update((places) => _put(places, copy));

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
        final arrived = await _save(place);
        if (arrived == null) continue;
        if (arrived) sent++;
      } on ApiFailure catch (failure) {
        if (retryNote(failure) || failure.code == 'book_not_found') continue;
      }
      await remove(place);
    }
    return sent;
  }

  Future<({String edition, String href, int offset, int revision, Json row})?>
  of(String book) async {
    await _places.refresh();
    final row = _places.items
        .where((left) => left['bookId'] == book)
        .firstOrNull;
    return row == null
        ? null
        : (
            edition: row['editionId'] as String,
            href: row['href'] as String,
            offset: row['offset'] as int,
            revision: row['revision'] as int,
            row: row,
          );
  }

  Future<void> remove(Json row) => _places.update(
    (places) => places.removeWhere((left) => same.equals(left, row)),
  );

  static bool _beyond(Json left, Checkpoint remote) {
    final order = (left['order'] as List?) ?? const [];
    final mine = order.indexOf(left['href']);
    final theirs = order.indexOf(remote.href);
    if (mine < 0 || theirs < 0) return false;
    return mine > theirs ||
        mine == theirs && (left['offset'] as int) > remote.offset;
  }

  Future<bool?> _save(Json place) async {
    final progress = Progress(api, place['editionId'] as String, reader);
    final remote = await progress.current(), reading = readingIn(place);
    if (reading.isOver(progress.began, revision: place['revision'] as int)) {
      return null;
    }
    if (remote != null &&
        remote.revision != place['revision'] &&
        !reading.begins &&
        !_beyond(place, remote)) {
      return false;
    }
    final href = place['href'] as String;
    final result = await progress.save(
      href: href,
      offset: place['offset'] as int,
      revision: remote?.revision ?? 0,
      key: place['operation'] as String,
      reading: reading,
    );
    if (!result.moved && place['finished'] == true) {
      try {
        await progress.complete(href, 'page');
      } on ApiFailure catch (_) {}
    }
    return !result.moved;
  }
}
