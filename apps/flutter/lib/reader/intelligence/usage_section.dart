import 'package:material_ui/material_ui.dart';

import '../../data/model_usage.dart';
import '../../domain/figures.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'recent_activity.dart';
import 'usage_words.dart';

class UsageSection extends StatelessWidget {
  const UsageSection(
    this.store,
    this.usage,
    this.recent, {
    required this.reload,
    super.key,
  });
  final ModelUsage store;
  final UsageSummary? usage;
  final List<ModelReceipt> recent;
  final VoidCallback reload;

  @override
  Widget build(BuildContext context) {
    if (store.api.isDisplay || displayOf(context).couch) {
      return const SizedBox.shrink();
    }
    final u = usage, w = context.words;

    Widget window(String label, int used, int? limit) => PhoneRow(
      label,
      value: limit == null
          ? w.figures(groupedCount(used))
          : w.notesReviewProgress(used, limit),
    );
    Future<void> activity() async {
      await openPreference<void>(context, RecentActivity(store));
      if (context.mounted) reload();
    }

    final rows = <Widget>[
      if (u != null) ...[
        window(w.settingsLast_24Hours, u.day, u.daily),
        window(w.settingsLast_30Days, u.month, u.monthly),
        if (u.paid(w) != null) PhoneRow(w.phoneUsageCost, value: u.paid(w)),
      ],
      PhoneRow(w.phoneAiRequests, onTap: activity),
    ];
    return PhoneGroup(
      rows,
      title: w.settingsUsage,
      footer: u?.limitNote(w) ?? w.phoneUsageNote,
    );
  }
}
