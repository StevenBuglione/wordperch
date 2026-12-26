import 'dart:async';

import 'package:flutter/services.dart';

import '../data/app_lock.dart';
import '../data/native_session.dart';

const lastServer = 'last-server';

abstract interface class FragileVault implements CookieVault {
  bool lost(String key);
}

class TvVault implements FragileVault {
  TvVault(
    this.inner,
    this.channel, {
    required String? kept,
    this.pauses = const [Duration(milliseconds: 250), Duration(seconds: 1)],
  }) : _kept = kept;
  final CookieVault inner;
  final MethodChannel channel;
  final List<Duration> pauses;
  final _lost = <String>{};
  String? _kept;
  bool _opened = false, _tired = false, _emptied = false;

  @override
  bool lost(String key) => _emptied || _lost.contains(key);

  @override
  Future<String?> read(String key) async {
    final String? value;
    try {
      value = await _patiently(() => inner.read(key));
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
    try {
      await _patiently(() => inner.write(key, value));
    } on PlatformException catch (_) {
      if (_opened) rethrow;
      await channel.invokeMethod<void>('renewSecrets');
      await inner.write(key, value);
      _tired = false;
    }
    _lost.remove(key);
    if (key != AppLockKeeper.storageKey) _emptied = false;
    if (key == lastServer) await _keep(value);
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
