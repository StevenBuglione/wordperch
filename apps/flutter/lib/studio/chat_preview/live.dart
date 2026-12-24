import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../data/api.dart' show ApiFailure, Json;
import '../../data/voice_agents.dart';
import '../../data/voice_wire.dart';
import '../../domain/spoken_quote.dart';
import '../../reader/voice/audio.dart';
import '../../reader/voice/conversation.dart';
import '../../reader/voice/deeds.dart';
import '../sample_chapter.dart';
import 'answers.dart';
import 'thinking/scripts.dart';

enum PreviewHold {
  connecting,
  listening,
  thinking,
  speaking,
  turns,
  interrupted,
  muted,
  reconnecting,
  lost,
  denied,
}

typedef _Line = ({String asked, String answered, double? cutAt});

const _gate = <_Line>[
  (
    asked: 'Why does the old map matter so much?',
    answered:
        'Because it’s the first thing in the story that can be wrong. Listen to how the chapter says it. “$riverLine” And the map still insists the bridge is there.',
    cutAt: null,
  ),
  (
    asked: 'So who drew the second one?',
    answered:
        'Jory says one was made for the pilot and one for the keeper. The book hasn’t told you who held the pen, but look at the empty corner where her mother always put a compass rose.',
    cutAt: .7,
  ),
  (
    asked: 'Wait, her mother drew it?',
    answered:
        'It hints at that. Her mother always marked that corner, and here it’s blank. I won’t say more than chapter one does.',
    cutAt: null,
  ),
];

const _any = <_Line>[
  (
    asked: 'What should I be noticing here?',
    answered:
        'Watch what people avoid saying. The story keeps coming back to the same question in slightly different words, and nobody answers it.',
    cutAt: null,
  ),
  (
    asked: 'Does it get answered?',
    answered:
        'Not by your place in the book, so I’ll leave it there. You’re close, though.',
    cutAt: null,
  ),
];

class PreviewTalks {
  PreviewTalks(this.books);
  final List<Json> Function() books;
  PreviewHold? hold;
  ThinkingReplay? replay;
  int opened = 0;
  final mouth = PreviewMouth();

  VoiceAudio sound() =>
      PreviewSound(denied: hold == PreviewHold.denied, mouth: mouth);

  Conversation create(
    VoiceAgentInfo agent,
    VoiceDeeds? deeds,
    VoiceAudio audio,
  ) {
    return Conversation(
      () async {
        opened++;
        if (hold == PreviewHold.lost && opened > 1) {
          throw const ApiFailure(0, 'voice_unavailable');
        }
        return _PreviewWire(this, mouth, agent);
      },
      audio,
      agent,
      simulated: true,
      deeds: deeds,
    );
  }
}

final _tones = <int, Uint8List>{};

Uint8List previewTone(double level) {
  final step = (level.clamp(0.0, 1.0) * 24).round();
  return _tones[step] ??= () {
    final bytes = ByteData(4800);
    final height = (math.pow(10, (step / 24 * 60 - 60) / 20) * 32000).round();
    for (var i = 0; i < 2400; i++) {
      bytes.setInt16(i * 2, i.isEven ? height : -height, Endian.little);
    }
    return bytes.buffer.asUint8List();
  }();
}

double _speech(int tick) {
  final beat = math.sin(tick * .93).abs() * (.6 + .4 * math.sin(tick * .31));
  return .5 + .36 * beat;
}

void replayWork(
  ThinkingReplay replay,
  void Function(VoiceServerMessage) tell,
  void Function(num, VoidCallback) at,
) {
  final ThinkingReplay(:script, :until) = replay;
  tell(const VoiceWorking(on: true));
  for (final moment in script.moments) {
    if (until != null && moment.at > until) break;
    final part = moment.part;
    at(until == null ? moment.at : 0, () {
      if (part['type'] == 'tool_call') {
        tell(VoiceStep.fromJson({'type': 'step', 'call': part}));
        return;
      }
      tell(
        VoiceThinking(
          text: part['text'] as String,
          source: VoiceThinkingSource.fromJson(part['source']!),
        ),
      );
    });
  }
}

class PreviewMouth {
  bool talking = false;
}

class PreviewSound implements VoiceAudio {
  @override
  int get delay => 0;
  PreviewSound({this.denied = false, PreviewMouth? mouth, this.now})
    : mouth = mouth ?? PreviewMouth();
  final int Function()? now;
  final bool denied;
  final PreviewMouth mouth;
  Timer? _microphone;
  final _playing = <Timer>[];
  final _clock = Stopwatch()..start();
  int _ends = 0, _tick = 0;

  @override
  Future<Microphone> hear(ValueChanged<Uint8List> chunk, {Lost? lost}) async {
    if (denied) return const MicrophoneRefused();
    _microphone?.cancel();
    _microphone = Timer.periodic(const Duration(milliseconds: 100), (_) {
      chunk(previewTone(mouth.talking ? _speech(_tick++) : .24));
    });
    return const MicrophoneOpen();
  }

  @override
  void stopHearing() {
    _microphone?.cancel();
    _microphone = null;
  }

  @override
  void play(Uint8List pcm, VoidCallback drained) {
    final now = this.now?.call() ?? _clock.elapsedMilliseconds;
    _ends = math.max(_ends, now) + pcm.length ~/ 48;
    _playing.add(Timer(Duration(milliseconds: _ends - now), drained));
  }

  @override
  void silence() {
    for (final timer in _playing) {
      timer.cancel();
    }
    _playing.clear();
    _ends = 0;
  }

  @override
  void chime(Uint8List pcm, {VoidCallback? over}) => over?.call();

  @override
  Future<void> release([Uint8List? last]) async {
    stopHearing();
    silence();
  }
}

class _PreviewWire implements VoiceWire {
  _PreviewWire(this.talks, this.mouth, this.agent);
  final PreviewTalks talks;
  final PreviewMouth mouth;
  final VoiceAgentInfo agent;
  final _frames = StreamController<Object>();
  final _pending = <Timer>[];
  List<_Line> _script = _any;
  Json? _book;
  int _line = 0, _turn = 0, _answer = 0;
  bool _open = false, _busy = false;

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
    mouth.talking = false;
    _busy = false;
  }

  void _at(num milliseconds, VoidCallback run) => _pending.add(
    Timer(Duration(milliseconds: milliseconds.round()), () {
      if (!_frames.isClosed) run();
    }),
  );

  void _tell(VoiceServerMessage message) {
    if (!_frames.isClosed) _frames.add(jsonEncode(message.toJson()));
  }

  @override
  void send(Object message) {
    if (message is! String) return;
    final asked = jsonDecode(message) as Json;
    switch (asked['type']) {
      case 'open':
        final id = asked['bookId'];
        _book = talks.books().where((book) => book['id'] == id).firstOrNull;
        if (id == 'test') _script = _gate;
        if (talks.hold == PreviewHold.connecting) return;
        if (talks.hold == PreviewHold.reconnecting && talks.opened > 1) return;
        _at(
          1100,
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
        if (talks.hold case final hold?) return _show(hold);
        if (!_busy) _next(1500);
      case 'mute':
        _open = false;
        if (mouth.talking) _quiet();
      case 'cancel':
        _quiet();
        _tell(VoiceStopped(answer: _answer));
        if (_open && talks.hold == null) _next(2600);
      case 'text':
        _type(asked['text'] as String);
      case 'end':
        _quiet();
    }
  }

  void _next(int wait) {
    if (_line >= _script.length) return;
    _at(wait, () {
      if (_open && !_busy) _hear(_script[_line++]);
    });
  }

  void _hear(_Line line, {bool over = false}) {
    _busy = true;
    mouth.talking = true;
    final turn = ++_turn;
    final begins = over ? 520 : 180;
    _at(begins, () => _tell(VoiceSpeech(turn: turn, answer: _answer)));
    final words = line.asked.split(' ');
    for (final (i, word) in words.indexed) {
      _at(begins + (i + 1) * 270, () {
        _tell(
          VoiceHeard(text: i == 0 ? word : ' $word', final_: false, turn: turn),
        );
      });
    }
    final ends = begins + words.length * 270 + 500;
    _at(ends - 250, () => mouth.talking = false);
    _at(ends, () {
      _tell(VoiceHeard(text: line.asked, final_: true, turn: turn));
    });
    _at(ends + 1700, () => _say(line));
  }

  void _say(_Line line) {
    _busy = true;
    final answer = ++_answer;
    final words = line.answered.split(' ');
    final third = (words.length / 3).ceil();
    for (var i = 0; i < 3; i++) {
      final piece = words.skip(i * third).take(third).join(' ');
      if (piece.isEmpty) continue;
      _at(i * 260, () {
        _tell(
          VoiceAnswer(
            text: i == 0 ? piece : ' $piece',
            final_: false,
            answer: answer,
          ),
        );
      });
    }
    _at(900, () {
      _tell(VoiceAnswer(text: line.answered, final_: true, answer: answer));
    });
    final seconds = wordsIn(line.answered) / 2.9;
    _at(60, () => _tell(VoiceSpeaking(answer: answer)));
    for (var i = 0; i < seconds * 10; i++) {
      _at(80 + i * 100 - math.min(i, 3) * 60, () {
        _frames.add(previewTone(i % 23 > 20 ? .36 : _speech(i)));
      });
    }
    final cut = line.cutAt;
    if (cut != null && agent.interrupts && _line < _script.length) {
      _at(seconds * 1000 * cut, () {
        final next = _script[_line++];
        mouth.talking = true;
        _at(520, () {
          _quiet();
          _hear(next, over: true);
        });
      });
      return;
    }
    _at(seconds * 1000 + 300, () {
      _busy = false;
      if (_open) _next(1900);
    });
  }

  void _type(String words) {
    _quiet();
    final script = scriptedAnswer(words, _book);
    final plain = script.body
        .replaceAll(RegExp('[*#]'), '')
        .split('\n\n')
        .first;
    final cited = script.cited?.replaceAll('“', '‘').replaceAll('”', '’');
    _busy = true;
    _at(1500, () {
      _say((
        asked: words,
        answered: cited == null ? plain : '$plain “$cited”',
        cutAt: null,
      ));
    });
  }

  void _show(PreviewHold hold) {
    final line = _script.first;
    _quiet();
    _busy = true;
    void asked() {
      final turn = ++_turn;
      _tell(VoiceSpeech(turn: turn, answer: _answer));
      _tell(VoiceHeard(text: line.asked, final_: true, turn: turn));
    }

    void talks() {
      final answer = ++_answer;
      _tell(VoiceAnswer(text: line.answered, final_: false, answer: answer));
      _tell(VoiceSpeaking(answer: answer));
      for (var i = 0; i < 1800; i++) {
        _at(i * 100, () => _frames.add(previewTone(_speech(i))));
      }
    }

    switch (hold) {
      case PreviewHold.listening:
        mouth.talking = true;
        final turn = ++_turn;
        _at(150, () {
          _tell(VoiceSpeech(turn: turn, answer: 0));
          _tell(VoiceHeard(text: line.asked, final_: false, turn: turn));
        });
      case PreviewHold.thinking when this.talks.replay != null:
        final replay = this.talks.replay!;
        _at(100, asked);
        _at(160, () => replayWork(replay, _tell, _at));
        if (replay.until == null) {
          _at(160 + replay.script.answers, () => _say(line));
        }
      case PreviewHold.thinking:
        for (var i = 0; i < 40; i++) {
          _at(i * 15000 + 100, asked);
        }
      case PreviewHold.speaking || PreviewHold.turns:
        asked();
        _at(300, talks);
      case PreviewHold.interrupted:
        asked();
        _at(200, talks);
        _at(5200, () {
          _quiet();
          _tell(VoiceSpeech(turn: ++_turn, answer: _answer));
        });
      case PreviewHold.muted || PreviewHold.connecting || PreviewHold.denied:
        return;
      case PreviewHold.reconnecting || PreviewHold.lost:
        _at(500, close);
    }
  }
}
