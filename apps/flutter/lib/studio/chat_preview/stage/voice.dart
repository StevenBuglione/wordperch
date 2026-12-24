import 'dart:async';

import '../../../data/voice_agents.dart';
import '../../../data/voice_wire.dart';
import '../../../domain/stage_event.dart';
import '../../../reader/live/stage/feed.dart';
import '../../../reader/voice/conversation.dart';
import '../../../reader/voice/deeds.dart';
import '../live.dart';
import 'script.dart';
import 'wire.dart';

class StagedConversation extends Conversation implements StageFeed {
  factory StagedConversation(
    StageScript script,
    VoiceAgentInfo agent, {
    bool canTouch = true,
    VoiceDeeds? deeds,
    int Function()? now,
  }) {
    final wire = StagedWire(script, agent, now: now);
    return StagedConversation._(
      wire,
      () async => wire,
      wire.sound,
      agent,
      canTouch,
      deeds: deeds,
      now: now,
    );
  }
  StagedConversation._(
    this.staged,
    Future<VoiceWire> Function() open,
    PreviewSound sound,
    VoiceAgentInfo agent,
    this.canTouch, {
    super.deeds,
    super.now,
  }) : super(open, sound, agent, simulated: true);
  final StagedWire staged;

  @override
  final bool canTouch;

  @override
  Stream<StageEvent> get events => staged.events.stream;
  @override
  StagePoint get heard => staged.heard;
  @override
  bool get canInterrupt => staged.free;

  @override
  void touched(StageTouch touch) {
    if (answering || playing) interrupt();
    staged.touched(touch);
  }

  void jump(int beat, String? cue) => staged.jump(beat, cue);
}
