import 'dart:async';

import 'package:flutter/foundation.dart';

import 'dictation.dart';

abstract interface class SpeechInput {
  factory SpeechInput() =>
      (Zone.current[SpeechInput] as SpeechInput Function()?)?.call() ??
      _WholeSentence();
  ValueListenable<double> get level;
  ValueListenable<String> get words;
  Future<bool> available();
  Future<bool> start(VoidCallback ended);
  Future<String> finish();
  void cancel();
  void dispose();
}

class _WholeSentence implements SpeechInput {
  static const _patience = Duration(seconds: 4);
  final _dictation = Dictation();
  Future<String?>? _hearing;
  @override
  final ValueNotifier<double> level = ValueNotifier(0);
  @override
  final ValueNotifier<String> words = ValueNotifier('');

  @override
  Future<bool> available() => _dictation.available();

  @override
  Future<bool> start(VoidCallback ended) async {
    words.value = '';
    level.value = .32;
    final hearing = _hearing = _dictation.listen();
    final heard = await hearing;
    if (hearing != _hearing) return false;
    _hearing = null;
    level.value = 0;
    words.value = heard?.trim() ?? '';
    ended();
    return true;
  }

  @override
  Future<String> finish() async {
    final hearing = _hearing;
    if (hearing == null) return words.value;
    _hearing = null;
    level.value = 0;
    _dictation.stop();
    final heard = await hearing.timeout(_patience, onTimeout: () => null);
    _dictation.cancel();
    return heard?.trim() ?? '';
  }

  @override
  void cancel() {
    _hearing = null;
    level.value = 0;
    _dictation.cancel();
  }

  @override
  void dispose() {
    _hearing = null;
    _dictation.cancel();
    level.dispose();
    words.dispose();
  }
}
