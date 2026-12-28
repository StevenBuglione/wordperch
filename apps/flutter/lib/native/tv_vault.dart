import 'dart:async';

import 'package:flutter/services.dart';

import '../data/app_lock.dart';
import '../data/native_session.dart';

const lastServer = 'last-server';

abstract interface class FragileVault implements CookieVault {
  bool lost(String key);
}

abstract interface class Compartment implements CookieVault {
  Future<Map<String, String>> all();
  Future<void> add(String except, Map<String, String> others);
  Future<void> clear();
}

class TvVault implements FragileVault {
  TvVault._(
    this._open,
    this.channel, {
    required this.secrets,
    required String? kept,
    required String? current,
    required this.pauses,
  }) : _kept = kept,
       _inner = _open(current);

  static Future<TvVault> open(
    Compartment Function(String? name) compartment,
    MethodChannel channel, {
    required String? kept,
    MethodChannel secrets = const MethodChannel('wordperch/vault'),
    List<Duration> pauses = const [
      Duration(milliseconds: 250),
      Duration(seconds: 1),
    ],
  }) async {
    final state = await secrets.invokeMapMethod<String, String?>('state');
    final vault = TvVault._(
      compartment,
      channel,
      secrets: secrets,
      kept: kept,
      current: state?['current'],
      pauses: pauses,
    );
    if (state?['begun'] case final begun?) {
      await vault._finish(begun, state?['except'] ?? '');
    }
    return vault;
  }

  final Compartment Function(String? name) _open;
  final MethodChannel channel, secrets;
  final List<Duration> pauses;
  final _lost = <String>{};
  Compartment _inner;
  Future<void> _line = Future.value();
  String? _kept, _owedServer;
  bool _opened = false, _tired = false, _emptied = false, _waiting = false;

  Future<void> _finish(String begun, String except) async {
    final next = _open(begun), before = _inner;
    try {
      if ((await _patiently(next.all)).isNotEmpty) {
        _inner = next;
        await _settle(before, next, except);
      }
    } on PlatformException catch (_) {
      _waiting = identical(_inner, before);
    }
    if (identical(_inner, before)) _opened = _tired = false;
  }

  Future<void> _settle(
    Compartment before,
    Compartment next,
    String except,
  ) async {
    Map<String, String> others;
    try {
      others = await before.all();
    } on PlatformException catch (_) {
      others = const {};
    }
    await next.add(except, others);
    await secrets.invokeMethod<void>('settle');
    _waiting = false;
  }

  Future<void> _renew(Compartment broken, String key, String? value) {
    final result = _line.then((_) async {
      if (!identical(broken, _inner)) return _inner.write(key, value);
      final next = _open(await secrets.invokeMethod<String>('begin', key));
      await next.write(key, value);
      if (await next.read(key) != value) {
        throw PlatformException(code: 'unavailable');
      }
      final server = _owedServer ?? _kept;
      if (value != null && server != null) {
        await next.write(lastServer, server);
      }
      await _settle(broken, next, key);
      _inner = next;
      _opened = true;
    });
    _line = result.then<void>((_) {}, onError: (Object _) {});
    return result;
  }

  Future<void> clear() async {
    await _inner.clear();
    await secrets.invokeMethod<void>('drop');
  }

  @override
  bool lost(String key) => _emptied || _lost.contains(key);

  @override
  Future<String?> read(String key) async {
    if (key == lastServer && _owedServer != null) return _owedServer;
    final String? value;
    try {
      value = await _patiently(() => _inner.read(key));
    } on PlatformException catch (_) {
      _lost.add(key);
      return key == lastServer ? _kept : null;
    }
    _lost.remove(key);
    if (key != lastServer) return value;
    final kept = _kept;
    if (value == null && kept != null) {
      _emptied = true;
      return kept;
    }
    await _keep(value);
    return value;
  }

  @override
  Future<void> write(String key, String? value) async {
    final before = _inner;
    try {
      await _patiently(() => before.write(key, value));
    } on PlatformException catch (_) {
      if (_opened && identical(before, _inner)) rethrow;
      if (key == lastServer && identical(before, _inner)) {
        _owedServer = value ?? '';
        return _keep(value);
      }
      await _renew(before, key, value);
      _tired = false;
    }
    if (_waiting && value == null) {
      await secrets.invokeMethod<void>('drop');
      _waiting = false;
    }
    _lost.remove(key);
    if (key != AppLockKeeper.storageKey) _emptied = false;
    if (key == lastServer) {
      _owedServer = null;
      await _keep(value);
    } else {
      await _payServer();
    }
  }

  Future<void> _payServer() async {
    final server = _owedServer;
    if (server == null) return;
    await _inner.write(lastServer, server);
    if (_owedServer == server) _owedServer = null;
  }

  Future<T> _patiently<T>(Future<T> Function() work) async {
    for (final pause in _tired ? const <Duration>[] : pauses) {
      try {
        return await _once(work);
      } on PlatformException catch (_) {
        await Future<void>.delayed(pause);
      }
    }
    try {
      return await _once(work);
    } on PlatformException catch (_) {
      _tired = true;
      rethrow;
    }
  }

  Future<T> _once<T>(Future<T> Function() work) async {
    final result = await work();
    _opened = true;
    return result;
  }

  Future<void> _keep(String? server) async {
    final next = server == null || server.isEmpty ? null : server;
    if (next == _kept) return;
    await channel.invokeMethod<void>('keepServer', next);
    _kept = next;
  }
}
