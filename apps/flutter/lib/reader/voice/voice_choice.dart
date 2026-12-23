import 'package:flutter/foundation.dart';

import '../../data/voice_agents.dart';

typedef VoicePick = ({String agent, String? voice});

class VoiceChoice extends ChangeNotifier {
  VoiceChoice(this.desk) : _before = _saved(desk);
  final VoiceDesk desk;
  final VoicePick? _before;
  VoicePick? _wanted;
  Future<void>? _saving;
  bool failed = false;

  static VoicePick? _saved(VoiceDesk desk) => switch (desk.offer.current) {
    final agent? => (agent: agent.id, voice: agent.voice),
    null => null,
  };

  VoicePick? get inUse => _saved(desk);
  bool get saving => _saving != null;
  bool get changed => inUse != _before;

  void want(VoiceAgentInfo agent, String? voice) {
    _wanted = (agent: agent.id, voice: voice);
    if (!failed) return;
    failed = false;
    notifyListeners();
  }

  Future<bool> save({bool agreed = false}) async {
    while (_saving != null) {
      await _saving;
    }
    final wanted = _wanted;
    _wanted = null;
    if (wanted == null) return !failed;
    final agent = desk.offer.agents
        .where((agent) => agent.id == wanted.agent)
        .firstOrNull;
    if (agent == null || agent.allowed == false && !agreed) return false;
    if (wanted == inUse && agent.allowed != false) return true;
    final work = _send(agent, wanted.voice);
    _saving = work;
    notifyListeners();
    await work;
    _saving = null;
    notifyListeners();
    return !failed;
  }

  Future<void> _send(VoiceAgentInfo agent, String? voice) async {
    try {
      await desk.change(agent, allowed: true, voice: voice);
      failed = false;
    } on Object catch (_) {
      failed = _wanted == null;
    }
  }
}
