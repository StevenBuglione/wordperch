import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../data/reading_settings.dart';
import '../../domain/focus_line.dart';
import '../../domain/focus_turn.dart';
import '../../speech/native_speaker.dart'
    if (dart.library.js_interop) '../../speech/web_speaker.dart';
import '../../speech/online.dart';
import '../../speech/speaker.dart';

class FocusPlayback {
  FocusPlayback(
    this.settings, {
    required this.progress,
    required this.done,
    required this.changed,
    this.mayGoOnline,
    this.fellSilent,
    Speaker Function()? engine,
  }) : _engine = engine ?? makeSpeaker;
  final ReadingSettings settings;
  final void Function(int start, int end) progress;
  final VoidCallback done, changed;
  final MayGoOnline? mayGoOnline;
  final void Function(OnlineAnswer? answer)? fellSilent;
  final Speaker Function() _engine;
  int? Function(int offset)? endAfter;
  Speaker? _speaker;
  Timer? _timer;
  int _generation = 0;
  OnlineAnswer? _answer;
  FocusLine _line = FocusLine('');
  int _index = 0;
  bool sentences = false;
  bool mobilePace = false, easesIn = false;
  int _shown = 0;
  Duration lead = Duration.zero;
  int get speed => mobilePace ? settings.phoneSpeed : settings.speed;
  int? previewPace;
  bool get playing => _timer != null || _speaker != null;
  bool get voiced => settings.focusVoice && !sentences;
  int get count => sentences
      ? _line.next(_index) - _index
      : voiced
      ? 1
      : settings.words;
  int get _stop => switch (endAfter?.call(position)) {
    final end? when end < _line.text.length => _line.wordAt(end),
    _ => _line.length,
  };
  int get _end {
    final most = math.max(_stop, _index + 1);
    return (_index + count).clamp(0, most);
  }

  int get position => _line.length == 0 ? 0 : _line[_index].start;
  int get pace =>
      voiced ? settings.speed.clamp(136, 425) : previewPace ?? speed;
  Duration timeLeft({double? preview}) => preview == null
      ? _timeAfter(_index)
      : timeFrom((_line.text.length * preview).round());
  Duration timeFrom(int offset, [FocusLine? line]) =>
      _timeAfter((line ?? _line).wordAt(offset), line);
  Duration _timeAfter(int index, [FocusLine? line]) => (line ?? _line).timeLeft(
    index,
    sentences ? 1 : count,
    pace,
    linger: !voiced && !sentences && settings.linger,
  );

  String get word =>
      _line.length == 0 ? '' : _line.sample(_index, _end - _index);
  ({int start, int end, String text})? get place => _line.length == 0
      ? null
      : (start: position, end: _line[_end - 1].end, text: _line.text);
  String get context => _line.context(_index);
  String contextAt(int offset) => _line.context(_line.wordAt(offset));
  String wordNear(int offset) => _line.sample(_line.wordAt(offset), count);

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
      final engine = _speaker = _engine();
      if ((engine, mayGoOnline) case (
        final OnlineSpeaker online,
        final asks?,
      )) {
        Future<OnlineAnswer>? once;
        online.mayGoOnline = () =>
            once ??= asks().then((answer) => _answer = answer);
      }
      _answer = null;
      unawaited(_speak(_generation, engine));
    } else {
      _shown = 0;
      _schedule();
    }
  }

  void _schedule() {
    final end = _end;
    final delay = _line.delay(
      _index,
      end,
      previewPace ?? speed,
      linger: settings.linger,
    );
    final waits = lead;
    lead = Duration.zero;
    _timer = Timer(waits + (easesIn ? delay * focusEase(_shown++) : delay), () {
      if (_advance(end)) {
        _schedule();
        changed();
      }
    });
  }

  bool _advance(int end) {
    final start = position;
    final last = _stop, atEnd = end >= last;
    final to = last < _line.length ? _line[last - 1].end : _line.text.length;
    _index = atEnd ? last - 1 : end;
    progress(start, atEnd ? to : position);
    if (!atEnd) return true;
    stop();
    done();
    changed();
    return false;
  }

  Future<void> _speak(int generation, Speaker engine) async {
    while (generation == _generation) {
      final start = position;
      final most = math.max(_stop, _index + 1);
      final end = _line
          .next(_index)
          .clamp(_index + 1, _index + 46)
          .clamp(_index + 1, most);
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
        play();
        fellSilent?.call(_answer);
        changed();
        return;
      }
      if (!_advance(end)) return;
      changed();
    }
  }
}
