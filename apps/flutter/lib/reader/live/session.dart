import 'package:flutter/foundation.dart';

import '../../data/voice_agents.dart';

enum LivePhase {
  connecting,
  listening,
  thinking,
  speaking,
  interrupted,
  muted,
  reconnecting,
  ended,
}

enum LiveProblem { refused, microphone, dropped, away, unanswered, unheard }

typedef LiveCaption = ({String text, bool finished, bool stopped});
typedef LivePassage = ({String quote, int? chapter});
typedef LiveOpening = ({String? thread, String? book, String? title});

abstract interface class LiveSession implements Listenable {
  LivePhase get phase;
  LiveProblem? get problem;
  bool get muted;
  bool get canType;
  ValueListenable<double> get input;
  ValueListenable<double> get output;
  LiveCaption? get reader;
  LiveCaption? get answer;
  LivePassage? get cited;
  String get agent;
  String? get voice;

  void mute({required bool on});
  void interrupt();
  void type(String words);
  Future<void> speakAs(VoiceAgentInfo agent, SpeechVoice? voice);
  Future<String?> end();
  void dispose();
}
