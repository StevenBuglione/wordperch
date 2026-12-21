import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../domain/narration.dart';
import '../../domain/text_anchor.dart';
import '../../speech/native_speaker.dart'
    if (dart.library.js_interop) '../../speech/web_speaker.dart';
import '../../speech/speaker.dart';

class StudyNarration extends ChangeNotifier {
  StudyNarration(this.lines, this.cursor, {Speaker Function()? engine})
    : _engine = engine ?? makeSpeaker;
  final List<String> lines;
  final Speaker Function() _engine;
  Speaker? _speaker;
  int cursor, _turn = 0, offset = 0;
  ReadRange? word;
  bool playing = false, ended = false, interrupted = false, paused = false;
  double rate = 1;
  String? voice;
  void _release() {
    _turn++;
    _speaker?.dispose();
    _speaker = null;
    playing = false;
  }

  void pause() {
    if (!playing) return;
    paused = true;
    _release();
    notifyListeners();
  }

  void move(int to) {
    if (to < 0 || to >= lines.length) return;
    _release();
    _select(to);
  }

  void _select(int to) {
    cursor = to;
    word = null;
    ended = false;
    paused = false;
    offset = 0;
    interrupted = false;
    notifyListeners();
  }

  void cycle() => setRate(
    listenRates[(listenRates.indexOf(rate) + 1) % listenRates.length],
  );

  void setRate(double next) {
    if (rate == next || !listenRates.contains(next)) return;
    final resume = playing;
    pause();
    rate = next;
    if (resume) {
      unawaited(toggle());
    } else {
      notifyListeners();
    }
  }

  Future<void> toggle() async {
    if (playing) {
      pause();
      return;
    }
    if (ended) move(0);
    final token = ++_turn;
    playing = true;
    paused = false;
    interrupted = false;
    notifyListeners();
    try {
      final speaker = _speaker = _engine();
      for (int i = cursor; i < lines.length; i++) {
        if (token != _turn) return;
        if (i != cursor) _select(i);
        final line = lines[i];
        for (final s in utterances(line)) {
          if (s.end <= offset) continue;
          final start = offset.clamp(s.start, s.end);
          final phrase = line.substring(start, s.end);
          final ok = await speaker.speak(phrase, rate, voice, (a, b) {
            if (_turn != token || b <= a || !validOffsets(phrase, a, b)) return;
            offset = start + a;
            word = (start: offset, end: start + b);
            notifyListeners();
          }, deviceOnly: true);
          if (token != _turn) return;
          if (!ok) {
            interrupted = true;
            return;
          }
          word = null;
        }
      }
      ended = true;
    } on Object catch (_) {
      if (token == _turn) interrupted = true;
    } finally {
      if (token == _turn) {
        _release();
        notifyListeners();
      }
    }
  }

  @override
  void dispose() {
    _release();
    super.dispose();
  }
}
