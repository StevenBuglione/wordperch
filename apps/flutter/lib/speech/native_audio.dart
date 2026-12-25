import 'dart:async';

import 'package:flutter/services.dart';

import 'audio.dart';

AudioOutput makeAudioOutput() => NativeAudio();

class NativeAudio implements AudioOutput {
  NativeAudio() {
    _channel.setMethodCallHandler(_event);
  }
  static const _channel = MethodChannel('wordperch/audio');
  static int _next = 0;
  int? _turn;
  AudioProgress? _progress;
  Completer<bool>? _active;

  Future<void> _event(MethodCall call) async {
    final values = call.arguments as Map;
    if (values['turn'] != _turn) return;
    switch (call.method) {
      case 'progress':
        _progress?.call(
          (values['fraction'] as num).toDouble().clamp(0, 1),
          (values['at'] as num).toInt(),
        );
      case 'done':
        _finish(values['ok'] == true);
    }
  }

  void _finish(bool ok) {
    _turn = null;
    _progress = null;
    final active = _active;
    _active = null;
    active?.complete(ok);
  }

  @override
  void prepare() {}

  @override
  Future<bool> play(
    Uint8List audio,
    String type,
    AudioProgress onProgress,
  ) async {
    stop();
    final turn = ++_next;
    final current = Completer<bool>();
    _turn = turn;
    _progress = onProgress;
    _active = current;
    try {
      await _channel.invokeMethod<void>('play', {'turn': turn, 'audio': audio});
    } on Exception {
      if (_turn == turn) _finish(false);
    }
    return current.future;
  }

  @override
  void stop() {
    if (_turn == null) return;
    _finish(false);
    unawaited(_channel.invokeMethod<void>('stop').catchError((Object _) {}));
  }

  @override
  void dispose() {
    stop();
    _channel.setMethodCallHandler(null);
  }
}
