import 'dart:async';
import 'dart:convert';

import 'package:uuid/uuid.dart';

import '../../domain/waiting_writes.dart';
import '../api.dart';
import 'note_changes.dart';
import 'replay.dart';
import 'storage.dart';

bool retryNote(ApiFailure e) =>
    e.unavailable ||
    e.libraryRejected ||
    e.code.startsWith('http_') ||
    const {
      'checkpoint_reader_changed',
      'sign_in_required',
      'reader_session_expired',
      'no_library',
    }.contains(e.code);

typedef SubmitNote = Future<Json?> Function(Json operation);

class NoteQueue extends Replay with NoteChanges {
  NoteQueue(QueueStore store, String owner, this.verify, this.submit)
    : legacy = StoredQueue(store, 'notes.waiting', validNote) {
    storage = StoredQueue(store, 'notes.waiting.$owner', validNote);
  }
  final Future<bool> Function() verify;
  final SubmitNote submit;
  final StoredQueue legacy;
  void Function()? _cancel;
  final taken = <String, Json>{};
  final removed = <String>{};
  final _closed = <String>{}, _passed = <String>{};
  @override
  QueueTrouble get unstored => QueueTrouble.noteUnsaved;
  Set<String> get blocked => waiting
      .where((v) => v['conflict'] == true)
      .map((v) => v['id'] as String)
      .toSet();
  @override
  bool get pending {
    final skipped = blocked;
    return waiting.any(
      (v) => !skipped.contains(v['id']) && !_closed.contains(v['bookId']),
    );
  }

  bool _rests(Json op) =>
      _closed.contains(op['bookId']) || _passed.contains(op['id']);

  @override
  Future<void> reload() {
    _closed.clear();
    return super.reload();
  }

  @override
  void start() {
    super.start();
    _cancel = storage.store.listen((key) {
      if (key == legacy.key || key.isEmpty) unawaited(_legacy());
    });
    unawaited(_legacy());
  }

  @override
  void dispose() {
    _cancel?.call();
    super.dispose();
  }

  Future<void> _legacy() async {
    try {
      await legacy.refresh();
      changes();
    } on StorageFailure {
      return;
    }
  }

  Future<void> _recoverFrom(StoredQueue legacy) async {
    if (legacy.key != 'notes.waiting' ||
        !identical(storage.store, legacy.store)) {
      throw const StorageFailure();
    }
    try {
      await storage.store.access([storage.key, legacy.key], (bucket) {
        if (!active) throw const StorageFailure();
        final current = storage.decode(bucket[storage.key]);
        final old = legacy.decode(bucket[legacy.key]);
        final known = current.map((v) => v['id']).toSet();
        final moved = old.where((v) => !known.contains(v['id']));
        if (moved.isEmpty) return;
        bucket[storage.key] = jsonEncode([
          ...current,
          for (final op in moved)
            {
              ...op,
              if (op['kind'] == 'change' && op['expectedRevision'] == null)
                'conflict': true,
            },
        ]);
        final left = old.where((v) => known.contains(v['id'])).toList();
        bucket[legacy.key] = left.isEmpty ? null : jsonEncode(left);
      });
    } on Object catch (_) {
      throw const StorageFailure();
    }
    await legacy.refresh();
    await reload();
  }

  Future<void> recover() async {
    if (!active || !await verify() || !active) {
      throw const ApiFailure(409, 'checkpoint_reader_changed');
    }
    await _recoverFrom(legacy);
  }

  void local([ApiFailure? refused]) {
    if (!active) return;
    final trouble = refused != null && needsLibrary(refused)
        ? QueueTrouble.libraryNeeded
        : QueueTrouble.noteWaiting;
    notice?.call((trouble: trouble, count: 1));
  }

  void remember(Json result) {
    if (!active) return;
    final id = result['id'] as String;
    taken[id] = result;
    removed.remove(id);
    changes();
  }

  void forget(String id) {
    if (!active) return;
    taken.remove(id);
    removed.add(id);
    changes();
  }

  Future<Json?> _begin() => storage.update((current) {
    if (!active) return null;
    final skip = current
        .where((v) => v['conflict'] == true)
        .map((v) => v['id'])
        .toSet();
    final index = current.indexWhere(
      (v) => !skip.contains(v['id']) && !_rests(v),
    );
    if (index < 0) return null;
    final next = current[index];
    if (next['attempted'] == true) return next;
    return current[index] = {
      ...next,
      'attempted': true,
      'operation': next['operation'] ?? const Uuid().v4(),
    };
  });
  Future<bool> _setAside(Json refused) => storage.update((current) {
    final i = current.indexWhere((item) => same.equals(item, refused));
    if (!active || i < 0) return false;
    current[i] = {...refused, 'away': true};
    return true;
  });
  @override
  Future<void> send() async {
    try {
      if (!active || !await verify()) return;
    } on ApiFailure catch (e) {
      put(e);
      return;
    } on Object catch (_) {
      return;
    }
    _passed.clear();
    int refused = 0, kept = 0;
    while (active) {
      final next = await _begin();
      if (!active || next == null) break;
      var conflict = false, rejected = false;
      Json? result;
      try {
        result = await submit(next);
        if (next['kind'] != 'delete' &&
            (result?['id'] != next['id'] ||
                result?['bookId'] != next['bookId'])) {
          break;
        }
      } on ApiFailure catch (e) {
        if (!active) break;
        if (holdsForAll(e)) {
          put(e);
          break;
        }
        if (e.code == 'book_not_found' && next['kind'] != 'delete') {
          _closed.add(next['bookId'] as String);
          if (next['away'] != true && await _setAside(next)) kept++;
          continue;
        }
        conflict = next['kind'] == 'change' && e.code == 'note_changed';
        final gone = next['kind'] == 'delete' && e.code == 'note_not_found';
        rejected = !gone && !conflict;
        if (rejected && !neverStorable(e)) {
          put(e);
          _passed.add(next['id'] as String);
          continue;
        }
      } on Object catch (_) {
        break;
      }
      if (!active) break;
      final acknowledged = await storage.update((current) {
        final i = current.indexWhere((item) => same.equals(item, next));
        if (!active || i < 0) return false;
        if (conflict) {
          current[i] = {...next, 'conflict': true};
        } else {
          current.removeAt(i);
        }
        return true;
      });
      if (!active || !acknowledged) continue;
      if (conflict) {
        notice?.call((trouble: QueueTrouble.noteChanged, count: 1));
      } else if (rejected) {
        refused++;
      } else if (result != null) {
        remember(result);
        continue;
      } else {
        forget(next['id'] as String);
        continue;
      }
      changes();
    }
    if (active && kept > 0) {
      notice?.call((trouble: QueueTrouble.notesClosed, count: kept));
    }
    if (active && refused > 0) {
      notice?.call((trouble: QueueTrouble.notesRefused, count: refused));
    }
  }
}
