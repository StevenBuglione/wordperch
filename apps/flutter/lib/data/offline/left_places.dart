import 'dart:convert';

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
    _write(
      places,
      copy.id,
      copy.edition,
      place,
      order: order,
      finished: copy.layout != null && place.href == order.lastOrNull,
    );
  }

  static void _write(
    List<Json> places,
    String book,
    String edition,
    Checkpoint place, {
    required List<String> order,
    required bool finished,
  }) => places
    ..removeWhere((left) => left['bookId'] == book)
    ..add({
      'bookId': book,
      'editionId': edition,
      'operation': operationId(),
      'href': place.href,
      'offset': place.offset,
      'revision': place.revision,
      'order': order,
      if (finished) 'finished': true,
    });

  Future<void> keep(SavedCopy copy) =>
      _places.update((places) => _put(places, copy));

  Future<void> leave(
    String book,
    String edition,
    Checkpoint place, {
    required List<String> order,
    required bool finished,
  }) => _places.update(
    (places) =>
        _write(places, book, edition, place, order: order, finished: finished),
  );

  Future<bool> holds(String book) =>
      _places.update((places) => places.any((left) => left['bookId'] == book));

  Future<void> arrived(String book) => _places.update(
    (places) => places.removeWhere((left) => left['bookId'] == book),
  );

  Future<int> send({
    required Future<bool> Function(String book) refused,
    required Future<bool> Function() mine,
    String? only,
  }) async {
    await _places.refresh();
    var sent = 0;
    for (final place in _places.items) {
      if (only != null && place['bookId'] != only) continue;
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

  static bool _beyond(Json left, Checkpoint remote) {
    final order = (left['order'] as List?) ?? const [];
    final mine = order.indexOf(left['href']);
    final theirs = order.indexOf(remote.href);
    if (mine < 0 || theirs < 0) return false;
    return mine > theirs ||
        mine == theirs && (left['offset'] as int) > remote.offset;
  }

  Future<bool> _save(Json place) async {
    final progress = Progress(api, place['editionId'] as String, reader);
    final remote = await progress.current();
    if (remote != null &&
        remote.revision != place['revision'] &&
        !_beyond(place, remote)) {
      return false;
    }
    final href = place['href'] as String;
    final result = await progress.save(
      href: href,
      offset: place['offset'] as int,
      revision: remote?.revision ?? 0,
      key: place['operation'] as String,
    );
    if (!result.moved && place['finished'] == true) {
      try {
        await progress.complete(href, 'page');
      } on ApiFailure catch (_) {}
    }
    return !result.moved;
  }
}
