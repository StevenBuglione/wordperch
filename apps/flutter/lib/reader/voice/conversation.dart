import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/voice_agents.dart';
import '../../data/voice_wire.dart';
import 'audio.dart';
import 'deeds.dart';

enum TalkPhase {
  connecting,
  ready,
  listening,
  thinking,
  answering,
  timedOut,
  dropped,
  paused,
  denied,
  ended,
}

typedef VoiceLine = ({bool reader, String text, bool stopped});
typedef Passage = ({String bookId, String href, int offset});
typedef VoiceActions = Map<String, Future<bool> Function()>;
typedef Acted = ({String action, bool done});

class Conversation extends ChangeNotifier {
  Conversation(
    this._open,
    this._audio,
    this.agent, {
    this.simulated = false,
    this.language = '',
    this.actions = const {},
    this.deeds,
  });
  final bool simulated;
  final String language;
  final VoiceActions actions;
  final VoiceDeeds? deeds;
  final Future<VoiceWire> Function() _open;
  final VoiceAudio _audio;
  final VoiceAgentInfo agent;
  String get account => agent.name_;
  TalkPhase phase = TalkPhase.ended;
  final lines = <VoiceLine>[];
  String hearing = '';
  String? refusal;
  Acted? acted;
  Set<String> _offered = const {};
  bool spoken = true, playing = false, microphoneDenied = false;
  bool _noAnswer = false, _partial = false;
  bool _answeredTurn = false, _mayPlayTail = false;
  Passage? _at;
  int _session = 0, _take = 0, _output = 0;
  int _stopping = 0, _stopped = 0, _sounding = 0;
  bool _numbered = false;
  VoiceWire? _wire;
  Timer? _timer;
  bool get noAnswer => _noAnswer;
  bool get _idle => phase == TalkPhase.ready || phase == TalkPhase.timedOut;
  bool get canType =>
      agent.typed && (_idle || phase == TalkPhase.denied && microphoneDenied);
  bool get canSpeak => _idle && !microphoneDenied;
  bool get answering =>
      phase == TalkPhase.thinking || phase == TalkPhase.answering;

  void _enter(TalkPhase next) {
    _timer?.cancel();
    phase = next;
    if (next == TalkPhase.listening || next == TalkPhase.thinking) {
      _timer = Timer(
        Duration(seconds: next == TalkPhase.listening ? 8 : 20),
        () {
          _cancel();
          _noAnswer = next == TalkPhase.thinking;
          _enter(TalkPhase.timedOut);
        },
      );
    } else if (next == TalkPhase.answering && !playing) {
      _timer = Timer(const Duration(seconds: 20), () {
        _cancel();
        _noAnswer = false;
        _enter(TalkPhase.timedOut);
      });
    }
    notifyListeners();
  }

  void _send(VoiceClientMessage message) => _wire?.send(encodeVoice(message));
  VoiceReplies get _mode => spoken ? VoiceReplies.spoken : VoiceReplies.text;
  Future<void> start(Passage at) async {
    if (phase != TalkPhase.ended && phase != TalkPhase.dropped) return;
    _at = at;
    refusal = null;
    _stopping = _stopped = _sounding = 0;
    _numbered = false;
    _offered = const {};
    _answeredTurn = false;
    _mayPlayTail = false;
    final mine = ++_session;
    _enter(TalkPhase.connecting);
    try {
      final wire = await _open();
      if (_session != mine) {
        wire.close();
        return;
      }
      _wire = wire;
      wire.frames.listen(
        (frame) {
          if (mine == _session) _receive(frame);
        },
        onError: (Object _) {
          if (mine == _session) _lost();
        },
        onDone: () {
          if (mine == _session) _lost();
        },
        cancelOnError: true,
      );
      _send(
        VoiceOpen(
          bookId: at.bookId,
          href: at.href,
          offset: at.offset,
          replies: _mode,
          agent: agent.id.isEmpty ? null : agent.id,
          language: language.isEmpty ? null : language,
          actions: _able.isEmpty ? null : _able,
          numbered: true,
          tracked: deeds == null ? null : true,
          until: deeds?.until,
        ),
      );
    } on Object {
      if (_session == mine) _lost();
    }
  }

  List<String> get _able => [
    for (final action in agent.actions)
      if (deeds != null && VoiceDeeds.can.contains(action) ||
          actions.containsKey(action))
        action,
  ];

  void _lost({bool denied = false}) {
    denied = denied || phase == TalkPhase.connecting;
    _disconnect();
    if (denied) microphoneDenied = false;
    _enter(denied ? TalkPhase.denied : TalkPhase.dropped);
  }

  void resume() {
    if (phase == TalkPhase.dropped && _at != null) {
      unawaited(start(_at!));
    } else if (phase == TalkPhase.paused || phase == TalkPhase.timedOut) {
      _enter(TalkPhase.ready);
    }
  }

  void _stopHearing() {
    _take++;
    hearing = '';
    _audio.stopHearing();
  }

  void _silence() {
    _output++;
    playing = false;
    _audio.silence();
  }

  void _cancel() {
    _stopHearing();
    _silence();
    _answeredTurn = false;
    _mayPlayTail = false;
    if (_partial) {
      lines.last = (reader: false, text: lines.last.text, stopped: true);
      _partial = false;
    }
    if (_numbered && _wire != null) _stopping++;
    _send(const VoiceCancel());
  }

  void interrupt({bool background = false}) {
    if (phase != TalkPhase.listening && !answering) return;
    _cancel();
    _enter(background ? TalkPhase.paused : TalkPhase.ready);
  }

  void choose(bool aloud) {
    if (aloud == spoken || phase == TalkPhase.ended) return;
    spoken = aloud;
    _send(VoiceChooseReplies(mode: _mode));
    if (!spoken) {
      _mayPlayTail = false;
      if (playing) {
        _silence();
        if (!_partial && phase == TalkPhase.answering) {
          _enter(TalkPhase.ready);
          return;
        }
      }
    }
    notifyListeners();
  }

  Future<void> speak() async {
    if (!canSpeak) return;
    _answeredTurn = false;
    _mayPlayTail = false;
    final take = ++_take;
    _enter(TalkPhase.listening);
    _send(const VoiceListen());
    var allowed = false;
    try {
      allowed = await _audio.hear((bytes) {
        if (take == _take && phase == TalkPhase.listening && bytes.isNotEmpty) {
          _wire?.send(bytes);
        }
      });
    } on Object {
      allowed = false;
    }
    if (!allowed && take == _take) {
      _cancel();
      microphoneDenied = true;
      _enter(TalkPhase.denied);
    }
  }

  String _limit(String value, int max) {
    if (value.length <= max) return value;
    return value.substring(
      0,
      (value.codeUnitAt(max - 1) & 0xfc00) == 0xd800 ? max - 1 : max,
    );
  }

  void type(String question) {
    final words = _limit(question.trim(), 2000);
    if (!canType || words.isEmpty) return;
    _asked(words);
    _send(VoiceText(text: words));
  }

  void _asked(String words) {
    acted = null;
    deeds?.heardMore();
    _answeredTurn = false;
    _mayPlayTail = false;
    lines.add((reader: true, text: words, stopped: false));
    _enter(TalkPhase.thinking);
  }

  bool _late(int? answer) =>
      _stopping > 0 || (answer ?? _stopped + 1) <= _stopped;

  void _play(Uint8List pcm) {
    final canPlay = answering || (phase == TalkPhase.ready && _mayPlayTail);
    if (!spoken || !canPlay || pcm.length < 2 || pcm.length.isOdd) return;
    if (_numbered && _late(_sounding)) return;
    playing = true;
    _enter(TalkPhase.answering);
    final output = ++_output;
    _audio.play(pcm, () {
      if (output != _output || !playing) return;
      playing = false;
      if (!_partial && _answeredTurn && answering) {
        _mayPlayTail = true;
        _enter(TalkPhase.ready);
      } else if (answering) {
        _enter(TalkPhase.answering);
      } else {
        notifyListeners();
      }
    });
  }

  void _receive(Object frame) {
    if (frame is List<int>) {
      _play(frame is Uint8List ? frame : Uint8List.fromList(frame));
      return;
    }
    if (frame is! String) return;
    switch (decodeVoice(frame)) {
      case null:
        return;
      case VoiceConnected(:final numbered, :final actions):
        _numbered = numbered == true;
        _offered = {...?actions};
        if (_at case final at?) {
          deeds?.attach(_send, (href: at.href, offset: at.offset));
        }
        if (phase == TalkPhase.connecting) _enter(TalkPhase.ready);
      case VoiceDenied(:final code):
        refusal = code;
        _lost(denied: true);
      case VoiceEnded() || VoiceDropped():
        _lost();
      case VoiceStopped(:final answer):
        if (_stopping > 0) _stopping--;
        if (answer > _stopped) _stopped = answer;
      case VoiceSpeaking(:final answer):
        _sounding = answer;
      case final VoiceAction asked when asked.id != null:
        unawaited(deeds?.perform(asked, wanted: _stopping == 0));
      case VoiceAction(:final action):
        if (_stopping == 0) unawaited(_act(action));
      case final VoiceQuestion question:
        deeds?.asked(question);
      case final VoiceUnclear message:
        deeds?.unclear(message);
      case final VoiceOutcome outcome:
        deeds?.became(outcome);
      case VoiceHeard(:final text, final_: final done):
        if (_stopping == 0) _heard(text, done: done);
      case VoiceAnswer(:final text, final_: final done, :final answer):
        if (!_late(answer)) _answered(text, done: done);
    }
  }

  Future<void> _act(String action) async {
    final carryOut = actions[action];
    if (carryOut == null || !_offered.contains(action)) return;
    final mine = _session;
    var done = false;
    try {
      done = await carryOut();
    } on Object catch (_) {}
    if (mine != _session) return;
    acted = (action: action, done: done);
    notifyListeners();
  }

  void _heard(String text, {required bool done}) {
    if (phase != TalkPhase.listening) return;
    if (!done) {
      hearing = _limit(hearing + text, 2000);
      notifyListeners();
      return;
    }
    _stopHearing();
    final words = _limit(text, 2000).trim();
    if (words.isEmpty) {
      _noAnswer = false;
      _enter(TalkPhase.timedOut);
    } else {
      _asked(words);
    }
  }

  void _answered(String text, {required bool done}) {
    if (!answering) return;
    final before = _partial ? lines.removeLast().text : '';
    final words = done && _partial ? before : before + text;
    lines.add((reader: false, text: _limit(words, 4000), stopped: false));
    _partial = !done;
    if (done) {
      _answeredTurn = true;
      _mayPlayTail = spoken;
    }
    _enter(done && !playing ? TalkPhase.ready : TalkPhase.answering);
  }

  void _disconnect() {
    _session++;
    _timer?.cancel();
    deeds?.detach();
    _wire?.close();
    _wire = null;
    _cancel();
  }

  void end() {
    if (phase == TalkPhase.ended) return;
    _send(const VoiceEnd());
    _disconnect();
    _at = null;
    lines.clear();
    _audio.release();
    phase = TalkPhase.ended;
  }

  @override
  void dispose() {
    end();
    super.dispose();
  }
}
