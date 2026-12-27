import 'dart:convert';

import '../../domain/waiting_writes.dart';
import '../api.dart';
import '../asked_place.dart';
import '../progress.dart';
import '../which_reading.dart';
import 'saved_copy.dart';
import 'storage.dart';

bool _validPlace(Json place) =>
    place['bookId'] is String &&
    place['editionId'] is String &&
    place['operation'] is String &&
    place['href'] is String &&
    place['offset'] is int &&
    place['revision'] is int;

typedef WaitsHere = ({Checkpoint place, WhichReading reading});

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
      reading: copy.reading,
      asked: copy.asked,
    );
  }

  static void _write(
    List<Json> places,
    String book,
    String edition,
    Checkpoint place, {
    required List<String> order,
    required bool finished,
    required WhichReading reading,
    AskedPlace? asked,
  }) => places
    ..removeWhere((left) => left['bookId'] == book)
    ..add({
      'bookId': book,
      'editionId': edition,
      'operation': operationId(),
      'href': place.href,
      'offset': place.offset,
      'revision': place.revision,
      ...reading.kept,
      ...keptAsked(asked),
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
    WhichReading reading = anyReading,
    AskedPlace? asked,
  }) => _places.update(
    (places) => _write(
      places,
      book,
      edition,
      place,
      order: order,
      finished: finished,
      reading: reading,
      asked: asked,
    ),
  );

  Future<bool> holds(String book) =>
      _places.update((places) => places.any((left) => left['bookId'] == book));

  static bool _isAt(Json left, WaitsHere waits) =>
      left['href'] == waits.place.href &&
      left['offset'] == waits.place.offset &&
      left['revision'] == waits.place.revision &&
      readingIn(left) == waits.reading;

  Future<void> settled(String book, WaitsHere waits) => _places.update(
    (places) => places.removeWhere(
      (left) => left['bookId'] == book && _isAt(left, waits),
    ),
  );

  Future<void> arrived(String book, {int? began, bool begins = false}) =>
      _places.update(
        (places) => places.removeWhere(
          (left) =>
              left['bookId'] == book &&
              (begins ||
                  !readingIn(
                    left,
                  ).isOver(began, revision: left['revision'] as int)),
        ),
      );

  Future<int> send({
    required Future<bool> Function(String book) refused,
    required Future<bool> Function() mine,
    void Function(ApiFailure refusal)? held,
    String? only,
  }) async {
    await _places.refresh();
    var sent = 0;
    for (final left in _places.items) {
      if (only != null && left['bookId'] != only) continue;
      if (await refused(left['bookId'] as String)) continue;
      if (!await mine()) return sent;
      var place = left;
      try {
        final progress = Progress(api, left['editionId'] as String, reader);
        final settled = await _askAgain(progress, left);
        if (settled?.all ?? false) {
          await _finish(progress, left);
          sent++;
        } else {
          if (settled != null) {
            place = await _now(left, settled);
          }
          final arrived = await _save(progress, place);
          if (arrived == null) continue;
          if (arrived) sent++;
        }
      } on ApiFailure catch (failure) {
        if (!neverStorable(failure)) {
          held?.call(failure);
          if (holdsForAll(failure)) return sent;
          continue;
        }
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

  static Future<Settled?> _askAgain(Progress progress, Json left) =>
      progress.askAgain(
        askedIn(left),
        href: left['href'] as String,
        offset: left['offset'] as int,
        revision: left['revision'] as int,
        reading: readingIn(left),
      );

  Future<Json> _now(Json left, Settled settled) async {
    final now = {
      for (final MapEntry(:key, :value) in left.entries)
        if (!key.startsWith('place')) key: value,
      'revision': settled.revision,
      ...settled.reading.kept,
    };
    await _places.update((places) {
      final at = places.indexWhere((other) => same.equals(other, left));
      if (at >= 0) places[at] = now;
    });
    return now;
  }

  static Future<void> _finish(Progress progress, Json left) async {
    if (left['finished'] != true) return;
    try {
      await progress.complete(left['href'] as String, 'page');
    } on ApiFailure catch (_) {}
  }

  Future<bool?> _save(Progress progress, Json place) async {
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
    if (!result.moved) await _finish(progress, place);
    return !result.moved;
  }
}
