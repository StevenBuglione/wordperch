import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import 'api.dart';
import 'notes.dart';

typedef KeptAnswer = ({Annotation note, bool made});

class KeptAnswers extends ChangeNotifier {
  KeptAnswers(this.notes) {
    notes.onChange = _changed;
  }
  static const fresh = Duration(seconds: 30);

  final Annotations notes;
  final _books = <String, Map<String, Annotation>>{};
  final _read = <String, DateTime>{};
  final _reading = <String, Future<void>>{};
  int _changes = 0;

  static String idOf(String answer) =>
      const Uuid().v5(Namespace.oid.value, 'answer $answer');

  Annotation? of(String book, String answer) => _books[book]?[idOf(answer)];

  Future<void> look(String book) async {
    final at = _read[book];
    if (at != null && DateTime.now().difference(at) < fresh) return;
    await _refresh(book);
  }

  Future<KeptAnswer> keep(String book, String answer, Json passage) async {
    final id = idOf(answer);
    var absent = false;
    try {
      if (await _stored(book, id) case final note?) {
        _hold(book, id, note);
        return (note: note, made: false);
      }
      absent = true;
    } on Object catch (_) {
      absent = false;
    }
    final note = await notes.add(book, {...passage, 'id': id});
    _hold(book, id, note);
    final made = absent && _untouched(note, id, passage['body'] as String);
    return (note: note, made: made);
  }

  Future<bool> undo(String book, String answer, String body) async {
    final id = idOf(answer);
    final note = await _stored(book, id);
    if (note == null) {
      _changed(id, null);
      return true;
    }
    if (!_untouched(note, id, body)) {
      _hold(book, id, note);
      return false;
    }
    try {
      await notes.submit({
        'kind': 'delete',
        'id': id,
        'expectedRevision': note.revision,
      });
    } on ApiFailure catch (e) {
      if (e.code != 'note_changed') rethrow;
      if (await _stored(book, id) case final changed?) _hold(book, id, changed);
      return false;
    }
    notes.queue?.forget(id);
    return true;
  }

  Future<Annotation?> _stored(String book, String id) async {
    final note = (await notes.remote(
      book,
    )).where((note) => note['id'] == id).firstOrNull;
    return note == null ? null : Annotation.fromJson(note);
  }

  bool _untouched(Annotation note, String id, String body) =>
      note.id == id &&
      note.revision == 1 &&
      note.body.trim() == body.trim() &&
      !(notes.queue?.contains(id) ?? false);

  void _hold(String book, String id, Annotation note) {
    (_books[book] ??= {})[id] = note;
    _tell();
  }

  Future<void> _refresh(String book) async {
    try {
      await (_reading[book] ??= _load(book));
    } finally {
      unawaited(_reading.remove(book));
    }
  }

  Future<void> _load(String book) async {
    try {
      late Map<String, Annotation> found;
      int before;
      do {
        before = _changes;
        found = {for (final note in await notes.all(book)) note.id: note};
      } while (before != _changes);
      _books[book] = {
        for (final MapEntry(:key, :value) in (_books[book] ?? {}).entries)
          key: ?found[value.id],
        ...found,
      };
      _read[book] = DateTime.now();
      notifyListeners();
    } on Object catch (_) {
      return;
    }
  }

  void _changed(String id, Annotation? note) {
    for (final kept in _books.values) {
      if (note == null) {
        kept.removeWhere((_, held) => held.id == id);
      } else {
        kept.updateAll((_, held) => held.id == id ? note : held);
      }
    }
    _tell();
  }

  void _tell() {
    _changes++;
    notifyListeners();
  }
}
