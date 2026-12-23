import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../../data/voice_agents.dart';
import '../../../domain/stage_event.dart';
import '../../../reader/live/session.dart';
import '../../../reader/live/stage/feed.dart';
import '../server.dart';
import 'script.dart';

class StagedLive extends ChangeNotifier implements LiveSession, StageFeed {
  StagedLive(this.server, this.opening, this.script, {this.voice}) {
    _watch.start();
    _clock = Timer.periodic(const Duration(milliseconds: 16), (_) => _beat());
    _at(1500, _listen);
  }
  final ChatPreviewClient server;
  final LiveOpening opening;
  final StageScript script;
  final _watch = Stopwatch();
  final _spent = Stopwatch()..start();
  final _pending = <Timer>{};
  final _turns = <PreviewTurn>[];
  final _events = StreamController<StageEvent>.broadcast(sync: true);
  Timer? _clock;
  int _next = 0, _answers = 0, _spoken = 0;
  bool _loud = false, _closed = false, _done = false;
  Beat? _now;

  @override
  String agent = 'ChatGPT';
  @override
  String? voice;
  @override
  LivePhase phase = LivePhase.connecting;
  @override
  LiveProblem? problem;
  @override
  bool muted = false;
  @override
  bool get canType => true;
  @override
  bool get canInterrupt => _now?.free ?? true;
  @override
  final ValueNotifier<double> input = ValueNotifier(0);
  @override
  final ValueNotifier<double> output = ValueNotifier(0);
  @override
  LiveCaption? reader;
  @override
  LiveCaption? answer;
  @override
  LivePassage? cited;
  @override
  Stream<StageEvent> get events => _events.stream;
  @override
  StagePoint get heard =>
      (answer: _answers, at: _spoken, sound: 1 << 30, finished: _done);

  void _at(int milliseconds, VoidCallback run) {
    late final Timer timer;
    timer = Timer(Duration(milliseconds: milliseconds), () {
      _pending.remove(timer);
      if (!_closed) run();
    });
    _pending.add(timer);
  }

  void _quiet() {
    for (final timer in _pending) {
      timer.cancel();
    }
    _pending.clear();
    _loud = false;
  }

  void _enter(LivePhase next) {
    phase = next;
    notifyListeners();
  }

  void _beat() {
    final at = _watch.elapsedMilliseconds / 1000;
    final syllable =
        math.pow(math.sin(at * 8.7).abs(), .7) *
        (.55 + .45 * math.sin(at * 2.1 + 1).abs());
    final voiced = _loud ? (.16 + .84 * syllable).toDouble() : 0.0;
    final speaking = phase == LivePhase.speaking;
    input.value = muted || speaking ? 0 : math.max(voiced, .03);
    output.value = speaking ? voiced : 0;
  }

  void _listen() {
    _loud = false;
    _enter(muted ? LivePhase.muted : LivePhase.listening);
    if (muted || _next >= script.beats.length) return;
    final beat = script.beats[_next];
    if (beat.asked case final asked?) {
      _at(_next == 0 ? 1100 : 2600, () => _hear(asked, beat));
    } else if (beat.touch case final thing?) {
      _at(4200, () => _play(thing));
    }
  }

  void _play(String thing) {
    final (name, value) = switch (thing.split(RegExp('[:=]'))) {
      ['answer', final choice] => ('answer', choice as Object),
      [final id, final amount] => (id, double.parse(amount) as Object),
      _ => (thing, ''),
    };
    touched((surface: '', thing: name, value: value, words: ''));
  }

  void _hear(String asked, Beat? beat) {
    _keep();
    reader = null;
    answer = null;
    _spoken = 0;
    _loud = true;
    final words = asked.split(' ');
    var time = 0;
    for (final (i, word) in words.indexed) {
      time += 130 + word.length * 38 + (word.endsWith('?') ? 160 : 0);
      _at(time, () {
        reader = (
          text: words.take(i + 1).join(' '),
          finished: i == words.length - 1,
          stopped: false,
        );
        if (phase == LivePhase.interrupted) phase = LivePhase.listening;
        notifyListeners();
      });
    }
    _at(time + 420, () {
      _turns.add((reader: true, words: asked, cited: null));
      _think(beat ?? _plain(asked));
    });
  }

  Beat _plain(String asked) => const Beat(
    'I’d only be guessing at that one. Ask me about something on a page you’ve read, and I’ll show you where it is.',
  );

  void _think(Beat beat) {
    final at = script.beats.indexOf(beat);
    if (at >= 0) _next = at + 1;
    _loud = false;
    _now = beat;
    _enter(LivePhase.thinking);
    _at(beat.think, () => _speak(beat));
  }

  void _speak(Beat beat) {
    _answers++;
    _spoken = 0;
    _done = false;
    final (:text, :steps) = readingOf(script, beat, _answers);
    answer = null;
    _loud = true;
    _enter(LivePhase.speaking);
    var time = 120, at = 0;
    final pending = [...steps];
    void flush(int until) {
      while (pending.isNotEmpty && pending.first.at <= until) {
        final step = pending.removeAt(0);
        if (step.event case final event?) {
          _at(time + math.max(0, -step.after), () => _events.add(event));
          continue;
        }
        _at(time, () => _loud = false);
        time += step.after;
        _at(time, () => _loud = true);
      }
    }

    flush(0);
    for (final match in RegExp(r'\S+\s*').allMatches(text)) {
      flush(match.start);
      final word = match[0]!.trimRight();
      at = match.end;
      final reached = at;
      _at(time, () {
        _spoken = reached;
        answer = (
          text: text.substring(0, reached).trimRight(),
          finished: reached == text.length,
          stopped: false,
        );
        notifyListeners();
      });
      time += 95 + word.length * 44;
      if (RegExp(r'[.?!]$').hasMatch(word)) time += 420;
      if (word.endsWith(',')) time += 170;
    }
    flush(text.length);
    _at(time + 260, () {
      _done = true;
      _now = null;
      _keep();
      _listen();
    });
  }

  int _kept = 0;
  void _keep() {
    final said = answer?.text;
    if (said == null || said.isEmpty || _kept == _answers) return;
    _kept = _answers;
    _turns.add((reader: false, words: said, cited: null));
  }

  @override
  void interrupt() {
    if (phase != LivePhase.speaking) return;
    _stop();
    _at(1500, _listen);
  }

  void _stop() {
    _quiet();
    if (answer case final said?) {
      answer = (text: said.text, finished: false, stopped: true);
      _keep();
    }
    _enter(LivePhase.interrupted);
  }

  @override
  void touched(StageTouch touch) {
    if (phase == LivePhase.speaking) _stop();
    _quiet();
    reader = null;
    final waiting = _next < script.beats.length ? script.beats[_next] : null;
    final wanted = waiting?.touch?.split(RegExp('[:=]')).first;
    if (waiting != null && wanted == touch.thing) {
      answer = null;
      _think(waiting);
      return;
    }
    if (script.known[touch.thing] case (final said, final cue)) {
      answer = null;
      _now = null;
      _enter(LivePhase.thinking);
      _at(300, () => _aside(said, cue));
      return;
    }
    if (touch.words.isEmpty) return _listen();
    if (touch.words case final words) _hear(words, null);
  }

  void _aside(String said, Cue cue) {
    final name = 'aside';
    _speakAside(Beat('[[$name]]$said'), {name: cue});
  }

  void _speakAside(Beat beat, Map<String, Cue> cues) {
    _answers++;
    _spoken = 0;
    _done = false;
    final own = StageScript(title: '', book: '', cues: cues, beats: const []);
    final (:text, :steps) = readingOf(own, beat, _answers);
    _loud = true;
    _enter(LivePhase.speaking);
    for (final step in steps) {
      if (step.event case final event?) _events.add(event);
    }
    answer = (text: text, finished: true, stopped: false);
    _spoken = text.length;
    notifyListeners();
    _at(text.length * 66 + 500, () {
      _done = true;
      _keep();
      _listen();
    });
  }

  void jump(int beat, String? cue) {
    _quiet();
    final chosen = script.beats[beat];
    _answers++;
    _next = beat + 1;
    _now = chosen;
    final (:text, :steps) = readingOf(script, chosen, _answers);
    var reached = 0;
    final marks = [
      for (final mark in RegExp(r'\[\[(.+?)\]\]').allMatches(chosen.said))
        mark[1]!,
    ];
    phase = LivePhase.speaking;
    _spoken = text.length;
    if (chosen.asked case final asked?) {
      reader = (text: asked, finished: true, stopped: false);
    }
    for (final (i, step) in steps.indexed) {
      if (step.event case final event? when !event.searching) {
        _events.add(event);
        reached = step.at;
      }
      if (marks[i] == cue) break;
      if (cue == null) reached = text.length;
    }
    final end = cue == null || reached >= text.length
        ? text.length
        : text.indexOf(RegExp(r'[.?]'), reached) + 1;
    answer = (
      text: text.substring(0, end == 0 ? text.length : end).trim(),
      finished: false,
      stopped: false,
    );
    _loud = true;
    notifyListeners();
  }

  @override
  void mute({required bool on}) {
    muted = on;
    if (phase == LivePhase.speaking || phase == LivePhase.thinking) {
      return notifyListeners();
    }
    _quiet();
    _listen();
  }

  @override
  void type(String words) {
    if (phase == LivePhase.speaking) _stop();
    _quiet();
    _keep();
    reader = (text: words, finished: true, stopped: false);
    answer = null;
    _turns.add((reader: true, words: words, cited: null));
    _think(_plain(words));
  }

  @override
  Future<void> speakAs(VoiceAgentInfo next, SpeechVoice? chosen) async {
    agent = next.name_;
    voice = chosen?.name_;
    notifyListeners();
  }

  @override
  Future<String?> end() async {
    _keep();
    _quiet();
    phase = LivePhase.ended;
    if (_turns.isEmpty) return opening.thread;
    return server.saveTalk(opening, _turns, _spent.elapsed);
  }

  @override
  void dispose() {
    _closed = true;
    _quiet();
    _clock?.cancel();
    unawaited(_events.close());
    input.dispose();
    output.dispose();
    super.dispose();
  }
}
