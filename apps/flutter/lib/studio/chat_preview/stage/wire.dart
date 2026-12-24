import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;

import '../../../data/api.dart' show Json;
import '../../../data/voice_agents.dart';
import '../../../data/voice_wire.dart';
import '../../../domain/stage_event.dart';
import '../live.dart';
import '../thinking/scripts.dart';
import 'script.dart';

class StagedWire implements VoiceWire {
  StagedWire(this.script, this.agent, {int Function()? now})
    : sound = PreviewSound(now: now);
  final StageScript script;
  final VoiceAgentInfo agent;
  final PreviewSound sound;
  void Function()? readsOn;
  final events = StreamController<StageEvent>.broadcast(sync: true);
  final _frames = StreamController<Object>();
  final _pending = <Timer>{};
  int _next = 0, _turn = 0, _answer = 0, _spoken = 0;
  bool _open = false, _busy = false, _done = true, _held = false;
  bool free = true;
  String? _cut;
  (int, String?)? _wanted;

  static const _guess =
      'I’d only be guessing at that one. Ask me about something on a page you’ve read, and I’ll show you where it is.';

  StagePoint get heard =>
      (answer: _answer, at: _spoken, sound: 1 << 30, finished: _done);

  @override
  Stream<Object> get frames => _frames.stream;

  @override
  void close() {
    _quiet();
    if (!_frames.isClosed) unawaited(_frames.close());
  }

  void _quiet() {
    for (final timer in _pending) {
      timer.cancel();
    }
    _pending.clear();
    sound.mouth.talking = false;
    _busy = false;
  }

  void _at(num milliseconds, void Function() run) {
    late final Timer timer;
    timer = Timer(Duration(milliseconds: milliseconds.round()), () {
      _pending.remove(timer);
      if (!_frames.isClosed) run();
    });
    _pending.add(timer);
  }

  void _tell(VoiceServerMessage message) {
    if (!_frames.isClosed) _frames.add(jsonEncode(message.toJson()));
  }

  @override
  void send(Object message) {
    if (message is! String) return;
    final asked = jsonDecode(message) as Json;
    switch (asked['type']) {
      case 'open':
        _at(
          900,
          () => _tell(
            VoiceConnected(
              numbered: true,
              live: true,
              thinks: asked['thinks'] == true,
            ),
          ),
        );
      case 'listen':
        _open = true;
        if (_wanted case (final beat, final cue)) return _hold(beat, cue);
        if (!_busy) _wait(first: _next == 0);
      case 'mute':
        _open = false;
        if (sound.mouth.talking) _quiet();
      case 'cancel':
        if (!sound.mouth.talking) _quiet();
        _tell(VoiceStopped(answer: _answer));
        if (_open && !_held) _wait();
      case 'text':
        _quiet();
        _at(900, () => _say(const Beat(_guess)));
      case 'end':
        _quiet();
    }
  }

  void _wait({bool first = false}) {
    if (!_open || _busy || _next >= script.beats.length) return;
    final beat = script.beats[_next];
    if (beat.asked case final asked?) {
      _at(first ? 900 : 2600, () => _hear(asked, beat));
    } else if (beat.touch case final thing?) {
      _at(4600, () => _play(thing));
    } else if (first) {
      _at(beat.think, () => _say(beat));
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

  void _hear(String asked, Beat beat) {
    _busy = sound.mouth.talking = true;
    final turn = ++_turn;
    _at(120, () => _tell(VoiceSpeech(turn: turn, answer: _answer)));
    var time = 120;
    for (final (i, word) in asked.split(' ').indexed) {
      time += 130 + word.length * 38;
      _at(time, () {
        _tell(
          VoiceHeard(text: i == 0 ? word : ' $word', final_: false, turn: turn),
        );
      });
    }
    _at(time + 200, () => sound.mouth.talking = false);
    _at(time + 420, () {
      _tell(VoiceHeard(text: asked, final_: true, turn: turn));
    });
    _at(time + 420 + beat.think, () => _say(beat));
  }

  void touched(StageTouch touch) {
    _quiet();
    final waiting = _next < script.beats.length ? script.beats[_next] : null;
    final wanted = waiting?.touch?.split(RegExp('[:=]')).first;
    if (waiting != null && wanted == touch.thing) {
      _busy = true;
      _at(waiting.think, () => _say(waiting));
    } else if (script.known[touch.thing] case (final said, final cue)) {
      _busy = true;
      _at(300, () => _say(Beat('[[aside]]$said'), {'aside': cue}));
    } else if (touch.words.isNotEmpty) {
      _hear(touch.words, const Beat(_guess));
    } else {
      _wait();
    }
  }

  void _say(Beat beat, [Map<String, Cue>? cues]) {
    final at = script.beats.indexOf(beat);
    if (at >= 0) _next = at + 1;
    free = beat.free;
    _cut = beat.cut;
    if (beat.readsOn) return _readOn();
    final own = cues ?? script.cues;
    _speak(own, beat.said, () {
      if (beat.then case final more?) {
        for (final (i, chapter) in beat.reads.indexed) {
          _at(500 + i * 950, () => _look(chapter));
        }
        _at(700 + beat.reads.length * 950, () {
          _look(null);
          _speak(own, more, _finish);
        });
      } else {
        _finish();
      }
    });
  }

  void _look(int? chapter) => events.add(
    StageEvent(
      answer: _answer,
      at: 0,
      surface: '',
      plain: '',
      searching: true,
      looking: chapter,
    ),
  );

  void _readOn() {
    if (readsOn case final leave?) return leave();
    const id = 'go-on', action = 'continue';
    _tell(const VoiceAction(action: action, id: id));
    _at(
      250,
      () => _tell(
        const VoiceOutcome(
          id: id,
          action: action,
          state: 'done',
          playing: true,
        ),
      ),
    );
  }

  void _cutIn() {
    final beat = script.beats[_next];
    _cut = null;
    sound.mouth.talking = true;
    _at(480, () {
      _quiet();
      _hear(beat.asked!, beat);
    });
  }

  void _finish() {
    _busy = false;
    free = true;
    _wait();
  }

  void _speak(Map<String, Cue> cues, String said, void Function() done) {
    _busy = true;
    final answer = ++_answer;
    _spoken = 0;
    _done = false;
    final (:text, :steps) = readingOf(cues, said, answer);
    _at(0, () => _tell(VoiceSpeaking(answer: answer)));
    var time = 60.0;
    final pending = [...steps];
    var sent = 0.0;
    void voice(double from, double to, {required bool loud}) {
      for (var at = math.max(from, sent); at < to; at += 100) {
        sent = at + 100;
        final beat = math.sin(at * .0093).abs();
        final level = loud ? .5 + .36 * beat : .3;
        _at(at, () => _frames.add(previewTone(level)));
      }
    }

    void flush(int until) {
      while (pending.isNotEmpty && pending.first.at <= until) {
        final step = pending.removeAt(0);
        if (step.event case final event?) {
          _at(time + math.max(0, -step.after), () => events.add(event));
          continue;
        }
        voice(time, time + step.after, loud: false);
        time += step.after;
      }
    }

    flush(0);
    for (final match in RegExp(r'\S+\s*').allMatches(text)) {
      flush(match.start);
      final word = match[0]!;
      _at(time, () {
        _spoken = match.end;
        _tell(VoiceAnswer(text: word, final_: false, answer: answer));
        if (_cut case final cut?
            when text.substring(0, match.end).contains(cut)) {
          _cutIn();
        }
      });
      final bare = word.trimRight();
      final spoken = 95.0 + bare.length * 44;
      voice(time, time + spoken, loud: true);
      time += spoken;
      final rest = RegExp(r'[.?!]$').hasMatch(bare)
          ? 420
          : bare.endsWith(',')
          ? 170
          : 0;
      voice(time, time + rest, loud: false);
      time += rest;
    }
    flush(text.length);
    _at(time, () {
      _done = true;
      _tell(VoiceAnswer(text: text, final_: true, answer: answer));
    });
    _at(time + 260, done);
  }

  void jump(int beat, String? cue) {
    _wanted = (beat, cue);
    if (_open) _hold(beat, cue);
  }

  void ask(int beat, ThinkingReplay replay) {
    _quiet();
    _held = _busy = true;
    final turn = ++_turn;
    _tell(VoiceSpeech(turn: turn, answer: _answer));
    _tell(
      VoiceHeard(text: script.beats[beat].asked!, final_: true, turn: turn),
    );
    _at(60, () => replayWork(replay, _tell, _at));
    if (replay.until == null) {
      _at(replay.script.answers, () => _say(script.beats[beat]));
    }
  }

  void _hold(int beat, String? cue) {
    _quiet();
    _held = _busy = true;
    final chosen = script.beats[beat];
    _next = beat + 1;
    if (chosen.asked case final asked?) {
      final turn = ++_turn;
      _tell(VoiceSpeech(turn: turn, answer: _answer));
      _tell(VoiceHeard(text: asked, final_: true, turn: turn));
    }
    final parts = [chosen.said, ?chosen.then];
    for (final part in parts) {
      final answer = ++_answer;
      final (:text, :steps) = readingOf(script.cues, part, answer);
      final marks = [
        for (final mark in RegExp(r'\[\[(.+?)\]\]').allMatches(part)) mark[1]!,
      ];
      final ends = cue == null ? marks.length - 1 : marks.indexOf(cue);
      if (cue != null && ends < 0 && part != parts.last) continue;
      final at = ends < 0 ? 0 : steps[ends].at;
      final stop = text.indexOf(RegExp('[.?]'), at);
      final said = cue == null || stop < 0 ? text : text.substring(0, stop + 1);
      _spoken = said.length;
      _done = false;
      _tell(VoiceSpeaking(answer: answer));
      _tell(VoiceAnswer(text: said, final_: false, answer: answer));
      for (final (i, step) in steps.indexed) {
        if (i > ends) break;
        if (step.event case final event? when !event.searching) {
          events.add(event);
        }
      }
      for (var i = 0; i < 1800; i++) {
        _at(i * 100, () {
          _frames.add(previewTone(.5 + .36 * math.sin(i * .93).abs()));
        });
      }
      return;
    }
  }
}
