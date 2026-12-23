import '../i18n/language.dart';
import 'conversation.dart';

extension SpokenStatus on Conversation {
  String status(ReaderStrings w) => switch (phase) {
    TalkPhase.connecting => w.studyVoiceConnecting(account),
    TalkPhase.ready when muted && canSpeak => w.voiceMuted,
    TalkPhase.ready when lines.isEmpty =>
      canSpeak ? w.studyVoiceReadySpeak : w.studyVoiceReadyType,
    TalkPhase.ready =>
      canSpeak ? w.studyVoiceFollowUpSpeak : w.studyVoiceFollowUpType,
    _ => progress(w),
  };

  String progress(ReaderStrings w) => switch (phase) {
    TalkPhase.connecting || TalkPhase.ready => '',
    TalkPhase.listening => w.studyVoiceListening,
    TalkPhase.thinking => w.studyVoiceThinking,
    TalkPhase.answering when continuous && microphoneOpen && agent.interrupts =>
      w.voiceAnsweringLive,
    TalkPhase.answering =>
      playing ? w.studyVoiceAnsweringAloud : w.studyVoiceAnswering,
    TalkPhase.timedOut =>
      noAnswer ? w.studyVoiceNoAnswer : w.studyVoiceNothingHeard,
    TalkPhase.dropped => w.studyVoiceDropped,
    TalkPhase.paused => w.studyVoicePaused,
    TalkPhase.denied when microphoneDenied =>
      agent.typed ? w.studyVoiceMicDenied : w.voiceMicNeeded,
    TalkPhase.denied => switch (refusal) {
      'book_private' => w.voiceBookPrivate,
      'passage_out_of_reach' => w.voiceOutOfReach,
      'voice_consent_required' => w.voiceAgreeFirst(account),
      _ => w.studyVoiceAccountDenied(account),
    },
    TalkPhase.ended => w.studyVoiceEnded,
  };

  String privacy(ReaderStrings w) => microphoneDenied
      ? w.phoneVoiceClear
      : continuous
      ? w.voiceLivePrivacy
      : w.phoneVoicePrivacy;

  String? goes(ReaderStrings w) =>
      agent.destination.isEmpty ? null : w.voiceGoes(agent.destination);

  String? outcome(ReaderStrings w) => switch (acted) {
    (action: 'bookmark', done: true) => w.voiceBookmarked,
    (action: 'bookmark', done: false) => w.voiceBookmarkFailed,
    _ => null,
  };
}
