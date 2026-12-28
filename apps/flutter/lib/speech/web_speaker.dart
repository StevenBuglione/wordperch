import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import 'online.dart';
import 'speaker.dart';

Speaker makeSpeaker() =>
    (Zone.current[Speaker] as Speaker Function()?)?.call() ?? WebSpeaker();

Future<void> warmVoice(String? voice) async {}
Future<void> readyVoice(String text, double rate, String? voice) async {}

@JS()
extension type _Boundary(JSObject _) implements JSObject {
  external int? get charLength;
}

class WebSpeaker implements OnlineSpeaker {
  static const _between = Duration(milliseconds: 100);
  int _looks = 10;
  @override
  MayGoOnline mayGoOnline = OnlineSpeech.voice;
  web.SpeechSynthesis get engine => web.window.speechSynthesis;
  web.SpeechSynthesisUtterance? _utterance;
  Completer<bool>? _active;
  Timer? _watch;
  String get language =>
      web.window.navigator.language.split('-').first.toLowerCase();
  List<web.SpeechSynthesisVoice> _voices() {
    final all = engine
        .getVoices()
        .toDart
        .where((v) => v.lang.toLowerCase().split('-').first == language)
        .toList();
    all.sort((a, b) {
      if (a.localService != b.localService) return a.localService ? -1 : 1;
      if (a.default_ != b.default_) return a.default_ ? -1 : 1;
      return a.name.compareTo(b.name);
    });
    return all;
  }

  web.SpeechSynthesisVoice? _named(String? voice) => voice == null
      ? null
      : engine.getVoices().toDart.where((v) => v.voiceURI == voice).firstOrNull;

  Future<void> _loaded() async {
    for (; _looks > 0 && engine.getVoices().toDart.isEmpty; _looks--) {
      await Future<void>.delayed(_between);
    }
  }

  Future<bool> _goesOnline() async {
    try {
      return await mayGoOnline() == OnlineAnswer.yes;
    } on Object catch (_) {
      return false;
    }
  }

  @override
  bool online(String voice) => _named(voice)?.localService == false;

  @override
  Future<List<SpeechVoice>> voices() async {
    await _loaded();
    return [
      for (final v in _voices())
        (id: v.voiceURI, name: v.name, language: v.lang),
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
    final current = Completer<bool>();
    _active = current;
    try {
      await _loaded();
      final named = _named(voice);
      final own = named?.localService == true
          ? named
          : _voices().where((v) => v.localService).firstOrNull;
      final online =
          !deviceOnly &&
          (own == null || named?.localService == false) &&
          await _goesOnline();
      if (current != _active) return await current.future;
      if (own == null && !online) {
        _finish(false);
        return false;
      }
      final selected = online ? named : own;
      final phrase = web.SpeechSynthesisUtterance(text)..rate = rate;
      if (selected != null) phrase.voice = selected;
      _utterance = phrase;
      phrase.onboundary = ((web.SpeechSynthesisEvent e) {
        if (current != _active) return;
        final start = e.charIndex;
        if (start < 0 || start >= text.length) return;
        var length = _Boundary(e).charLength ?? 0;
        if (length <= 0) {
          length =
              RegExp(r'\S+').matchAsPrefix(text, start)?.group(0)?.length ?? 0;
        }
        if (length > 0 && start + length <= text.length) {
          onWord(start, start + length);
        }
      }).toJS;
      phrase.onstart = ((web.Event e) {
        if (current == _active) _watch?.cancel();
      }).toJS;
      phrase.onend = ((web.Event e) {
        if (current == _active) _finish(true);
      }).toJS;
      phrase.onerror = ((web.Event e) {
        if (current == _active) _finish(false);
      }).toJS;
      _watch = Timer(const Duration(seconds: 4), () {
        if (current == _active && !engine.speaking) stop();
      });
      engine.speak(phrase);
    } on Object catch (_) {
      _finish(false);
    }
    return current.future;
  }

  void _finish(bool ok) {
    _watch?.cancel();
    _watch = null;
    final previous = _utterance;
    _utterance = null;
    if (previous != null) {
      previous.onboundary = null;
      previous.onend = null;
      previous.onerror = null;
      previous.onstart = null;
    }
    _active?.complete(ok);
    _active = null;
  }

  @override
  void stop() {
    if (_active == null) return;
    _finish(false);
    try {
      engine.cancel();
    } on Object catch (_) {}
  }

  @override
  void dispose() => stop();
}
