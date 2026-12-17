import 'dart:async';

import 'storage.dart';

/// One retry loop per signed-in owner and kind. Storage events from another
/// tab can wake it, but a reply arriving after sign-out cannot acknowledge work.
abstract class Replay {
  final _events = StreamController<void>.broadcast();
  Stream<void> get events => _events.stream;
  late final StoredQueue storage;
  bool active = true, _busy = false, _again = false;
  int _delay = 2;
  Timer? _retry;
  void Function()? _cancel;
  void Function(String message)? notice;
  String get storageMessage;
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
      if (active && pending) notice?.call(storageMessage);
    }
  }

  void sync() {
    if (!active || !pending) return;
    _retry?.cancel();
    if (_busy) {
      _again = true;
      return;
    }
    _busy = true;
    unawaited(_run());
  }

  Future<void> _run() async {
    try {
      await storage.drain(send);
    } catch (_) {
      if (active) notice?.call(storageMessage);
    } finally {
      _busy = false;
      if (active && pending) {
        if (_again) {
          _again = false;
          sync();
        } else {
          _retry = Timer(Duration(seconds: _delay), sync);
          _delay = (_delay * 2).clamp(2, 30);
        }
      } else {
        _again = false;
        _delay = 2;
      }
    }
  }

  void dispose() {
    active = false;
    _cancel?.call();
    _retry?.cancel();
    _events.close();
  }
}
