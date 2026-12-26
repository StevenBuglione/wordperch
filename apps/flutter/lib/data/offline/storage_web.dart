import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import 'storage.dart';

const available = true;
@JS('wordperchQueues.lock')
external JSPromise<JSAny?> _lock(JSFunction work);
@JS('wordperchQueues.send')
external JSPromise<JSAny?> _send(JSString kind, JSFunction work);

Future<void> _asked(
  JSPromise<JSAny?> Function(void Function(Object, StackTrace) failed) ask,
) async {
  (Object, StackTrace)? failure;
  try {
    await ask((error, trace) => failure = (error, trace)).toDart;
  } on Object catch (error, trace) {
    failure ??= (const StorageFailure(), trace);
  }
  if (failure case (final error, final trace)) {
    Error.throwWithStackTrace(error, trace);
  }
}

class PlatformStore implements QueueStore {
  @override
  Future<void> access(List<String> keys, Mutation change) => _asked((failed) {
    void mutate() {
      try {
        final local = web.window.localStorage;
        String? read(String key) => local.getItem('wordperch.$key');
        final before = {for (final key in keys) key: read(key)};
        final entries = Map.of(before);
        change(entries);
        for (final key in keys) {
          final next = entries[key];
          if (next == before[key]) continue;
          if (next == null) {
            local.removeItem('wordperch.$key');
          } else {
            local.setItem('wordperch.$key', next);
          }
          if (read(key) != next) throw const StorageFailure();
        }
      } on Object catch (error, trace) {
        failed(error, trace);
        rethrow;
      }
    }

    return _lock(mutate.toJS);
  });

  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) =>
      _asked((failed) {
        Future<void> turn() async {
          try {
            await work();
          } on Object catch (error, trace) {
            failed(error, trace);
          }
        }

        return _send(kind.toJS, (() => turn().toJS).toJS);
      });

  @override
  void Function() listen(void Function(String key) changed) {
    final w = web.window;
    final storage = ((web.StorageEvent event) {
      final key = event.key;
      if (key == null) {
        changed('');
      } else if (key.startsWith('wordperch.notes.waiting.') ||
          key.startsWith('wordperch.cards.waiting.') ||
          key == 'wordperch.notes.waiting') {
        changed(key.substring('wordperch.'.length));
      }
    }).toJS;
    final refresh = ((web.Event _) => changed('')).toJS;
    w.addEventListener('storage', storage);
    w.addEventListener('online', refresh);
    w.addEventListener('pageshow', refresh);
    return () {
      w.removeEventListener('storage', storage);
      w.removeEventListener('online', refresh);
      w.removeEventListener('pageshow', refresh);
    };
  }
}
