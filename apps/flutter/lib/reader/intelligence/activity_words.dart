import '../../domain/activity.dart';
import '../../domain/task_state.dart';
import '../i18n/language.dart';
import 'model_words.dart';
import 'problem_words.dart';

extension ActionWords on JobAction {
  String label(ReaderStrings w) => switch (this) {
    JobAction.stop => w.aiStop,
    JobAction.cancel => w.commonCancel,
    JobAction.open => w.aiOpen,
    JobAction.review => w.aiReview,
    JobAction.retry => w.commonTryAgain,
  };
}

extension GroupWords on JobGroup {
  String label(ReaderStrings w) => switch (this) {
    JobGroup.running => w.aiSectionRunning,
    JobGroup.waiting => w.aiSectionWaiting,
    JobGroup.earlier => w.aiSectionEarlier,
  };
}

extension ActivityListWords on ActivityList {
  String spoken(ReaderStrings w) => switch ((active, queued)) {
    (0, 0) => w.aiTallyFinished,
    (0, _) => w.aiTallyWaiting(queued, queued),
    (_, 0) => w.aiTallyRunning(active, active),
    _ => w.aiTallyRunningWaiting(active, active, queued),
  };

  String? summary(ReaderStrings w) {
    final said = switch ((active, queued)) {
      (0, 0) => null,
      (0, _) => w.aiSummaryWaiting(queued, queued),
      (_, 0) => w.aiSummaryRunning(active, active),
      _ => w.aiSummaryRunningWaiting(active, active, queued),
    };
    return said != null && waiting.any((job) => job.free)
        ? '$said ${w.aiSummaryFreeQueue}'
        : said;
  }
}

final _plainTitle = RegExp(
  r'^(?:'
  r'Question|Explain|Recap|Quiz|Compare with a second model|Word|'
  r'Describe|Talk|Chapter summaries|Home edition|Study question|'
  r'Tidy notes|Preview|AI task'
  r')$',
);

final _ownTitles = <(RegExp, String Function(ReaderStrings, String))>[
  (RegExp(r'^Translate “(.+)”$'), (w, what) => w.aiJobTranslate(what)),
  (RegExp(r'^Define “(.+)”$'), (w, what) => w.aiJobDefine(what)),
  (RegExp(r'^Tidy notes on (.+)$'), (w, what) => w.aiJobTidy(what)),
  (RegExp(r'^One page for (.+)$'), (w, what) => w.aiJobOnePage(what)),
  (RegExp(r'^Trying a rule on (.+)$'), (w, what) => w.aiJobRule(what)),
  (RegExp(r'^Trying a layout on (.+)$'), (w, what) => w.aiJobLayout(what)),
  (RegExp(r'^Catch up on (.+)$'), (w, what) => w.aiJobCatchUp(what)),
  (RegExp(r'^Test me on (.+)$'), (w, what) => w.aiJobTestMe(what)),
  (RegExp(r'^Finding the place of “(.+)”$'), (w, what) => w.aiJobPlace(what)),
  (
    RegExp(r'^Finding out which book “(.+)” is$'),
    (w, what) => w.aiJobWhich(what),
  ),
];

extension JobWords on ActivityJob {
  String title(ReaderStrings w) {
    final own = ownTitle;
    if (own == null) return feature(w);
    if (w.asWritten) return own;
    if (_plainTitle.hasMatch(own)) return feature(w);
    if (work == 'ask') return own;
    for (final (pattern, said) in _ownTitles) {
      final found = pattern.firstMatch(own);
      if (found != null) return said(w, found[1]!);
    }
    return own;
  }

  String feature(ReaderStrings w) => switch (work) {
    'ask' => w.aiFeatureAsk,
    'explain' => w.aiFeatureExplain,
    'recap' => w.aiFeatureRecap,
    'quiz' || 'study_prompt' || 'study' => w.aiFeatureStudy,
    'compare' => w.aiFeatureCompare,
    'word' || 'words' => w.aiFeatureWords,
    'describe' || 'xray' => w.aiFeatureXray,
    'talk' => w.aiFeatureTalk,
    'prepare_books' => w.aiFeaturePrepareBooks,
    'home_edition' => w.aiFeatureHomeEdition,
    'preview' => w.aiFeaturePreview,
    'tidy' => w.aiFeatureNotes,
    _ => w.aiFeatureOther,
  };

  String? _model(ReaderStrings w) {
    final named = (provider?['model'] ?? provider?['label']) as String?;
    return named == null ? null : modelTitle(w, named);
  }

  String ended(ReaderStrings w, String when) =>
      [feature(w), ?(free ? w.aiFreeModel : _model(w)), when].join(' · ');

  String detail(ReaderStrings w, int now) {
    final seconds =
        ((finished ?? now) - started).clamp(0, 1125899906842624) ~/ 1000;
    final elapsed = seconds < 60 && !taskRunning(row)
        ? w.aiElapsedSeconds(seconds)
        : '${seconds ~/ 60}:${(seconds % 60).toString().padLeft(2, '0')}';
    return switch (status) {
      'running' || 'done' => ended(w, elapsed),
      'queued' => _waiting(w),
      'stopped' when problem == 'server_restarted' => w.aiStoppedRestart,
      'stopped' when row['stoppedBy'] == 'owner' => w.aiStoppedByOwner(elapsed),
      'stopped' => w.aiStoppedByYou(elapsed),
      'refused' => refusal(w),
      _ => switch ((row['error'] as Map?)?['message']) {
        final String message => told(w, problem, message),
        _ => jobFailure(w, problem ?? ''),
      },
    };
  }

  String _waiting(ReaderStrings w) {
    final about = feature(w);
    final ahead = (row['queue'] as Map?)?['position'] as int? ?? 0;
    return switch ((free, ahead > 0)) {
      (true, true) => w.aiRowWaitingFreeAhead(ahead, about, ahead),
      (true, false) => w.aiRowWaitingFree(about),
      (false, true) => w.aiRowWaitingTurnAhead(ahead, about, ahead),
      (false, false) => w.aiRowWaitingTurn(about),
    };
  }

  String refusal(ReaderStrings w) {
    final name =
        (provider?['label'] as String?)?.replaceFirst(RegExp('^Free · '), '') ??
        w.aiServiceFallback;
    final book = row['bookTitle'] as String?;
    final settings = w.aiPathIntelligence;
    final page = account == null ? settings : w.aiPathAccount(name);
    return switch (problem) {
      'openrouter_free_consent_required' => w.aiRefusedFreeTerms(
        w.aiPathOpenrouter,
      ),
      'openrouter_spend_limits_required' => w.aiRefusedSpendLimits(
        w.aiPathOpenrouter,
      ),
      'remote_provider_consent_required' => w.aiRefusedConsent(name, page),
      'intelligence_limit_spend' => w.aiRefusedLimitSpend(name, page),
      'openrouter_quota' => w.aiRefusedQuota(page),
      'openrouter_signed_out' => w.aiRefusedSignedOut(name, page),
      'intelligence_book_private' ||
      'ai_book_private' ||
      'book_private_from_ai' =>
        book == null
            ? w.aiRefusedBookPrivate
            : w.aiRefusedBookPrivateTitled(book),
      'intelligence_limit_daily' => w.aiRefusedLimitDaily(settings),
      'intelligence_limit_monthly' => w.aiRefusedLimitMonthly(settings),
      'intelligence_account_required' ||
      'provider_not_found' => w.aiRefusedAccountRequired(settings),
      'provider_grant_required' => w.aiRefusedGrant,
      'provider_task_unsupported' => w.aiRefusedUnsupported,
      'intelligence_confirmation_required' => w.aiRefusedConfirmation,
      'study_prompt_consent_required' => w.aiRefusedStudyConsent,
      'intelligence_comparison_used' ||
      'intelligence_comparison_limit' => w.aiRefusedComparisons,
      'openrouter_credit' => w.aiRefusedCredit,
      'openrouter_account' => w.aiRefusedRouterAccount,
      'openrouter_free_busy' || 'local_provider_busy' => w.aiRefusedBusy,
      'curator_grant_required' ||
      'study_schedule_grant_required' => w.aiRefusedOwner,
      'chapter_not_read' || 'reading_place_required' => w.aiRefusedReadFirst,
      null => w.aiRefusedNotSent,
      final String code => switch ((row['refusal'] as Map?)?['message']) {
        final String message => told(w, code, message),
        _ => aiProblem(code) ?? w.aiRefusedOther,
      },
    };
  }
}

String jobFailure(ReaderStrings w, String code) => switch (code) {
  'server_restarted' => w.aiStoppedRestart,
  _ when code.endsWith('_busy') => w.aiFailedBusy,
  _ when code.endsWith('_signed_out') => w.aiFailedSignedOut,
  _ when code.endsWith('_outcome_unknown') => w.aiFailedOutcomeUnknown,
  _ when code.contains('timeout') || code.contains('timed_out') =>
    w.aiFailedTimeout,
  _ => aiProblem(code) ?? w.aiFailed,
};
