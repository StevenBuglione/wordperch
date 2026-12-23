import 'dart:async';

import 'package:flutter/services.dart';

import '../../domain/voice_quality.dart';
import 'audio.dart';

class DeviceAudio implements VoiceAudio, SoundRoutes {
  DeviceAudio() {
    _owner = this;
    _bridge.setMethodCallHandler(_incoming);
  }
  static const _bridge = MethodChannel('wordperch/voice');
  static DeviceAudio? _owner;
  static int _next = 0;
  static const _longestDelay = 1000;
  int? _input, _output;
  ValueChanged<Uint8List>? _receive;
  VoidCallback? _drained, _lost;
  @override
  int delay = 0;
  @override
  int moves = 0;

  Future<void> _incoming(MethodCall call) async {
    if (_owner != this) return;
    if (call.method == 'moved') {
      moves++;
      return;
    }
    final args = call.arguments as Map;
    if (call.method == 'chunk' && args['id'] == _input) {
      _receive?.call(args['pcm'] as Uint8List);
    } else if (call.method == 'lost' && args['id'] == _input) {
      final lost = _lost;
      _forget();
      lost?.call();
    } else if (call.method == 'drained' && args['id'] == _output) {
      _done();
    }
  }

  void _done() {
    final callback = _drained;
    _drained = null;
    callback?.call();
  }

  @override
  Future<bool> hear(ValueChanged<Uint8List> chunk, {VoidCallback? lost}) async {
    _receive = chunk;
    _lost = lost;
    _input = ++_next;
    return await _bridge.invokeMethod<bool>('hear', {'id': _input}) == true;
  }

  void _command(String name) {
    if (_owner == this) {
      unawaited(_bridge.invokeMethod<void>(name).catchError((Object _) {}));
    }
  }

  void _forget() {
    _receive = null;
    _lost = null;
    _input = null;
  }

  @override
  void stopHearing() {
    _forget();
    _command('stopHearing');
  }

  @override
  void play(Uint8List pcm, VoidCallback drained) {
    final id = ++_next;
    _output = id;
    _drained = drained;
    unawaited(_play(id, pcm));
  }

  Future<void> _play(int id, Uint8List pcm) async {
    try {
      final late = await _bridge.invokeMethod<int>('play', {
        'id': id,
        'pcm': pcm,
      });
      delay = (late ?? 0).clamp(0, _longestDelay);
    } on Object {
      if (_output == id) _done();
    }
  }

  @override
  void silence() {
    _output = null;
    _drained = null;
    _command('silence');
  }

  @override
  void release() {
    if (_owner != this) return;
    _command('release');
    _bridge.setMethodCallHandler(null);
    _owner = null;
  }
}
