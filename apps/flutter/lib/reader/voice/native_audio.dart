import 'dart:async';

import 'package:flutter/services.dart';

import '../../domain/voice_quality.dart';
import 'audio.dart';

class DeviceAudio implements VoiceAudio, SoundRoutes {
  DeviceAudio() {
    _owner?._taken();
    _owner = this;
    _bridge.setMethodCallHandler(_incoming);
  }
  static const _bridge = MethodChannel('wordperch/voice');
  static DeviceAudio? _owner;
  static int _next = 0;
  static const _longestDelay = 1000;
  int? _input, _output;
  ValueChanged<Uint8List>? _receive;
  VoidCallback? _drained;
  Lost? _lost;
  bool _leaving = false;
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
      lost?.call(args['fault'] as String?);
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
  Future<Microphone> hear(ValueChanged<Uint8List> chunk, {Lost? lost}) async {
    _receive = chunk;
    _lost = lost;
    _input = ++_next;
    return microphoneFrom(
      await _bridge.invokeMethod<Object>('hear', {'id': _input}),
    );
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

  void _taken() {
    final lost = _lost;
    _forget();
    _done();
    lost?.call('interrupted');
  }

  @override
  void stopHearing() {
    _forget();
    _command('stopHearing');
  }

  @override
  void play(Uint8List pcm, VoidCallback drained) =>
      _sound(pcm, drained, whole: false);

  void _sound(Uint8List pcm, VoidCallback drained, {required bool whole}) {
    final id = ++_next;
    _output = id;
    _drained = drained;
    unawaited(_play(id, pcm, whole: whole));
  }

  Future<void> _play(int id, Uint8List pcm, {required bool whole}) async {
    try {
      final late = await _bridge.invokeMethod<int>('play', {
        'id': id,
        'pcm': pcm,
        if (whole) 'whole': true,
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
  void chime(Uint8List pcm, {VoidCallback? over}) {
    final free = _drained == null && _owner == this;
    if (!free) return over?.call();
    _sound(pcm, over ?? () {}, whole: true);
  }

  @override
  Future<void> release([Uint8List? last]) async {
    if (_owner != this || _leaving) return;
    _leaving = true;
    _forget();
    if (last != null) {
      final said = Completer<void>();
      _sound(last, said.complete, whole: true);
      await said.future.timeout(longestGoodbye, onTimeout: () {});
    }
    if (_owner != this) return;
    _command('release');
    _bridge.setMethodCallHandler(null);
    _owner = null;
  }
}
