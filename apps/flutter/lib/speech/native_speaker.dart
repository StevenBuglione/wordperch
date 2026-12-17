import 'dart:async';
import 'package:flutter/services.dart';
import 'speaker.dart';

Speaker makeSpeaker() => NativeSpeaker();

/// Keep the original Android voice names and iOS identifiers. Results are
/// scoped to an utterance so a late delegate cannot advance another book.
class NativeSpeaker implements Speaker {
  NativeSpeaker() {
    _channel.setMethodCallHandler(_event);
  }
  static const _channel = MethodChannel('wordperch/speech');
  static int _next = 0;
  int? _turn;
  Boundary? _word;
  Completer<bool>? _active;
  Future<void> _event(MethodCall call) async {
    final a = call.arguments as Map;
    if (a['turn'] != _turn) return;
    switch (call.method) {
      case 'word':
        _word?.call(a['start'] as int, a['end'] as int);
      case 'done':
        _finish(a['ok'] == true);
    }
  }

  void _finish(bool ok) {
    _turn = null;
    _word = null;
    _active?.complete(ok);
    _active = null;
  }

  @override
  Future<List<SpeechVoice>> voices() async {
    final items =
        await _channel.invokeListMethod<Map<Object?, Object?>>('voices') ?? [];
    return [
      for (final item in items)
        (
          id: item['id'] as String,
          name: item['name'] as String,
          language: item['language'] as String,
        ),
    ];
  }

  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) async {
    stop();
    final turn = ++_next;
    final completion = Completer<bool>();
    _turn = turn;
    _word = onWord;
    _active = completion;
    try {
      await _channel.invokeMethod<void>('speak', {
        'turn': turn,
        'text': text,
        'rate': rate,
        'voice': voice,
        'local': deviceOnly,
      });
    } on Exception {
      if (_turn == turn) _finish(false);
    }
    return completion.future;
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
