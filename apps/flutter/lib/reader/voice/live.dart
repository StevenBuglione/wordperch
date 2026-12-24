import '../../data/voice_agents.dart';
import '../../domain/stage_event.dart';
import '../../domain/thinking.dart';
import 'conversation.dart';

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

enum OrbState {
  connecting,
  listening,
  thinking,
  reading,
  speaking,
  muted,
  reconnecting,
  ended,
  failed,
}

enum LiveProblem {
  refused,
  microphone,
  unopened,
  dropped,
  away,
  unanswered,
  unheard,
}

typedef LiveCaption = ({String text, bool finished, bool stopped});

typedef Cited = ({int? chapter, String quote, StagePlace place});

typedef LiveVoice = ({
  LivePhase phase,
  LiveProblem? problem,
  bool muted,
  bool missed,
  double input,
  double output,
  LiveCaption? reader,
  LiveCaption? answer,
  String agent,
  String? voice,
  bool working,
  int? chapter,
  Thinking? thinking,
  Cited? cited,
  bool saves,
  String? thread,
});

extension OrbStates on LiveVoice {
  OrbState get orb => switch (phase) {
    LivePhase.connecting => OrbState.connecting,
    LivePhase.listening || LivePhase.interrupted => OrbState.listening,
    LivePhase.thinking =>
      chapter == null ? OrbState.thinking : OrbState.reading,
    LivePhase.speaking => OrbState.speaking,
    LivePhase.muted => OrbState.muted,
    LivePhase.reconnecting => OrbState.reconnecting,
    LivePhase.ended => problem == null ? OrbState.ended : OrbState.failed,
  };
}

LiveVoice liveVoice(
  Conversation talk, {
  double input = 0,
  double output = 0,
  LivePhase? lingers,
}) => (
  phase: _shown(talk, lingers),
  problem: _problem(talk),
  muted: !talk.microphoneOpen,
  missed: talk.missed,
  input: talk.microphoneOpen ? input : 0,
  output: output,
  reader: talk.hearing.trim().isNotEmpty
      ? (text: talk.hearing.trim(), finished: false, stopped: false)
      : _caption(talk, reader: true),
  answer: _caption(talk, reader: false),
  agent: talk.agent.name_,
  voice: _voice(talk.agent),
  working: talk.working,
  chapter: talk.chapter,
  thinking: talk.sharesWork ? talk.thinking : null,
  cited: talk.cited,
  saves: talk.saves,
  thread: talk.thread,
);

LivePhase _shown(Conversation talk, LivePhase? lingers) {
  final now = _phase(talk);
  final resting = switch (talk.phase) {
    TalkPhase.ready || TalkPhase.thinking => true,
    TalkPhase.answering => talk.working && !talk.playing && !talk.unfinished,
    TalkPhase.listening => !talk.talkedOver && talk.hearing.trim().isEmpty,
    _ => false,
  };
  if (!resting) return now;
  return lingers ?? (talk.working ? LivePhase.thinking : now);
}

LivePhase _phase(Conversation talk) => switch (talk.phase) {
  TalkPhase.connecting =>
    talk.reconnecting ? LivePhase.reconnecting : LivePhase.connecting,
  TalkPhase.listening =>
    talk.talkedOver ? LivePhase.interrupted : LivePhase.listening,
  TalkPhase.thinking => LivePhase.thinking,
  TalkPhase.answering => LivePhase.speaking,
  TalkPhase.ready || TalkPhase.timedOut || TalkPhase.paused => LivePhase.muted,
  TalkPhase.denied => talk.microphoneDenied ? LivePhase.muted : LivePhase.ended,
  TalkPhase.dropped || TalkPhase.ended => LivePhase.ended,
};

LiveProblem? _problem(Conversation talk) => switch (talk.phase) {
  TalkPhase.dropped => LiveProblem.dropped,
  TalkPhase.paused => LiveProblem.away,
  TalkPhase.timedOut =>
    talk.noAnswer ? LiveProblem.unanswered : LiveProblem.unheard,
  TalkPhase.denied when !talk.microphoneDenied => LiveProblem.refused,
  _ when talk.microphoneDenied => LiveProblem.microphone,
  _ => talk.microphoneFailed ? LiveProblem.unopened : null,
};

LiveCaption? _caption(Conversation talk, {required bool reader}) {
  final at = talk.lines.lastIndexWhere((line) => line.reader == reader);
  if (at < 0) return null;
  final line = talk.lines[at];
  final open = !reader && talk.unfinished && at == talk.lines.length - 1;
  return (text: line.text.trim(), finished: !open, stopped: line.stopped);
}

String? _voice(VoiceAgentInfo agent) {
  for (final voice in agent.voices) {
    if (voice.id == agent.voice) return voice.name_;
  }
  return null;
}
