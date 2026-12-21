import 'dart:async';

import 'package:flutter/foundation.dart';

import '../domain/narration.dart';
import '../domain/text_anchor.dart';
import '../speech/native_speaker.dart'
    if (dart.library.js_interop) '../speech/web_speaker.dart';
import '../speech/speaker.dart';
import 'chat/parked_question.dart';
import 'components.dart';
import 'reading_session.dart';

class ListenController extends ChangeNotifier {
  ListenController(this.r, {Speaker? engine})
    : speaker = engine ?? makeSpeaker(),
      track = NarrationTrack(r.text) {
    preview();
    r.stopVoice = pause;
    r.addListener(_followReader);
  }
  final ReadingSession r;
  ParkedQuestion? _question;
  bool get hasParkedQuestion => _question != null;

  void parkQuestion(ParkedQuestion? question) {
    _question?.controller.dispose();
    _question = question;
  }

  ParkedQuestion? takeQuestion() {
    final question = _question;
    _question = null;
    return question;
  }

  final Speaker speaker;
  NarrationTrack track;
  ReadRange? highlight;
  Timer? _timer, _countdown;
  int _turn = 0, sleep = 0, remaining = 0;
  bool _closed = false, playing = false, ended = false;
  String? error;
  bool get canPause => playing || remaining > 0;
  double get rate => listenRates.contains(r.look.rate) ? r.look.rate! : 1;
  String? get voice => r.look.voice;
  double get position => track.fraction(r.offset);

  double get seekStep {
    final total = track.words.length;
    return total == 0 ? 1 : (170 * rate / (6 * total)).clamp(1 / total, 1.0);
  }

  int get minutesLeft =>
      ((track.words.length - track.word(r.offset)) / (170 * rate)).floor();
  String seekLabel(double f) {
    final total = track.words.length;
    return '${track.clock((total * f).floor(), rate)} / ${track.clock(total, rate)}';
  }

  void _followReader() {
    if (track.text != r.text) {
      track = NarrationTrack(r.text);
      ended = false;
      error = null;
    }
    if (!playing) preview();
  }

  void preview() {
    final i = track.word(r.offset);
    highlight = i < track.words.length ? track.words[i] : null;
  }

  void _notify() {
    if (!_closed) notifyListeners();
  }

  bool current(int turn) => !_closed && turn == _turn;

  void pause() {
    _turn++;
    speaker.stop();
    playing = false;
    remaining = 0;
    _countdown?.cancel();
    _notify();
  }

  void toggle() {
    if (canPause) {
      pause();
      return;
    }
    if (r.offset >= r.text.length) {
      r.seek(0);
      preview();
    }
    unawaited(_play());
  }

  void chooseRate(double next) {
    if (!listenRates.contains(next)) return;
    final resume = playing;
    pause();
    r.look.setRate(next);
    if (resume) {
      unawaited(_play());
    } else {
      _notify();
    }
  }

  void chooseVoice(String? id) {
    speaker.stop();
    r.look.setVoice(id);
    _notify();
  }

  void setTimer(int choice) {
    if (!listenTimers.contains(choice)) return;
    _timer?.cancel();
    sleep = choice;
    if (choice > 0) {
      _timer = Timer(Duration(minutes: choice), () {
        sleep = 0;
        pause();
      });
    }
    _notify();
  }

  void skip(int sign) {
    if (track.sentences.isEmpty) return;
    final index = track.sentence(r.offset) + sign;
    if (index >= track.sentences.length) return;
    _go(track.sentences[index.clamp(0, track.sentences.length - 1)].start);
  }

  void seek(double fraction) => _go(track.target(fraction));
  void _go(int offset) {
    final resume = playing;
    pause();
    r.seek(offset);
    ended = false;
    error = null;
    preview();
    if (resume) {
      unawaited(_play());
    } else {
      _notify();
    }
  }

  Future<void> _play() async {
    if (playing || track.sentences.isEmpty || _closed) return;
    final turn = ++_turn;
    playing = true;
    ended = false;
    error = null;
    _notify();
    try {
      final href = r.href, source = r.text;
      var reported = r.offset;
      for (int i = track.sentence(r.offset); i < track.sentences.length; i++) {
        final range = track.sentences[i];
        final base = r.offset.clamp(range.start, range.end);
        final phrase = source.substring(base, range.end);
        if (phrase.isEmpty) continue;
        final ok = await speaker.speak(phrase, rate, voice, (start, end) {
          if (!current(turn) ||
              href != r.href ||
              end <= start ||
              !validOffsets(phrase, start, end)) {
            return;
          }
          final at = base + start;
          if (at < reported) return;
          if (reported < at) {
            unawaited(r.journal.observe(href, source, reported, at));
          }
          reported = at;
          highlight = (start: at, end: base + end);
          r.spoken(at);
          _notify();
        });
        if (!current(turn) || href != r.href) return;
        if (!ok) {
          playing = false;
          error =
              'This device couldn’t read aloud. Check its installed voices.';
          _notify();
          return;
        }
        if (reported < range.end) {
          unawaited(r.journal.observe(href, source, reported, range.end));
        }
        reported = range.end;
        r.spoken(reported);
      }
      if (!current(turn)) return;
      playing = false;
      highlight = null;
      r.spoken(r.text.length);
      if (r.section + 1 >= r.edition.chapters.length) {
        ended = true;
        setTimer(0);
        await _complete();
      } else if (sleep == -1) {
        setTimer(0);
      } else {
        remaining = 10;
        _countdown = Timer.periodic(const Duration(seconds: 1), (timer) {
          if (!current(turn)) {
            timer.cancel();
            return;
          }
          if (--remaining == 0) {
            timer.cancel();
            unawaited(advance());
          }
          _notify();
        });
      }
    } on Object catch (e) {
      if (current(turn)) {
        playing = false;
        error = humanError(e);
      }
    }
    if (current(turn)) _notify();
  }

  Future<void> _complete() async {
    try {
      await r.complete('listen', automatic: true);
    } on Object catch (_) {}
  }

  Future<void> advance() async {
    pause();
    final turn = _turn;
    try {
      await _complete();
      if (!current(turn)) return;
      await r.load(r.section + 1, 0);
      if (_closed) return;
      if (current(turn)) await _play();
    } on Object catch (e) {
      if (current(turn)) {
        error = humanError(e);
        _notify();
      }
    }
  }

  @override
  void dispose() {
    _closed = true;
    parkQuestion(null);
    r.removeListener(_followReader);
    r.stopVoice = null;
    pause();
    _timer?.cancel();
    speaker.dispose();
    super.dispose();
  }
}
