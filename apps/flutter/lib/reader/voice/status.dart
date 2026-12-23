import '../i18n/language.dart';
import 'conversation.dart';
import 'deeds.dart';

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

extension DeedWords on VoiceDeed {
  String said(ReaderStrings w) => switch (state) {
    DeedState.asks => action == 'note' ? w.voiceNoteAsk : w.voiceAheadAsk,
    DeedState.saving => w.voiceSavingNow,
    DeedState.unknown => w.voiceNotSure,
    DeedState.dismissed => '',
    DeedState.already => w.voiceBookmarkAlready,
    DeedState.saved => action == 'note' ? w.voiceNoteSaved : w.voiceBookmarked,
    DeedState.undone =>
      action == 'note' ? w.voiceNoteUndone : w.voiceBookmarkUndone,
    DeedState.edge => _edge(w),
    DeedState.done => switch (action) {
      'pause' => w.voicePausedReading,
      'continue' => w.voiceReadingOn,
      'return' => w.voiceReturned,
      _ when reason.isNotEmpty => _edge(w),
      _ => switch (chapter) {
        null => w.voiceMoved,
        final number => w.voiceMovedTo(number),
      },
    },
    DeedState.unclear => switch (reason) {
      'back' => w.voiceUnclearBack,
      'chapter' => w.voiceUnclearChapter,
      'passage' => w.voiceUnclearPassage,
      'words' => w.voiceUnclearWords,
      _ => w.voiceUnclearAction,
    },
    DeedState.failed => switch (reason) {
      'sign_in_required' => w.voiceActSignIn,
      'voice_moved_device' => w.voiceActMovedDevice,
      'voice_book_changed' => w.voiceActBookChanged,
      'book_private' => w.voiceBookPrivate,
      'voice_nowhere_to_return' => w.voiceActNowhere,
      'voice_nothing_to_undo' || 'voice_action_not_found' => w.voiceActNothing,
      'voice_action_changed' => w.voiceUndoChanged,
      'voice_action_expired' => w.voiceUndoExpired,
      _ when action == 'note' => w.voiceNoteFailed,
      _ when action == 'bookmark' => w.voiceBookmarkFailed,
      _ => w.voiceActFailed,
    },
  };

  String _edge(ReaderStrings w) =>
      reason == 'last' ? w.voiceMovedLast : w.voiceMovedFirst;
}
