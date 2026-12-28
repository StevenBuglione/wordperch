import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/model_usage.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../connections/activity.dart' show ago;
import '../i18n/language.dart';
import '../i18n/moments.dart';
import '../market/parts.dart' show MarketCapsule;
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'model_words.dart';
import 'sign_in.dart';
import 'usage_words.dart';

class RecentActivity extends StatefulWidget {
  const RecentActivity(this.store, {super.key});
  final ModelUsage store;
  @override
  State<RecentActivity> createState() => _RecentActivityState();
}

class _RecentActivityState extends State<RecentActivity> {
  List<ModelReceipt>? receipts;
  Timer? poll;
  String? busy;
  Retold? noticeSaid;
  String? get notice => noticeSaid?.call(shownWords);
  int generation = 0;
  @override
  void initState() {
    super.initState();
    if (!widget.store.api.isDisplay) unawaited(reload());
  }

  @override
  void dispose() {
    poll?.cancel();
    super.dispose();
  }

  Future<void> reload({Retold? message}) async {
    poll?.cancel();
    final version = ++generation;
    try {
      final rows = await widget.store.list();
      if (!mounted || version != generation) return;
      setState(() {
        receipts = rows;
        noticeSaid = message;
      });
      if (rows.any((r) => r.state == 'started')) {
        poll = Timer(const Duration(seconds: 5), reload);
      }
    } on Object catch (e) {
      if (mounted && version == generation) {
        setState(() {
          receipts = null;
          noticeSaid = (_) => humanError(e);
        });
      }
    }
  }

  Future<void> act(ModelReceipt r, {bool? mark}) async {
    if (busy != null) return;
    poll?.cancel();
    generation++;
    setState(() {
      busy = r.id;
      noticeSaid = null;
    });
    Retold? message;
    try {
      final result = await widget.store.check(r, notCharged: mark);
      if (result.uncertain) {
        message = (w) => w.aiReceiptUnconfirmed(r.providerLabel(w));
      }
    } on Object catch (_) {
      message = (w) => w.aiReceiptUnchecked;
    }
    if (mounted) await reload(message: message);
    if (mounted) setState(() => busy = null);
  }

  String get title => displayOf(context).mobile
      ? context.words.phoneAiRequests
      : context.words.settingsRecentActivity;

  Widget phone(
    List<ModelReceipt> rows,
    List<ModelReceipt> review,
    List<ModelReceipt> rest,
  ) {
    final words = context.words;
    PhoneRow receipt(ModelReceipt r) => PhoneRow(
      taskName(context.words, r.task),
      key: ValueKey(r.id),
      value: ago(context.words, r.last),
      subtitle: [
        r.line(context.words, true),
        ?r.comparison(context.words, rows),
        if (r.uncertain) words.phoneRequestUncertain,
      ].join('\n'),
      below: !r.uncertain && r.resolution != 'not_charged'
          ? null
          : Wrap(
              spacing: 8,
              children: [
                if (r.uncertain)
                  MarketCapsule(
                    busy == r.id
                        ? words.optionsChecking
                        : words.optionsCheckAgain,
                    busy == null ? () => unawaited(act(r)) : null,
                  ),
                MarketCapsule(
                  r.uncertain
                      ? words.optionsReceiptMarkNotCharged
                      : words.optionsReceiptUndo,
                  busy == null
                      ? () => unawaited(act(r, mark: r.uncertain))
                      : null,
                ),
              ],
            ),
    );
    return PhoneSettingsPage(title, [
      if (notice case final said?)
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 0, 18, 20),
          child: Semantics(
            liveRegion: true,
            child: text(said, PhoneType.row, height: 1.3),
          ),
        ),
      if (rows.any((r) => r.destination == 'openai'))
        PhoneGroup(
          [
            PhoneRow(
              words.optionsManageUsage,
              subtitle: review.isEmpty
                  ? words.optionsPlanActivityCheck
                  : words.optionsPlanActivityReview,
              disclosure: false,
              trailing: const WpGlyph(
                Icons.open_in_new,
                size: 20,
                color: muted,
              ),
              onTap: () => unawaited(
                openProvider(
                  context,
                  Uri.parse('https://chatgpt.com/settings/usage'),
                ),
              ),
            ),
            ...review.map(receipt),
          ],
          title: review.isEmpty
              ? words.optionsProcessingPlan
              : words.settingsChatgptPlanUnconfirmed,
          footer: review.isEmpty ? null : words.settingsChatgptPlanNote,
        ),
      if (rest.isNotEmpty)
        PhoneGroup(rest.map(receipt).toList(), footer: words.phoneRequestsNote)
      else if (rows.isEmpty)
        Padding(
          padding: const EdgeInsets.fromLTRB(28, 28, 28, 44),
          child: Column(
            spacing: 6,
            children: [
              text(
                words.settingsNoRecentRequests,
                20,
                weight: FontWeight.w600,
                align: TextAlign.center,
              ),
              text(
                words.phoneRequestsNote,
                15,
                color: muted,
                height: 1.35,
                align: TextAlign.center,
              ),
            ],
          ),
        ),
    ]);
  }

  @override
  Widget build(BuildContext context) {
    if (displayOf(context).couch || widget.store.api.isDisplay) {
      return const SizedBox.shrink();
    }
    final rows = receipts;
    if (rows == null) {
      return Subpage.flowing(
        (_) => title,
        (context) => notice == null
            ? const Center(child: CircularProgressIndicator.adaptive())
            : Notice(notice!, retry: reload),
      );
    }
    final review = rows.where((r) => r.review).toList();
    final rest = rows.where((r) => !r.review).toList();
    final local = rest.every((r) => r.destination == 'local');
    if (displayOf(context).mobile) return phone(rows, review, rest);
    Widget item(ModelReceipt r) => _ReceiptTile(
      r,
      comparison: r.comparison(context.words, rows),
      mixed: !local && !r.review,
      busy: busy == r.id,
      check: () => act(r),
      mark: () => act(r, mark: r.uncertain),
      key: ValueKey(r.id),
    );
    return Subpage.flowing(
      (_) => title,
      (context) => Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: ListView(
            padding: flowInsets(context, const EdgeInsets.all(16)),
            children: [
              if (notice != null)
                Semantics(liveRegion: true, child: Text(notice!)),
              if (rows.any((r) => r.destination == 'openai')) ...[
                Semantics(
                  header: true,
                  child: Text(
                    review.isEmpty
                        ? context.words.optionsProcessingPlan
                        : context.words.settingsChatgptPlanUnconfirmed,
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                ),
                ListTile(
                  title: Text(context.words.optionsManageUsage),
                  subtitle: Text(
                    review.isEmpty
                        ? context.words.optionsPlanActivityCheck
                        : context.words.optionsPlanActivityReview,
                  ),
                  trailing: const WpGlyph(Icons.open_in_new),
                  onTap: () => openProvider(
                    context,
                    Uri.parse('https://chatgpt.com/settings/usage'),
                  ),
                ),
                ...review.map(item),
                if (review.isNotEmpty)
                  Text(context.words.settingsChatgptPlanNote),
                const SizedBox(height: 20),
              ],
              if (rest.isNotEmpty || rows.isEmpty) ...[
                Semantics(
                  header: true,
                  child: Text(
                    local
                        ? context.words.optionsProcessingLocal
                        : context.words.settingsStudyRequests,
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                ),
                if (rows.isEmpty)
                  ListTile(title: Text(context.words.settingsNoRecentRequests)),
                ...rest.map(item),
                Text(context.words.settingsStudyRequestsNote),
                if (rest.any((r) => r.state == 'unknown' && r.charge == 'none'))
                  ListTile(
                    title: Text(context.words.optionsOutcomeUnknown),
                    subtitle: Text(
                      context.words.clientTheServerCouldnTConfirmTheResult,
                    ),
                  ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

class _ReceiptTile extends StatelessWidget {
  const _ReceiptTile(
    this.receipt, {
    required this.comparison,
    required this.mixed,
    required this.busy,
    required this.check,
    required this.mark,
    super.key,
  });
  final ModelReceipt receipt;
  final String? comparison;
  final bool mixed, busy;
  final VoidCallback check, mark;
  @override
  Widget build(BuildContext context) {
    final r = receipt;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            MergeSemantics(
              child: ListTile(
                contentPadding: EdgeInsets.zero,
                leading: WpGlyph(switch (r.state) {
                  'completed' => Icons.check_circle_outline,
                  'started' => Icons.history,
                  'sources' => Icons.menu_book_outlined,
                  'cancelled' || 'refused' => Icons.close,
                  'failed' => Icons.error_outline,
                  _ => Icons.help_outline,
                }),
                title: Wrap(
                  spacing: 12,
                  alignment: WrapAlignment.spaceBetween,
                  children: [
                    Text(taskName(context.words, r.task)),
                    Text(
                      r.destination == 'openai'
                          ? '${dayAndTime(context, r.planTime)} UTC'
                          : ago(context.words, r.last),
                      style: Theme.of(context).textTheme.bodySmall,
                    ),
                  ],
                ),
                subtitle: Text(
                  [
                    r.line(context.words, mixed),
                    ?comparison,
                    if (r.uncertain) context.words.optionsUncertain,
                  ].join('\n'),
                ),
              ),
            ),
            if (r.uncertain || r.resolution == 'not_charged')
              Wrap(
                spacing: 8,
                children: [
                  if (r.uncertain)
                    OutlinedButton(
                      onPressed: busy ? null : check,
                      child: Text(
                        busy
                            ? context.words.optionsChecking
                            : context.words.optionsCheckAgain,
                      ),
                    ),
                  OutlinedButton(
                    onPressed: busy ? null : mark,
                    child: Text(
                      r.uncertain
                          ? context.words.optionsReceiptMarkNotCharged
                          : context.words.optionsReceiptUndo,
                    ),
                  ),
                ],
              ),
          ],
        ),
      ),
    );
  }
}
