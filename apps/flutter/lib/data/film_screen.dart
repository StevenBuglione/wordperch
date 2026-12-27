import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

enum FilmMoment { shown, ended, failed }

abstract interface class FilmScreen {
  ValueChanged<FilmMoment>? heard;
  Future<void> seeThrough({required bool on});
  Future<bool> ready();
  Future<void> open(Uri address);
  Future<void> close();
}

FilmScreen makeFilmScreen() => HostFilmScreen();

class HostFilmScreen implements FilmScreen {
  HostFilmScreen() {
    if (_here) _channel.setMethodCallHandler(_called);
  }
  static const _channel = MethodChannel('wordperch/film');
  static bool get _here =>
      !kIsWeb && defaultTargetPlatform == TargetPlatform.android;
  int _turn = 0;

  @override
  ValueChanged<FilmMoment>? heard;

  Future<void> _called(MethodCall call) async {
    final moment = FilmMoment.values.asNameMap()[call.method];
    if (moment != null && call.arguments == _turn) heard?.call(moment);
  }

  Future<T?> _ask<T>(String name, [Object? given]) async {
    if (!_here) return null;
    try {
      return await _channel.invokeMethod<T>(name, given);
    } on MissingPluginException {
      return null;
    }
  }

  @override
  Future<void> seeThrough({required bool on}) => _ask<void>('seeThrough', on);

  @override
  Future<bool> ready() async => await _ask<bool>('ready') ?? false;

  @override
  Future<void> open(Uri address) =>
      _ask<void>('open', {'address': '$address', 'turn': ++_turn});

  @override
  Future<void> close() {
    _turn++;
    return _ask<void>('close');
  }
}
