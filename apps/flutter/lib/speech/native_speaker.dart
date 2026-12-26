import 'dart:async';

import 'package:flutter/services.dart';

import 'speaker.dart';

Speaker makeSpeaker() => NativeSpeaker();

Future<void> warmVoice(String? voice) async {
  try {
    await NativeSpeaker._channel.invokeMethod<void>('warm', {'voice': voice});
  } on Exception catch (_) {}
}

Future<void> readyVoice(String text, double rate, String? voice) async {
  try {
    await NativeSpeaker._channel.invokeMethod<void>('ready', {
      'text': text,
      'rate': rate,
      'voice': voice,
    });
  } on Exception catch (_) {}
}

typedef _Ahead = ({
  int turn,
  String text,
  double rate,
  String? voice,
  List<MethodCall> early,
});

class NativeSpeaker implements ReadySpeaker {
  NativeSpeaker() {
    _channel.setMethodCallHandler(_event);
  }
  static const _channel = MethodChannel('wordperch/speech');
  static int _next = 0;
  int? _turn;
  Boundary? _word;
  void Function()? _begun;
  Completer<bool>? _active;
  _Ahead? _ahead;

  Future<void> _event(MethodCall call) async {
    final a = call.arguments as Map;
    if (_ahead case final ahead? when a['turn'] == ahead.turn) {
      ahead.early.add(call);
      return;
    }
    if (a['turn'] != _turn) return;
    switch (call.method) {
      case 'begin':
        _begun?.call();
      case 'word':
        _word?.call(a['start'] as int, a['end'] as int);
      case 'done':
        final ok = a['ok'] == true;
        if (!ok) _forget();
        _finish(ok);
    }
  }

  void _forget() {
    if (_ahead == null) return;
    _ahead = null;
    _silence();
  }

  void _silence() =>
      unawaited(_channel.invokeMethod<void>('stop').catchError((Object _) {}));

  void _finish(bool ok) {
    _turn = null;
    _word = null;
    _begun = null;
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
  Future<bool> speakOn(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    String? ahead,
    void Function()? begun,
  }) async {
    final waiting = _turn == null ? _ahead : null;
    final follows =
        waiting != null &&
        waiting.text == text &&
        waiting.rate == rate &&
        waiting.voice == voice;
    if (!follows) stop();
    final turn = follows ? waiting.turn : ++_next;
    final completion = Completer<bool>();
    _turn = turn;
    _word = onWord;
    _begun = begun;
    _active = completion;
    _ahead = null;
    final next = ahead == null ? null : (turn: ++_next, text: ahead);
    final asked = {
      'turn': turn,
      'text': text,
      'rate': rate,
      'voice': voice,
      'local': false,
      'words': true,
      if (next != null) 'next': {'turn': next.turn, 'text': next.text},
    };
    if (next != null) {
      _ahead = (
        turn: next.turn,
        text: next.text,
        rate: rate,
        voice: voice,
        early: [],
      );
    }
    if (follows) {
      for (final call in waiting.early) {
        unawaited(_event(call));
      }
    }
    unawaited(_ask(follows ? 'follow' : 'speak', asked, turn));
    return completion.future;
  }

  Future<void> _ask(String way, Map<String, Object?> asked, int turn) async {
    bool? queues;
    try {
      queues = await _channel.invokeMethod<bool>(way, asked);
      if (way == 'follow' && queues != true && _turn == turn) {
        queues = await _channel.invokeMethod<bool>('speak', asked);
      }
    } on Exception {
      if (_turn == turn) _finish(false);
    }
    final next = asked['next'] as Map<String, Object>?;
    if (queues != true && next != null && _ahead?.turn == next['turn']) {
      _ahead = null;
    }
  }

  @override
  void stop() {
    if (_turn == null && _ahead == null) return;
    _ahead = null;
    _finish(false);
    _silence();
  }

  @override
  void dispose() {
    stop();
    _channel.setMethodCallHandler(null);
  }
}
