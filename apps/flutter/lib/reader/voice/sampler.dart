import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/voice_agents.dart';
import '../../domain/loudness.dart';
import 'audio.dart';

class VoiceSampler extends ChangeNotifier {
  VoiceSampler(this.desk, this.makeAudio);
  final VoiceDesk desk;
  final VoiceAudio Function() makeAudio;
  VoiceAudio? _audio;
  final _heard = <String, Uint8List>{};
  final _since = Stopwatch();
  Loudness? _loud;
  Future<void> _last = Future.value();
  int _turn = 0;
  bool _closed = false;
  String? loading, playing;
  Object? problem;

  static String key(VoiceAgentInfo agent, String? voice) =>
      '${agent.id}\n${agent.destination}\n${voice ?? ''}';

  double get level => playing == null ? 0 : _loud?.at(_since.elapsed) ?? 0;

  bool get active => loading != null || playing != null;

  void _show({String? loading, String? playing, Object? problem}) {
    if (_closed) return;
    this.loading = loading;
    this.playing = playing;
    this.problem = problem;
    notifyListeners();
  }

  Future<void> hear(VoiceAgentInfo agent, String? voice, String language) {
    final turn = ++_turn;
    final id = key(agent, voice);
    _audio?.silence();
    final audio = _audio ??= makeAudio();
    if (_heard[id] case final sound?) {
      _play(audio, id, sound, turn);
      return Future.value();
    }
    _show(loading: id);
    final before = _last;
    return _last = _fetch(before, agent, voice, language, turn);
  }

  Future<void> _fetch(
    Future<void> before,
    VoiceAgentInfo agent,
    String? voice,
    String language,
    int turn,
  ) async {
    await before;
    if (_closed || turn != _turn) return;
    final id = key(agent, voice);
    try {
      final sound = await desk.sample(agent, voice, language);
      _heard[id] = sound;
      final audio = _audio;
      if (!_closed && turn == _turn && audio != null) {
        _play(audio, id, sound, turn);
      }
    } on Object catch (error) {
      if (turn == _turn) _show(problem: error);
    }
  }

  void _play(VoiceAudio audio, String id, Uint8List sound, int turn) {
    _loud = Loudness(sound);
    _since
      ..reset()
      ..start();
    _show(playing: id);
    audio.play(sound, () {
      if (turn == _turn) _show();
    });
  }

  void stop() {
    _turn++;
    _audio?.silence();
    if (active || problem != null) _show();
  }

  @override
  void dispose() {
    _closed = true;
    _turn++;
    if (_audio case final audio?) {
      audio.silence();
      unawaited(audio.release());
    }
    super.dispose();
  }
}
