import '../../domain/ai_problems.dart';
import '../../domain/figures.dart';
import '../i18n/language.dart';

String get tooLong => shownWords.aiProblemTooLong(
  shownWords.figures(groupedCount(longestMessage)),
);
String get aiTurnedOff => shownWords.aiProblemTurnedOff;
String get aiNotOnThisTv => shownWords.tvAiOff;

String? aiRefusal(String code) =>
    code == 'permission_denied' ? aiTurnedOff : aiProblem(code);

String? aiProblem(String code, [ReaderStrings? words]) {
  final w = words ?? shownWords;
  return switch (code) {
    'tv_ai_off' || 'tv_ai_by_use_off' => aiNotOnThisTv,
    'ai_project_full' => w.aiProjectLimit,
    'too_many_ai_projects' => w.aiProblemTooManyProjects,
    'ai_project_not_found' => w.aiProblemProjectGone,
    'ai_thread_busy' => w.aiProblemChatBusy,
    'ai_task_stopped' => w.aiProblemStopped,
    'ai_model_required' => w.aiProblemNoAccount,
    'ai_answer_empty' => w.aiProblemEmpty,
    'ai_turn_budget' => w.aiProblemBudget,
    'ai_answer_unusable' => w.aiProblemUnusable,
    'intelligence_book_private' ||
    'ai_book_private' ||
    'book_private_from_ai' => w.aiProblemBookPrivate,
    'intelligence_account_required' ||
    'provider_not_found' => w.aiAccountMissingUnnamed,
    'intelligence_limit_daily' => w.aiProblemLimitDaily,
    'intelligence_limit_monthly' => w.aiProblemLimitMonthly,
    'intelligence_limit_spend' => w.aiProblemLimitSpend,
    'provider_grant_required' => w.aiProblemGrant,
    'provider_task_unsupported' => w.aiProblemUnsupportedHere,
    'remote_provider_consent_required' => w.aiProblemConsent,
    'openrouter_free_consent_required' => w.aiProblemFreeTerms,
    'openrouter_spend_limits_required' => w.aiProblemSpendLimits,
    'openrouter_free_busy' || 'local_provider_busy' => w.aiProblemModelBusy,
    'openrouter_credit' => w.aiProblemCredit,
    'openrouter_quota' => w.aiProblemQuota,
    'local_provider_unavailable' => w.aiProblemNoAnswer,
    _ => _named(w, code),
  };
}

typedef _Account = ({String name, String inside, String plan});

_Account? _account(ReaderStrings w, String id) => switch (id) {
  'claude' => (name: 'Claude', inside: 'Claude', plan: w.aiProblemPlanClaude),
  'codex' => (name: 'ChatGPT', inside: 'ChatGPT', plan: w.aiProblemPlanChatgpt),
  'openrouter' => (
    name: 'OpenRouter',
    inside: 'OpenRouter',
    plan: w.aiProblemPlanOpenrouter,
  ),
  'provider' => (
    name: w.aiProblemPlanOther,
    inside: w.aiProblemAccountInside,
    plan: w.aiProblemPlanOther,
  ),
  _ => null,
};

String? _named(ReaderStrings w, String code) {
  final split = code.indexOf('_');
  final about = split < 0 ? null : _account(w, code.substring(0, split));
  if (about == null) return null;
  return switch (code.substring(split + 1)) {
    'signed_out' => w.aiProblemSignedOut(about.name),
    'account' || 'quota' || 'credit' => w.aiProblemPlanRefuses(about.plan),
    'unavailable' => w.aiProblemUnavailable(about.name),
    'failed' => w.aiProblemFailed(about.name),
    'not_allowed' => w.aiProblemNotAllowed(about.name),
    'outcome_unknown' => w.aiProblemOutcomeUnknown(about.name),
    'busy' => w.aiProblemBusy(about.name),
    'unsupported' => w.aiProblemUnsupported(about.name),
    'cancelled' => w.aiProblemStopped,
    'agreement_required' ||
    'agreement_changed' => w.aiProblemAgreement(about.inside),
    'adults_only' => w.aiProblemAdultsOnly(about.name),
    'operator_only' => w.aiProblemOwnerOnly(about.inside),
    _ => null,
  };
}

String told(ReaderStrings w, String? code, String message) =>
    w.asWritten || code == null ? message : _told(w, code) ?? message;

String? _told(ReaderStrings w, String code) => switch (code) {
  'permission_denied' => w.voiceAiOff,
  'voice_agent_not_found' => w.voiceTurnedOff,
  'ai_message_too_long' => tooLong,
  'server_restarted' => w.aiToldRestarted,
  'upstream_unavailable' => w.aiProblemNoAnswer,
  'ai_limit_reached' || 'spend_limit_reached' => w.aiProblemLimitSpend,
  'intelligence_comparison_used' ||
  'intelligence_comparison_limit' => w.aiToldComparisons,
  'intelligence_confirmation_required' => w.aiToldConfirmation,
  'study_prompt_consent_required' => w.aiToldStudyConsent,
  'curator_grant_required' || 'study_schedule_grant_required' => w.aiToldOwner,
  'invalid_question' => w.aiToldQuestion,
  'invalid_word' => w.aiToldWord,
  'book_not_found' => w.aiToldNoBook,
  'voice_dropped' || 'codex_voice_dropped' => w.aiToldVoiceDropped,
  'notebook_answer_unusable' => w.aiToldNotesUnusable,
  'notebook_changed' => w.aiToldNotesChanged,
  'notebook_reader_moved_back' => w.aiToldNotesMoved,
  'notebook_full' => w.aiToldNotesFull,
  'notebook_notes_waited' => w.aiToldNotesWaited,
  'notebook_daily_notes' => w.aiToldNotesDaily,
  'intelligence_conflict' => w.aiToldMovedOn,
  'ai_provider_not_found' => w.aiToldNoProvider,
  'no_library' => w.aiToldNoLibrary,
  'upstream_key_rejected' => w.aiToldLibraryKey,
  'loan_paused' => w.problemLoanPaused,
  'sign_in_required' => w.aiToldSignIn,
  'codex_voice_off' => w.aiToldVoiceOff,
  'codex_voice_unavailable' => w.aiToldVoiceUnavailable,
  'server_error' => w.aiToldServer,
  'study_highlight_unread' => w.studyHighlightUnread,
  'study_unread' => w.studyUnread,
  'study_too_short' => w.studyTooShort,
  'study_quiz_done' => w.studyQuizDone,
  'study_quiz_changed' => w.studyQuizChanged,
  'word_not_synced' => w.readerWordNotSynced,
  'word_undefined' => w.readerWordUndefined,
  'word_untranslated' => w.readerWordUntranslated,
  _ => aiProblem(code, w),
};
