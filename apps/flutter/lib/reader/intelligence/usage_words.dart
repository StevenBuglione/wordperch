import '../../data/api/models.g.dart'
    show PluginPayer, ReadAloudReceipt, UsageSummaryCostsItem;
import '../../domain/figures.dart';
import '../../domain/model_usage.dart';
import '../../domain/spending.dart';
import '../i18n/language.dart';
import '../reading_time.dart';
import 'model_words.dart';

String receiptCost(ReaderStrings w, int amount, String unit) {
  final least = leastMoney(amount, unit);
  return least == null
      ? w.figures(receiptMoney(amount, unit))
      : w.optionsMoneyLessThan(w.figures(least));
}

extension ReceiptWords on ModelReceipt {
  String providerLabel(ReaderStrings w) =>
      providerName ??
      switch (destination) {
        'openai' => w.optionsProcessingPlan,
        'local' => w.optionsProcessingLocal,
        'notes-sample' || 'companion-practice' => w.optionsProcessingPractice,
        _ => w.adminImageNotVerified,
      };

  String outcome(ReaderStrings w) => switch (state) {
    'completed' => w.optionsOutcomeCompleted,
    'started' => w.optionsOutcomeStarted,
    'cancelled' => w.optionsOutcomeCancelled,
    'sources' => w.optionsSourcesOnly,
    'unknown' => w.optionsOutcomeUnknown,
    'failed' => w.optionsOutcomeFailed,
    'refused' => w.optionsOutcomeRefused,
    _ => w.optionsOutcomeIncomplete,
  };

  String payment(ReaderStrings w) {
    if (resolution == 'not_charged') return w.optionsChargeMarked;
    if (state == 'refused') return w.optionsChargeNotCharged;
    if (charge == 'none') {
      return destination == 'local'
          ? w.optionsChargeNone
          : w.optionsChargeNonePractice;
    }
    if (charge == 'allowance') {
      return state == 'unknown'
          ? w.optionsChargeAllowanceUnconfirmed
          : w.optionsChargeAllowance;
    }
    if (cost != null && currency != null) {
      final value = receiptCost(w, cost!, currency!);
      if (charge == 'estimate') return w.optionsChargeEstimate(value);
      if (charge == 'confirmed') return value;
    }
    return w.optionsChargeUnknown;
  }

  String? tokens(ReaderStrings w) => switch ((input, output)) {
    (null, null) => null,
    (final int sent, null) => w.optionsTokensIn(w.figures(groupedCount(sent))),
    (null, final int got) => w.optionsTokensOut(w.figures(groupedCount(got))),
    (final int sent, final int got) => w.optionsTokensBoth(
      w.figures(groupedCount(sent)),
      w.figures(groupedCount(got)),
    ),
  };

  String line(ReaderStrings w, bool mixed) => switch (aloud) {
    final read? => _aloudLine(w, read),
    null => _requestLine(w, mixed),
  };

  String _aloudLine(ReaderStrings w, ReadAloudReceipt read) => {
    read.book,
    w.optionsReadAloudCharacters(w.figures(groupedCount(read.characters))),
    if (read.until - time >= 60) spelledTime(w, (read.until - time) ~/ 60),
    model,
    destination,
    ?switch (read.paidBy) {
      PluginPayer.nobody => null,
      PluginPayer.owner => w.optionsReadAloudPaidOwner,
      PluginPayer.reader => w.optionsReadAloudPaidYou,
    },
    if (charge != 'none') payment(w),
  }.join(' · ');

  String _requestLine(ReaderStrings w, bool mixed) => {
    if (mixed || provider != null) providerLabel(w),
    modelTitle(w, model),
    ?tokens(w),
    if (charge != 'none' || state == 'refused' || resolution != null)
      payment(w),
    outcome(w),
  }.join(' · ');

  String? comparison(ReaderStrings w, List<ModelReceipt> all) {
    if (compares != null) {
      final original = all.where((r) => r.id == compares).firstOrNull;
      return original == null
          ? w.optionsComparedWithEarlier
          : w.aiReceiptCompared(modelTitle(w, original.model));
    }
    final next = all.where((r) => r.compares == id).firstOrNull;
    return next == null
        ? null
        : w.optionsComparedWith(modelTitle(w, next.model));
  }
}

extension UsageWords on UsageSummary {
  String reported(ReaderStrings w) => _costs(w, costs);

  String? paid(ReaderStrings w) =>
      paidCosts.isEmpty ? null : _costs(w, paidCosts);

  String _costs(ReaderStrings w, Iterable<UsageSummaryCostsItem> rows) => [
    for (final row in rows)
      if (receiptCost(w, row.amount, row.currency) case final value)
        row.estimated == true ? w.adminUsageAboutPrice(value) : value,
  ].join(', ');

  String? limitNote(ReaderStrings w) => switch (limit) {
    null => null,
    (kind: UsageLimit.daySpent, used: _, :final most) => w.aiUsageDaySpent(
      most,
    ),
    (kind: UsageLimit.monthSpent, used: _, :final most) => w.aiUsageMonthSpent(
      most,
    ),
    (kind: UsageLimit.moneyOver, used: _, most: _) => w.aiUsageOver,
    (kind: UsageLimit.moneyClose, used: _, most: _) => w.aiUsageClose,
    (kind: UsageLimit.dayNear, :final used, :final most) => w.aiUsageDayNear(
      used,
      most,
    ),
    (kind: UsageLimit.monthNear, :final used, :final most) =>
      w.aiUsageMonthNear(used, most),
  };
}

String consentSummary(ReaderStrings w, ProviderTerms terms) => !terms.given
    ? w.settingsConsentNone
    : !terms.metered
    ? w.settingsConsentSetLimit(terms.label)
    : w.settingsConsentLimits(
        spendText(terms.bounds.request, terms.currency),
        spendText(terms.bounds.day, terms.currency),
      );
