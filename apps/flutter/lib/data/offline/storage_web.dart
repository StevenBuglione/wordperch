import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import '../../domain/kept_entries.dart';
import 'storage.dart';

const available = true;
@JS('wordperchQueues.turn')
external JSPromise<JSAny?> _turn(
  JSFunction work,
  JSBoolean counted,
  JSFunction alone,
);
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

const _page = 'wordperch.', _entry = 'entry:';
const _copied = 'offline.copied', _alone = 'offline.alone';

String? _read(String key) => web.window.localStorage.getItem('$_page$key');

void _write(String key, String? value) {
  final local = web.window.localStorage;
  if (value == null) {
    local.removeItem('$_page$key');
  } else {
    local.setItem('$_page$key', value);
  }
  if (_read(key) != value) throw const StorageFailure();
}

Iterable<String> _keptOnPage() sync* {
  final local = web.window.localStorage;
  for (var i = 0; i < local.length; i++) {
    final name = local.key(i);
    if (name == null || !name.startsWith(_page)) continue;
    final key = name.substring(_page.length);
    if (isKeptEntry(key)) yield key;
  }
}

extension type _Answer._(JSObject _) implements JSObject {
  external factory _Answer({JSArray<JSString?> put, JSArray<JSString?> copy});
}

JSArray<JSString?> _pairs(Map<String, String?> values) => [
  for (final MapEntry(:key, :value) in values.entries) ...[
    key.toJS,
    value?.toJS,
  ],
].toJS;

class _Kept {
  _Kept(JSArray<JSString> held, {required bool foreign}) {
    final flat = held.toDart;
    for (var i = 0; i < flat.length; i += 2) {
      final name = flat[i].toDart, value = flat[i + 1].toDart;
      if (name == 'copied') {
        _count = int.parse(value);
      } else {
        _raw[name.substring(_entry.length)] = value;
      }
    }
    final reached = int.tryParse(_read(_copied) ?? '') ?? 0;
    final alone = _read(_alone) != null;
    if (foreign || alone) {
      for (final key in {..._raw.keys, ..._keptOnPage()}) {
        final before = _of(key);
        final next = KeptEntry.carried(
          key,
          before,
          _read(key),
          reached: reached,
          now: _count + 1,
        );
        if (!identical(next, before)) _put[key] = next;
      }
    }
    if (alone) _copies[_alone] = null;
    _whole = foreign || alone || reached != _count;
  }

  final _raw = <String, String>{};
  final _put = <String, KeptEntry>{};
  final _copies = <String, String?>{};
  int _count = 0;
  late final bool _whole;

  KeptEntry? _of(String key) =>
      _put[key] ??
      switch (_raw[key]) {
        final String raw => KeptEntry.decode(raw),
        null => null,
      };

  String? value(String key) => _of(key)?.value;

  void change(String key, String? value) =>
      _put[key] = KeptEntry.written(key, _of(key), value, _count + 1);

  _Answer answer(Iterable<String> asked) {
    final keys = _whole
        ? {..._raw.keys, ..._put.keys, ..._keptOnPage()}
        : {...asked, ..._put.keys};
    for (final key in keys) {
      final kept = value(key);
      if (_read(key) != kept) _copies[key] = kept;
    }
    final next = _put.isEmpty ? _count : _count + 1;
    if (_whole || _put.isNotEmpty) _copies[_copied] = '$next';
    return _Answer(
      put: _pairs({
        for (final MapEntry(:key, value: entry) in _put.entries)
          '$_entry$key': entry.encode(),
        if (_put.isNotEmpty) 'copied': '$next',
      }),
      copy: _pairs({
        for (final MapEntry(:key, :value) in _copies.entries)
          '$_page$key': value,
      }),
    );
  }
}

class PlatformStore implements QueueStore {
  @override
  Future<void> access(List<String> keys, Mutation change) => _asked((failed) {
    final counted = !keys.every(isKeptEntry);

    void mutate(_Kept? kept) {
      String? read(String key) =>
          kept != null && isKeptEntry(key) ? kept.value(key) : _read(key);
      final before = {for (final key in keys) key: read(key)};
      final entries = Map.of(before);
      change(entries);
      for (final key in keys) {
        final next = entries[key];
        if (next == before[key]) continue;
        if (kept != null && isKeptEntry(key)) {
          kept.change(key, next);
        } else {
          _write(key, next);
          if (isKeptEntry(key)) _write(_alone, '1');
        }
      }
    }

    T told<T>(T Function() work) {
      try {
        return work();
      } on Object catch (error, trace) {
        failed(error, trace);
        rethrow;
      }
    }

    JSObject inDatabase(JSArray<JSString> held, JSBoolean foreign) => told(() {
      final kept = _Kept(held, foreign: foreign.toDart);
      mutate(kept);
      return kept.answer(keys.where(isKeptEntry));
    });
    void onPage() => told(() => mutate(null));

    return _turn(inDatabase.toJS, counted.toJS, onPage.toJS);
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
