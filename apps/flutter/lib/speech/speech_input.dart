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
  final _dictation = Dictation();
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
    final heard = await _dictation.listen();
    level.value = 0;
    words.value = heard?.trim() ?? '';
    ended();
    return true;
  }

  @override
  Future<String> finish() async {
    final heard = words.value;
    _dictation.cancel();
    return heard;
  }

  @override
  void cancel() {
    level.value = 0;
    _dictation.cancel();
  }

  @override
  void dispose() {
    _dictation.cancel();
    level.dispose();
    words.dispose();
  }
}
