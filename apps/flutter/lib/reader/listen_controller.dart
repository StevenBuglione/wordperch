import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';

import '../data/api.dart' show ApiFailure;
import '../data/server_speech.dart';
import '../domain/chapter_span.dart';
import '../domain/narration.dart';
import '../domain/server_voice.dart';
import '../domain/text_anchor.dart';
import '../speech/audio.dart';
import '../speech/native_audio.dart'
    if (dart.library.js_interop) '../speech/web_audio.dart';
import '../speech/native_speaker.dart'
    if (dart.library.js_interop) '../speech/web_speaker.dart';
import '../speech/online.dart';
import '../speech/speaker.dart';
import 'chapter_reading.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'listening/heard_book.dart';
import 'listening/recorded_outside.dart';
import 'listening/spoken_book.dart';
import 'listening/spoken_outside.dart';
import 'now_playing.dart';
import 'passage_player.dart';
import 'reading_session.dart';
import 'voice/sound_floor.dart';
import 'why_silent.dart';
import 'words_ahead.dart';

class ListenController extends ChangeNotifier
    with HeardBook, SpokenBook
    implements Speaks {
  ListenController(this.r, {Speaker? engine, AudioOutput? output})
    : speaker = engine ?? makeSpeaker(),
      _output = output,
      track = NarrationTrack(r.text) {
    if (speaker case final OnlineSpeaker online) {
      online.mayGoOnline = _mayGoOnline;
    }
    preview();
    r.stopVoice = pause;
    r.addListener(_followReader);
  }
  @override
  final ReadingSession r;

  final Speaker speaker;
  final AudioOutput? _output;
  late final speech = ServerSpeech(r.editions.api);
  PassagePlayer? _passages;
  PassagePlayer get passages =>
      _passages ??= PassagePlayer(speech, _output ?? makeAudioOutput());
  ApiFailure? serverFailure;
  Future<OnlineAnswer>? _online;
  OnlineAnswer? _onlineSaid;

  Future<OnlineAnswer> _mayGoOnline() =>
      _online ??= r.mayReadOnline().then((answer) => _onlineSaid = answer);

  bool get declinedOnline => _onlineSaid == OnlineAnswer.no;

  void forgetOnline() => _online = _onlineSaid = null;

  bool readsOnline(String? id) => switch (speaker) {
    final OnlineSpeaker engine when id != null => engine.online(id),
    _ => false,
  };

  void _sayWhyNotOnline() {
    if (_onlineSaid != OnlineAnswer.private || serverFailure != null) return;
    serverFailure = const ApiFailure(403, 'book_private');
  }

  @override
  NarrationTrack track;
  ReadRange? highlight;
  Timer? _timer, _countdown, _pausing;
  static const _betweenLines = Duration(milliseconds: 1800);
  int _turn = 0, remaining = 0;
  @override
  int sleep = 0;
  bool _closed = false, ended = false, _reciting = false;
  @override
  bool playing = false;
  Retold? errorSaid;
  @override
  String? get error => errorSaid?.call(shownWords);
  bool Function({required bool stops})? atEnd;
  @override
  bool get canPause => playing || remaining > 0;

  bool _steady = false, _heard = false, _known = false;
  @override
  bool preparing = false;
  Timer? _slow, _silent;
  AppLifecycleListener? _life;
  static const _soon = Duration(milliseconds: 600);
  static const _longestWait = Duration(seconds: 45);
  static const _wordless = Duration(milliseconds: 1200);

  bool get heard => _heard;
  bool get marksNow => marksWords && (!_steady || _known);

  void settle() {
    if (_steady) return;
    _steady = true;
    _life = AppLifecycleListener(onResume: _wake);
    _warm();
  }

  void _wake() {
    if (!canPause) _warm();
  }

  void _warm() {
    _known = false;
    if (!_steady || serverVoice != null) return;
    unawaited(warmVoice(voice));
    if (!playing) _readyHere();
  }

  void _readyHere() {
    if (!_steady || serverVoice != null) return;
    final rest = track.rest(r.offset);
    if (rest == null || rest.end <= rest.start) return;
    unawaited(
      readyVoice(track.text.substring(rest.start, rest.end), rate, voice),
    );
  }

  void _await({required bool carriesOn}) {
    if (!_steady) return;
    _heard = carriesOn;
    if (carriesOn) return;
    _slow?.cancel();
    _slow = Timer(_soon, () {
      preparing = true;
      _notify();
      _slow = Timer(_longestWait - _soon, silence);
    });
  }

  void _hear() {
    if (_heard || !_steady || !(playing || _reciting)) return;
    _still();
    _heard = _known = true;
    _notify();
  }

  void _still() {
    _slow?.cancel();
    _silent?.cancel();
    _heard = preparing = false;
  }

  @override
  bool get sounding => canPause || _reciting;
  @override
  bool get canCarryOn => !_closed && !canPause;
  @override
  void giveWay() {
    pause();
    r.turns.hold?.call();
  }

  @override
  void carryOn() {
    if (canCarryOn) toggle();
  }

  @override
  bool get keepsPlaying => readsOn && (_surface != null || _outside != null);
  NowPlaying? _surface;
  SpokenOutside? _outside;
  bool _turning = false;
  bool get readsOn => canPause || _turning;

  void showOutside(
    NowPlaying Function() surface, [
    (OutsideWords, Future<Uint8List?> Function(int size))? aloud,
  ]) {
    if (NowPlaying.supported) {
      _surface ??= surface();
    } else if (aloud case (final words, final cover) when _outside == null) {
      if (voiceOutside() case final controls?) {
        _outside = SpokenOutside(this, controls, words, cover);
      }
    }
  }

  static const wordsAMinute = SpokenBook.wordsAMinute;
  @override
  double get rate => listenRate(r.look.rate);
  String? get voice => r.look.voice;
  ServerVoice? get serverVoice => ServerVoice.parse(voice);
  bool get marksWords =>
      serverVoice == null ||
      serverFailure != null ||
      (_passages?.exact ?? false);
  void _followReader() {
    if (track.text != r.text) {
      track = NarrationTrack(r.text);
      ended = false;
      errorSaid = null;
    }
    if (!playing) preview();
  }

  void preview() {
    final i = track.word(r.offset);
    highlight = i < track.words.length ? track.words[i] : null;
  }

  void _notify() {
    if (_closed) return;
    r.speaking.value = sounding && (!_steady || _heard);
    notifyListeners();
  }

  bool current(int turn) => !_closed && turn == _turn;

  void silence() {
    if (_pausing?.isActive ?? false) {
      _pausing?.cancel();
      _reciting = _heard = false;
    }
    speaker.stop();
    _passages?.stop();
  }

  @override
  void pause() {
    _turn++;
    silence();
    _still();
    playing = _turning = false;
    _reciting = false;
    remaining = 0;
    _countdown?.cancel();
    _notify();
  }

  @override
  void toggle() {
    if (canPause) {
      pause();
      _readyHere();
      return;
    }
    if (r.offset >= r.text.length) {
      r.seek(0);
      preview();
    }
    serverFailure = null;
    if (serverVoice != null) passages.output.prepare();
    unawaited(_play());
  }

  @override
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
    silence();
    serverFailure = null;
    r.look.setVoice(id);
    _warm();
    _notify();
  }

  @override
  void setTimer(int choice) {
    if (!listenTimers.contains(choice)) return;
    _timer?.cancel();
    sleep = choice;
    if (choice > 0) {
      _timer = Timer(Duration(minutes: choice), () {
        sleep = 0;
        pause();
        r.turns.hold?.call();
      });
    }
    _notify();
  }

  @override
  void skip(int sign) {
    if (track.sentences.isEmpty) return;
    final index = track.sentence(r.offset) + sign;
    if (index >= track.sentences.length) return;
    _go(track.sentences[index.clamp(0, track.sentences.length - 1)].start);
  }

  void step(Duration by) {
    final total = track.words.length;
    if (total == 0) return;
    final words = by.inMilliseconds * wordsAMinute * rate / 60000;
    final next = track.word(r.offset) + words.round();
    _go(track.words[next.clamp(0, total - 1)].start);
  }

  @override
  void seek(double fraction) {
    final span = this.span, total = span.total;
    if (total == 0) return _go(0);
    final to = span.place((fraction * total).floor().clamp(0, total - 1));
    if (to.section == r.section) {
      _go(track.words[to.unit.clamp(0, track.words.length - 1)].start);
    } else {
      unawaited(_goTo(to));
    }
  }

  Future<void> _goTo(SpanPlace to) async {
    final resume = playing;
    pause();
    _turning = resume;
    final turn = _turn;
    try {
      await r.load(to.section, 0);
      if (!current(turn)) return;
      if (r.section != to.section) return _stay(turn);
      final words = track.words;
      _go(words.isEmpty ? 0 : words[to.unit.clamp(0, words.length - 1)].start);
      if (!resume) return;
      final here = _turn;
      await _play();
      _stay(here);
    } on Object catch (e) {
      if (!current(turn)) return;
      _turning = false;
      errorSaid = (_) => humanError(e);
      _notify();
    }
  }

  void _stay(int turn) {
    if (!current(turn) || !_turning) return;
    _turning = false;
    _notify();
  }

  void _go(int offset) {
    final resume = playing, heard = _heard;
    pause();
    r.seek(offset);
    ended = false;
    errorSaid = null;
    preview();
    if (resume) {
      unawaited(_play(carriesOn: heard));
    } else {
      _notify();
    }
  }

  Passage _passage(ServerVoice voice, int start, int end, {String? href}) => (
    edition: r.edition.id,
    href: href ?? r.href,
    start: start,
    end: end,
    speaker: voice.speaker,
    voice: voice.voice,
    speed: (rate * 100).round(),
  );

  Future<bool> sample(ServerVoice voice) {
    if (track.sentences.isEmpty) return Future.value(false);
    final last = track.sentences.length - 1;
    final sentence = track.sentences[track.sentence(r.offset).clamp(0, last)];
    passages.output.prepare();
    return passages.speak(
      _passage(voice, sentence.start, sentence.end),
      r.text.substring(sentence.start, sentence.end),
      (_, _) {},
    );
  }

  Future<bool?> recite(String href, int start, String words) async {
    final heard = _heard;
    pause();
    if (_closed) return null;
    SoundFloor.shared.take(this);
    final turn = _turn;
    _reciting = true;
    _await(carriesOn: heard);
    serverFailure = null;
    forgetOnline();
    if (serverVoice != null) passages.output.prepare();
    _notify();
    bool spoken;
    try {
      spoken = await _say(words, start, null, turn, (_, _) {}, href: href);
    } on Object catch (_) {
      spoken = false;
    }
    if (!current(turn)) return null;
    final kept = spoken && _heard;
    _still();
    _heard = kept;
    _pausing = Timer(_betweenLines, () {
      _reciting = _heard = false;
      _notify();
    });
    return spoken;
  }

  Future<bool> _say(
    String phrase,
    int start,
    int? sentence,
    int turn,
    Boundary onWord, {
    String? href,
  }) async {
    final chosen = serverVoice;
    void said(int start, int end) {
      _hear();
      onWord(start, end);
    }

    if (chosen == null) return _aloud(phrase, voice, said, sentence);
    if (serverFailure == null) {
      try {
        return await passages.speak(
          _passage(chosen, start, start + phrase.length, href: href),
          phrase,
          said,
          ahead: [
            if (sentence != null)
              for (final next in track.sentences.skip(sentence + 1).take(2))
                _passage(chosen, next.start, next.end),
          ],
        );
      } on ApiFailure catch (failure) {
        if (!current(turn)) return false;
        _passages?.stop();
        serverFailure = failure;
        _notify();
      }
    }
    return _aloud(phrase, null, said, sentence);
  }

  Future<bool> _aloud(
    String phrase,
    String? voice,
    Boundary said,
    int? sentence,
  ) {
    final engine = speaker;
    if (!_steady || engine is! ReadySpeaker) {
      return engine.speak(phrase, rate, voice, said);
    }
    final next = sentence == null
        ? null
        : track.sentences.elementAtOrNull(sentence + 1);
    return engine.speakOn(
      phrase,
      rate,
      voice,
      said,
      ahead: next == null ? null : track.text.substring(next.start, next.end),
      begun: () {
        _silent?.cancel();
        if (!_heard) _silent = Timer(_wordless, _hear);
      },
    );
  }

  Future<void> _play({bool carriesOn = false}) async {
    if (r.text.isEmpty) await r.toWords();
    if (playing || track.sentences.isEmpty || _closed) return;
    SoundFloor.shared.take(this);
    final heard = carriesOn || _heard;
    if (_reciting) silence();
    _reciting = false;
    final turn = ++_turn;
    playing = true;
    _turning = false;
    _still();
    _await(carriesOn: heard);
    ended = false;
    errorSaid = null;
    forgetOnline();
    _notify();
    try {
      final href = r.href, source = r.text;
      var reported = r.offset;
      final first = track.sentence(r.offset);
      for (int i = first; i < track.sentences.length; i++) {
        final range = track.sentences[i];
        if (i > first && _chapterBeginsAt(i)) {
          final stops = sleep == -1;
          if ((atEnd?.call(stops: stops) ?? false) || stops) {
            _still();
            playing = false;
            highlight = null;
            if (stops) setTimer(0);
            return _notify();
          }
        }
        final base = r.offset.clamp(range.start, range.end);
        final phrase = source.substring(base, range.end);
        if (phrase.isEmpty) continue;
        final ok = await _say(phrase, base, i, turn, (start, end) {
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
          _still();
          playing = false;
          errorSaid = whySilent(_onlineSaid);
          _notify();
          return;
        }
        _sayWhyNotOnline();
        if (reported < range.end) {
          unawaited(r.journal.observe(href, source, reported, range.end));
        }
        reported = range.end;
        r.spoken(reported);
        _notify();
      }
      if (!current(turn)) return;
      _still();
      playing = false;
      highlight = null;
      r.spoken(r.text.length);
      final goesOn = r.chapterGoesOn, stops = sleep == -1 && !goesOn;
      if (goesOn) {
        unawaited(advance(waits: false));
      } else if (atEnd?.call(stops: stops) ?? false) {
        if (stops) setTimer(0);
      } else if (r.following == null) {
        ended = true;
        setTimer(0);
        await _complete();
      } else if (stops) {
        setTimer(0);
      } else if (atEnd != null) {
        unawaited(advance());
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
        _still();
        playing = false;
        errorSaid = (_) => humanError(e);
      }
    }
    if (current(turn)) _notify();
  }

  bool _chapterBeginsAt(int sentence) {
    final printed = r.printed, sentences = track.sentences;
    return printed?.at(r.section, sentences[sentence].start) !=
        printed?.at(r.section, sentences[sentence - 1].start);
  }

  Future<void> _complete() async {
    try {
      await r.complete('listen', automatic: true);
    } on Object catch (_) {}
  }

  Future<void> advance({bool waits = true}) async {
    pause();
    _turning = true;
    final turn = _turn;
    try {
      final completed = _complete();
      if (waits) await completed;
      if (!current(turn)) return;
      await r.load(r.nextFile, 0);
      if (_closed) return;
      if (current(turn)) {
        await _play(carriesOn: !waits);
        _stay(turn);
      }
    } on Object catch (e) {
      if (current(turn)) {
        _turning = false;
        errorSaid = (_) => humanError(e);
        _notify();
      }
    }
  }

  @override
  void dispose() {
    _closed = true;
    SoundFloor.shared.leave(this);
    r.removeListener(_followReader);
    r.stopVoice = null;
    pause();
    r.speaking.value = false;
    _surface?.dispose();
    _outside?.dispose();
    _life?.dispose();
    _timer?.cancel();
    speaker.dispose();
    _passages?.dispose();
    super.dispose();
  }
}
