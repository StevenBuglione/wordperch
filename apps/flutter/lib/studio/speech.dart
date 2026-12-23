import 'dart:async';

import '../speech/dictation.dart';
import '../speech/speaker.dart';

class SampleDictation implements Dictation {
  bool _cancelled = false;
  @override
  Future<bool> available() async => true;
  @override
  Future<String?> listen() async {
    _cancelled = false;
    await Future<void>.delayed(const Duration(milliseconds: 950));
    return _cancelled ? null : 'Why does the old map matter?';
  }

  @override
  void stop() {}

  @override
  void cancel() => _cancelled = true;
}

class SampleNarrator implements Speaker {
  Completer<bool>? _done;
  Timer? _clock;

  @override
  Future<List<SpeechVoice>> voices() async => [
    (id: 'sample', name: 'Silent preview', language: 'en'),
  ];

  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) {
    stop();
    final done = _done = Completer<bool>();
    final words = RegExp(r'\S+').allMatches(text).iterator;
    _clock = Timer.periodic(
      Duration(milliseconds: (330 / rate.clamp(.25, 4)).round()),
      (timer) {
        if (words.moveNext()) {
          onWord(words.current.start, words.current.end);
        } else {
          timer.cancel();
          _done = null;
          done.complete(true);
        }
      },
    );
    return done.future;
  }

  @override
  void stop() {
    _clock?.cancel();
    _done?.complete(false);
    _done = null;
  }

  @override
  void dispose() => stop();
}
