import 'dart:async';

import '../../domain/waiting_writes.dart';
import '../../domain/wire_values.dart';
import 'storage.dart';

enum QueueTrouble {
  noteUnsaved,
  noteWaiting,
  noteChanged,
  notesClosed,
  notesRefused,
  cardsWaiting,
  cardChanged,
  nothingKept,
  libraryNeeded,
  serverRefuses,
}

QueueTrouble? heldNotice(ApiFailure refusal, {bool long = false}) {
  if (needsLibrary(refusal)) return QueueTrouble.libraryNeeded;
  if (refusal.signedOut || refusal.libraryAway) return null;
  final passing = refusal.status >= 500 || refusal.status == 429;
  return long || !passing ? QueueTrouble.serverRefuses : null;
}

typedef QueueNotice = ({QueueTrouble trouble, int count});

const _away = 30, _refused = 900, _worthSaying = 60;

abstract class Replay {
  final _events = StreamController<void>.broadcast();
  Stream<void> get events => _events.stream;
  late final StoredQueue storage;
  bool active = true, _busy = false, _again = false;
  int _delay = 2;
  ApiFailure? _refusal;
  bool _told = false;
  Timer? _retry, _wait;
  void Function()? _cancel;
  void Function(QueueNotice notice)? notice;
  QueueTrouble get unstored;
  bool get pending;
  Future<void> send();
  void changes() {
    if (active) _events.add(null);
  }

  void start() {
    _cancel = storage.store.listen((key) {
      if (key.isEmpty || key == storage.key) unawaited(reload());
    });
    unawaited(reload());
  }

  Future<void> reload() async {
    try {
      await storage.refresh();
      if (!active) return;
      changes();
      sync();
    } on StorageFailure {
      if (active && pending) notice?.call((trouble: unstored, count: 1));
    }
  }

  Future<void> wake() {
    _wait?.cancel();
    _delay = 2;
    return reload();
  }

  void sync() {
    if (!active || !pending) return;
    _retry?.cancel();
    if (_busy) {
      _again = true;
      return;
    }
    if (_wait?.isActive ?? false) return;
    _busy = true;
    unawaited(_run());
  }

  void put(ApiFailure refusal) {
    if (refusal.status != 0) _refusal = refusal;
    if (refusal.wait case final wait?) {
      _wait?.cancel();
      _wait = Timer(wait, sync);
    }
  }

  void _tell() {
    final refusal = _refusal;
    if (refusal == null || _told) return;
    final trouble = heldNotice(refusal, long: _delay >= _worthSaying);
    if (trouble == null) return;
    _told = true;
    notice?.call((trouble: trouble, count: storage.items.length));
  }

  Future<void> _run() async {
    _refusal = null;
    try {
      await storage.drain(send);
    } on Object catch (_) {
      if (active) notice?.call((trouble: unstored, count: 1));
    } finally {
      _busy = false;
      if (active && pending) {
        if (_again) {
          _again = false;
          sync();
        } else {
          _tell();
          final longest = _refusal == null ? _away : _refused;
          _retry = Timer(Duration(seconds: _delay.clamp(2, longest)), sync);
          _delay = (_delay * 2).clamp(2, longest);
        }
      } else {
        _again = false;
        _delay = 2;
        _told = false;
      }
    }
  }

  void dispose() {
    active = false;
    _cancel?.call();
    _retry?.cancel();
    _wait?.cancel();
    unawaited(_events.close());
  }
}
