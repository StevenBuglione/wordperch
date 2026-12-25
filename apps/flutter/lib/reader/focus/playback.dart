import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/reading_settings.dart';
import '../../domain/focus_line.dart';
import '../../domain/focus_turn.dart';
import '../../speech/native_speaker.dart'
    if (dart.library.js_interop) '../../speech/web_speaker.dart';
import '../../speech/speaker.dart';

class FocusPlayback {
  FocusPlayback(
    this.settings, {
    required this.progress,
    required this.done,
    required this.changed,
    Speaker Function()? engine,
  }) : _engine = engine ?? makeSpeaker;
  final ReadingSettings settings;
  final void Function(int start, int end) progress;
  final VoidCallback done, changed;
  final Speaker Function() _engine;
  Speaker? _speaker;
  Timer? _timer;
  int _generation = 0;
  FocusLine _line = FocusLine('');
  int _index = 0;
  bool sentences = false;
  bool mobilePace = false, easesIn = false;
  int _shown = 0;
  int get speed => mobilePace ? settings.phoneSpeed : settings.speed;
  int? previewPace;
  bool get playing => _timer != null || _speaker != null;
  bool get voiced => settings.focusVoice && !sentences;
  int get count => sentences
      ? _line.next(_index) - _index
      : voiced
      ? 1
      : settings.words;
  int get position => _line.length == 0 ? 0 : _line[_index].start;
  int get pace =>
      voiced ? settings.speed.clamp(136, 425) : previewPace ?? speed;
  Duration timeLeft({double? preview}) => preview == null
      ? _timeAfter(_index)
      : timeFrom((_line.text.length * preview).round());
  Duration timeFrom(int offset) => _timeAfter(_line.wordAt(offset));
  Duration _timeAfter(int index) => _line.timeLeft(
    index,
    sentences ? 1 : count,
    pace,
    linger: !voiced && !sentences && settings.linger,
  );

  String get word => _line.sample(_index, count);
  ({int start, int end, String text})? get place => _line.length == 0
      ? null
      : (
          start: position,
          end: _line[(_index + count).clamp(1, _line.length) - 1].end,
          text: _line.text,
        );
  String get context => _line.context(_index);
  String contextAt(double? preview) => preview == null
      ? context
      : _line.context(_line.wordAt((_line.text.length * preview).round()));
  String preview(double fraction) =>
      _line.sample(_line.wordAt((_line.text.length * fraction).round()), count);

  void layout(FocusLine line, int offset, {bool accessible = false}) {
    final resume = playing;
    stop();
    _line = line;
    sentences = accessible;
    select(offset);
    if (resume) play();
  }

  void select(int at) {
    _index = _line.wordAt(at);
  }

  int? sentence(int sign) {
    if (_line.length == 0) return null;
    final n = sign < 0 ? _line.previous(_index) : _line.next(_index);
    return n < _line.length ? _line[n].start : null;
  }

  void stop() {
    previewPace = null;
    _generation++;
    _timer?.cancel();
    _timer = null;
    _speaker?.dispose();
    _speaker = null;
  }

  void restart() {
    if (!playing) return;
    stop();
    play();
  }

  void play() {
    if (playing || _line.length == 0) return;
    if (voiced) {
      _speaker = _engine();
      unawaited(_speak(_generation, _speaker!));
    } else {
      _shown = 0;
      _schedule();
    }
  }

  void _schedule() {
    final end = (_index + count).clamp(0, _line.length);
    final delay = _line.delay(
      _index,
      end,
      previewPace ?? speed,
      linger: settings.linger,
    );
    _timer = Timer(easesIn ? delay * focusEase(_shown++) : delay, () {
      if (_advance(end)) {
        _schedule();
        changed();
      }
    });
  }

  bool _advance(int end) {
    final start = position;
    final atEnd = end >= _line.length;
    _index = atEnd ? _line.length - 1 : end;
    progress(start, atEnd ? _line.text.length : position);
    if (!atEnd) return true;
    stop();
    done();
    changed();
    return false;
  }

  Future<void> _speak(int generation, Speaker engine) async {
    while (generation == _generation) {
      final start = position;
      final end = _line.next(_index).clamp(_index + 1, _index + 46);
      final phrase = _line.text.substring(start, _line[end - 1].end);
      bool ok;
      try {
        ok = await engine.speak(
          phrase,
          (settings.speed / 170).clamp(.8, 2.5),
          null,
          (a, b) {
            if (generation != _generation ||
                a < 0 ||
                b <= a ||
                b > phrase.length) {
              return;
            }
            final n = _line.wordAt(start + a);
            if (n <= _index || n >= end) return;
            final from = position;
            _index = n;
            progress(from, position);
            changed();
          },
        );
      } on Exception {
        ok = false;
      }
      if (generation != _generation) return;
      if (!ok) {
        stop();
        settings.set('focusVoice', 'off');
        changed();
        return;
      }
      if (!_advance(end)) return;
      changed();
    }
  }
}
