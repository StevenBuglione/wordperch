import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../data/voice_agents.dart';
import '../../reader/live/session.dart';
import '../sample_chapter.dart';
import 'answers.dart';
import 'server.dart';

typedef _Line = ({
  String asked,
  String answered,
  String? cited,
  int citedAt,
  int? cutAt,
});

class PreviewLive extends ChangeNotifier implements LiveSession {
  PreviewLive(this.server, this.opening, {this.agent = 'ChatGPT', this.voice}) {
    _watch.start();
    _clock = Timer.periodic(const Duration(milliseconds: 16), (_) => _beat());
    _at(1300, _listen);
  }
  final ChatPreviewClient server;
  final LiveOpening opening;
  final _watch = Stopwatch();
  final _spent = Stopwatch()..start();
  final _pending = <Timer>[];
  final _turns = <PreviewTurn>[];
  Timer? _clock;
  int _line = 0;
  bool _loud = false, _closed = false;
  LivePhase? _held;

  @override
  String agent;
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
  final ValueNotifier<double> input = ValueNotifier(0);
  @override
  final ValueNotifier<double> output = ValueNotifier(0);
  @override
  LiveCaption? reader;
  @override
  LiveCaption? answer;
  @override
  LivePassage? cited;

  late final List<_Line> _script = opening.book == 'test'
      ? [
          (
            asked: 'Why does the old map matter so much?',
            answered:
                'Because it’s the first thing in the story that can be wrong. Listen to how the chapter says it. The bridge has gone, and the map still insists it’s there.',
            cited: riverLine,
            citedAt: 19,
            cutAt: null,
          ),
          (
            asked: 'So who drew the second one?',
            answered:
                'Jory says one was made for the pilot and one for the keeper. The book hasn’t told you who held the pen, but look at the empty corner where her mother',
            cited: null,
            citedAt: 0,
            cutAt: 25,
          ),
          (
            asked: 'Wait, her mother drew it?',
            answered:
                'It hints at that. Her mother always put a compass rose in that corner, and here it’s blank. I won’t say more than chapter one does.',
            cited: null,
            citedAt: 0,
            cutAt: null,
          ),
        ]
      : [
          (
            asked: 'What should I be noticing here?',
            answered:
                'Watch what people avoid saying. The story keeps coming back to the same question in slightly different words, and nobody answers it.',
            cited: null,
            citedAt: 0,
            cutAt: null,
          ),
          (
            asked: 'Does it get answered?',
            answered:
                'Not by your place in the book, so I’ll leave it there. You’re close, though.',
            cited: null,
            citedAt: 0,
            cutAt: null,
          ),
        ];

  void _at(int milliseconds, VoidCallback run) {
    late final Timer timer;
    timer = Timer(Duration(milliseconds: milliseconds), () {
      _pending.remove(timer);
      if (!_closed) run();
    });
    _pending.add(timer);
  }

  void _quiet() {
    for (final timer in [..._pending]) {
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
    problem = null;
    _enter(muted ? LivePhase.muted : LivePhase.listening);
    if (muted || _line >= _script.length) return;
    _at(1700, () => _hear(_script[_line].asked));
  }

  void _hear(String asked) {
    reader = null;
    answer = null;
    cited = null;
    _loud = true;
    final words = asked.split(' ');
    for (var i = 1; i <= words.length; i++) {
      _at(i * 270, () {
        reader = (
          text: words.take(i).join(' '),
          finished: i == words.length,
          stopped: false,
        );
        if (phase == LivePhase.interrupted && i > 2) {
          phase = LivePhase.listening;
        }
        notifyListeners();
      });
    }
    _at(words.length * 270 + 420, () {
      final line = _script[_line];
      _line++;
      _think(asked, line);
    });
  }

  void _think(String asked, _Line line) {
    _loud = false;
    _turns.add((reader: true, words: asked, cited: null));
    _enter(LivePhase.thinking);
    _at(1700, () => _speak(line));
  }

  void _speak(_Line line) {
    _loud = true;
    final words = line.answered.split(' ');
    final last = line.cutAt ?? words.length;
    _enter(LivePhase.speaking);
    for (var i = 1; i <= last; i++) {
      _at(i * 285, () {
        answer = (
          text: words.take(i).join(' '),
          finished: i == words.length,
          stopped: false,
        );
        if (line.cited case final quote? when i == line.citedAt) {
          cited = (quote: quote, chapter: 1);
        }
        notifyListeners();
      });
    }
    if (line.cutAt != null) {
      _at(last * 285 + 160, _cut);
      return;
    }
    _at(last * 285 + 500, () {
      _keep(line.cited);
      _listen();
    });
  }

  void _keep([String? quote]) {
    final said = answer?.text;
    if (said == null || said.isEmpty) return;
    _turns.add((reader: false, words: said, cited: quote));
  }

  void _cut() {
    _quiet();
    final said = answer;
    if (said != null) {
      answer = (text: said.text, finished: false, stopped: true);
      _keep();
    }
    _enter(LivePhase.interrupted);
    if (_line < _script.length) {
      _at(420, () => _hear(_script[_line].asked));
    } else {
      _at(1600, _listen);
    }
  }

  @override
  void interrupt() {
    if (phase == LivePhase.speaking) _cut();
  }

  @override
  void mute({required bool on}) {
    muted = on;
    if (phase == LivePhase.speaking || phase == LivePhase.thinking) {
      notifyListeners();
      return;
    }
    _quiet();
    _listen();
  }

  @override
  void type(String words) {
    _quiet();
    _keep();
    reader = (text: words, finished: true, stopped: false);
    answer = null;
    cited = null;
    final book = server.books
        .where((book) => book['id'] == opening.book)
        .firstOrNull;
    final script = scriptedAnswer(words, book);
    final plain = script.body
        .replaceAll(RegExp('[*#]'), '')
        .split('\n\n')
        .take(2)
        .join(' ');
    _think(words, (
      asked: words,
      answered: plain,
      cited: script.cited,
      citedAt: 8,
      cutAt: null,
    ));
  }

  @override
  Future<void> speakAs(VoiceAgentInfo next, SpeechVoice? chosen) async {
    agent = next.name_;
    voice = chosen?.name_;
    notifyListeners();
  }

  void hold(LivePhase next) {
    _quiet();
    _held = next;
    muted = next == LivePhase.muted;
    reader = next == LivePhase.connecting || next == LivePhase.reconnecting
        ? null
        : (text: _script.first.asked, finished: true, stopped: false);
    final told = _script.first;
    final words = told.answered.split(' ');
    answer = switch (next) {
      LivePhase.speaking => (
        text: words.take(21).join(' '),
        finished: false,
        stopped: false,
      ),
      LivePhase.interrupted => (
        text: words.take(12).join(' '),
        finished: false,
        stopped: true,
      ),
      _ => null,
    };
    cited = next == LivePhase.speaking && told.cited != null
        ? (quote: told.cited!, chapter: 1)
        : null;
    _loud = next == LivePhase.speaking || next == LivePhase.listening;
    _enter(next);
  }

  bool get held => _held != null;

  @override
  Future<String?> end() async {
    if (phase == LivePhase.speaking) _keep();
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
    input.dispose();
    output.dispose();
    super.dispose();
  }
}
