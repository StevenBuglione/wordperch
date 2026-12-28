import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import 'dictation.dart';
import 'online.dart';

@JS('SpeechRecognition')
external JSAny? get _recognition;
@JS('webkitSpeechRecognition')
external JSAny? get _prefixed;

@JS('webkitSpeechRecognition')
extension type _WebKit._(JSObject _) implements web.SpeechRecognition {
  external factory _WebKit();
}

Dictation create() =>
    (Zone.current[Dictation] as Dictation Function()?)?.call() ??
    _SpeechPrompt();

class _SpeechPrompt implements Dictation {
  web.SpeechRecognition? _current;
  Completer<String?>? _pending;
  @override
  Future<bool> available() async =>
      _recognition.typeofEquals('function') ||
      _prefixed.typeofEquals('function');

  @override
  Future<String?> listen() async {
    cancel();
    final pending = _pending = Completer<String?>();
    final agreed = await OnlineSpeech.dictation();
    if (pending != _pending) return pending.future;
    String? heard;
    void finish(String? result) {
      if (pending != _pending) return;
      _pending = null;
      _current = null;
      pending.complete(result);
    }

    if (!agreed) {
      finish(null);
      return pending.future;
    }
    try {
      final web.SpeechRecognition speech = _recognition.typeofEquals('function')
          ? web.SpeechRecognition()
          : _WebKit();
      _current = speech;
      speech.lang = web.window.navigator.language.isEmpty
          ? 'en-US'
          : web.window.navigator.language;
      speech.interimResults = false;
      speech.maxAlternatives = 1;
      speech.onresult = ((web.SpeechRecognitionEvent event) {
        if (pending != _pending) return;
        final lines = event.results;
        if (lines.length > 0 && lines.item(0).length > 0) {
          heard = lines.item(0).item(0).transcript;
        }
      }).toJS;
      speech.onend = ((web.Event e) => finish(heard)).toJS;
      speech.onerror = ((web.Event e) => finish(null)).toJS;
      speech.start();
    } on Object catch (_) {
      finish(null);
    }
    return pending.future;
  }

  @override
  void stop() {
    try {
      _current?.stop();
    } on Object catch (_) {
      cancel();
    }
  }

  @override
  void cancel() {
    final active = _current;
    _current = null;
    _pending?.complete(null);
    _pending = null;
    try {
      active?.abort();
    } on Object catch (_) {}
  }
}
