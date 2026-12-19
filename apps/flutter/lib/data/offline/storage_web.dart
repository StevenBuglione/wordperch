import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import 'storage.dart';

const available = true;
@JS('wordperchQueues.lock')
external JSPromise<JSAny?> _lock(JSFunction work);
@JS('wordperchQueues.send')
external JSPromise<JSAny?> _send(JSString kind, JSFunction work);

class PlatformStore implements QueueStore {
  @override
  Future<void> access(List<String> keys, Mutation change) async {
    await _lock(
      () {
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
      }.toJS,
    ).toDart;
  }

  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) async {
    await _send(kind.toJS, (() => work().toJS).toJS).toDart;
  }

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
