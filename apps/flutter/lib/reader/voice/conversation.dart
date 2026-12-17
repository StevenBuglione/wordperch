import 'dart:async';
import 'package:flutter/foundation.dart';
import '../../data/voice_wire.dart';
import 'audio.dart';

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

/// One deliberate Talk session. This never owns the book text, a stored
/// transcript, a provider key or an automatic reconnect policy.
class Conversation extends ChangeNotifier {
  Conversation(this._open, this._audio, this.account);
  final Future<VoiceWire> Function() _open;
  final VoiceAudio _audio;
  final String account;
  TalkPhase phase = TalkPhase.ended;
  final lines = <VoiceLine>[];
  String hearing = '';
  bool spoken = true, playing = false, microphoneDenied = false;
  bool _noAnswer = false, _partial = false;
  Passage? _at;
  int _session = 0, _take = 0, _output = 0;
  VoiceWire? _wire;
  Timer? _timer;
  bool get noAnswer => _noAnswer;
  bool get canType =>
      phase == TalkPhase.ready ||
      phase == TalkPhase.timedOut ||
      phase == TalkPhase.denied && microphoneDenied;
  bool get canSpeak => canType && !microphoneDenied;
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
    }
    notifyListeners();
  }

  void _send(VoiceClientMessage message) => _wire?.send(encodeVoice(message));
  VoiceReplies get _mode => spoken ? VoiceReplies.spoken : VoiceReplies.text;
  Future<void> start(Passage at) async {
    if (phase != TalkPhase.ended && phase != TalkPhase.dropped) return;
    _at = at;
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
        ),
      );
    } on Object {
      if (_session == mine) _lost();
    }
  }

  void _lost({bool denied = false}) {
    denied = denied || phase == TalkPhase.connecting;
    _disconnect();
    // An account refusal never enables typing, even after a mic refusal.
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
    if (_partial) {
      lines.last = (reader: false, text: lines.last.text, stopped: true);
      _partial = false;
    }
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
    if (!spoken && playing) {
      _silence();
      if (!_partial && phase == TalkPhase.answering) {
        _enter(TalkPhase.ready);
        return;
      }
    }
    notifyListeners();
  }

  Future<void> speak() async {
    if (!canSpeak) return;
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
    lines.add((reader: true, text: words, stopped: false));
    _enter(TalkPhase.thinking);
  }

  void _receive(Object frame) {
    if (frame is List<int>) {
      if (!spoken || !answering || frame.length < 2 || frame.length.isOdd) {
        return;
      }
      playing = true;
      _enter(TalkPhase.answering);
      final output = ++_output;
      _audio.play(frame is Uint8List ? frame : Uint8List.fromList(frame), () {
        if (output != _output || !playing) return;
        playing = false;
        if (!_partial && answering) {
          _enter(TalkPhase.ready);
        } else {
          notifyListeners();
        }
      });
      return;
    }
    if (frame is! String) return;
    switch (decodeVoice(frame)) {
      case null:
        return;
      case VoiceConnected():
        if (phase == TalkPhase.connecting) _enter(TalkPhase.ready);
      case VoiceDenied():
        _lost(denied: true);
      case VoiceEnded() || VoiceDropped():
        _lost();
      case VoiceHeard(:final text, final_: final done):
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
      case VoiceAnswer(:final text, final_: final done):
        if (!answering) return;
        // Final frames repeat the full line; do not append it twice.
        final before = _partial ? lines.removeLast().text : '';
        final words = done && _partial ? before : before + text;
        lines.add((reader: false, text: _limit(words, 4000), stopped: false));
        _partial = !done;
        _enter(done && !playing ? TalkPhase.ready : TalkPhase.answering);
    }
  }

  void _disconnect() {
    _session++;
    _timer?.cancel();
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
