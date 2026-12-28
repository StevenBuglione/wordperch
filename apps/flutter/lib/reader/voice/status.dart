import '../i18n/language.dart';
import 'conversation.dart';
import 'deeds.dart';

extension SpokenStatus on Conversation {
  String status(ReaderStrings w) => switch (phase) {
    TalkPhase.connecting => w.studyVoiceConnecting(account),
    TalkPhase.ready when microphoneFailed => w.composerMicFailed,
    TalkPhase.ready when muted && canSpeak => w.voiceMuted,
    TalkPhase.ready when lines.isEmpty =>
      canSpeak ? w.studyVoiceReadySpeak : w.studyVoiceReadyType,
    TalkPhase.ready =>
      canSpeak ? w.studyVoiceFollowUpSpeak : w.studyVoiceFollowUpType,
    _ => progress(w),
  };

  String progress(ReaderStrings w) => switch (phase) {
    TalkPhase.connecting || TalkPhase.ready => '',
    TalkPhase.listening when missed => w.voiceMissed,
    TalkPhase.listening => w.studyVoiceListening,
    TalkPhase.thinking => w.studyVoiceThinking,
    TalkPhase.answering when continuous && microphoneOpen && agent.interrupts =>
      w.voiceAnsweringLive,
    TalkPhase.answering =>
      playing ? w.studyVoiceAnsweringAloud : w.studyVoiceAnswering,
    TalkPhase.timedOut =>
      noAnswer ? w.studyVoiceNoAnswer : w.studyVoiceNothingHeard,
    TalkPhase.dropped => stopped(w) ?? w.studyVoiceDropped,
    TalkPhase.paused => w.studyVoicePaused,
    TalkPhase.denied when microphoneDenied =>
      agent.typed ? w.studyVoiceMicDenied : w.voiceMicNeeded,
    TalkPhase.denied => switch (refusal) {
      'book_private' => w.voiceBookPrivate,
      'permission_denied' => w.voiceAiOff,
      'sign_in_required' => w.voiceSignInAgain,
      'passage_out_of_reach' => w.voiceOutOfReach,
      'signed_out' => w.voiceSignedOut(account),
      'voice_agent_not_found' => w.voiceTurnedOff,
      'voice_not_allowed' => w.voiceNotAllowed(account),
      'voice_not_recognized' => w.voiceNotRecognized(account),
      'voice_consent_required' => w.voiceAgreeFirst(account),
      _ => w.studyVoiceAccountDenied(account),
    },
    TalkPhase.ended => w.studyVoiceEnded,
  };

  String? stopped(ReaderStrings w) => switch (dropCode) {
    'voice_not_allowed' => w.voiceNotAllowed(account),
    'signed_out' => w.voiceSignedOut(account),
    'voice_agent_not_found' => w.voiceTurnedOff,
    _ => null,
  };

  String privacy(ReaderStrings w) => saves
      ? microphoneDenied
            ? w.voiceSavedHere
            : w.voiceLivePrivacy
      : microphoneDenied || continuous
      ? w.phoneVoiceClear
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
    DeedState.asks => _question(w),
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
      VoiceDeed.onlyNamed => w.voiceChaptersOnlyNamed,
      'passage' => w.voiceUnclearPassage,
      'words' => w.voiceUnclearWords,
      _ => w.voiceUnclearAction,
    },
    DeedState.failed => switch (reason) {
      'sign_in_required' => w.voiceActSignIn,
      'permission_denied' => w.voiceAiOff,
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

  String _question(ReaderStrings w) => switch (action) {
    'note' => w.voiceNoteAsk,
    'bookmark' => w.voiceBookmarkAsk,
    'pause' => w.voicePauseAsk,
    'continue' => w.voiceReadAsk,
    'undo' => w.voiceUndoAsk,
    _ when ahead => w.voiceAheadAsk,
    'return' => w.voiceReturnAsk,
    'back' => w.voiceBackAsk,
    'forward' => w.voiceForwardAsk,
    _ => switch (chapter) {
      null => w.voiceMoveAsk,
      final number => w.voiceChapterAsk(number),
    },
  };

  String yes(ReaderStrings w) => switch (action) {
    'note' => w.commonSave,
    'bookmark' || 'pause' || 'continue' || 'undo' => w.commonYes,
    _ => w.voiceAheadGo,
  };

  String no(ReaderStrings w) => switch (action) {
    'note' => w.commonCancel,
    'bookmark' || 'pause' || 'continue' || 'undo' => w.commonNo,
    _ => w.voiceAheadStay,
  };

  String _edge(ReaderStrings w) =>
      reason == 'last' ? w.voiceMovedLast : w.voiceMovedFirst;
}
