import 'package:material_ui/material_ui.dart';

import '../../data/model_usage.dart';
import '../../domain/figures.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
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
    final unknown = recent.where((r) => r.state == 'unknown').length;
    final review = recent.any((r) => r.review);
    final description = review
        ? w.settingsUsagePlanUnknown
        : u?.limitNote(w) ??
              (u?.daily != null || u?.monthly != null
                  ? w.settingsUsageLimited
                  : recent.any((r) => r.destination == 'openai')
                  ? w.aiUsagePlan(
                      displayOf(context).mobile
                          ? w.phoneAiRequests
                          : w.settingsRecentActivity,
                    )
                  : w.settingsUsageNote);
    final phone = displayOf(context).mobile;
    Widget window(String label, int used, int? limit) => phone
        ? PhoneRow(
            label,
            value: limit == null
                ? w.figures(groupedCount(used))
                : w.notesReviewProgress(used, limit),
          )
        : ListTile(
            title: Text(label),
            trailing: Text(
              limit == null
                  ? w.figures(groupedCount(used))
                  : w.notesReviewProgress(used, limit),
            ),
            subtitle: limit != null && limit > 0
                ? LinearProgressIndicator(value: (used / limit).clamp(0, 1))
                : null,
          );
    Future<void> activity() async {
      await openPreference<void>(context, RecentActivity(store));
      if (context.mounted) reload();
    }

    final rows = <Widget>[
      if (u != null) ...[
        window(w.settingsLast_24Hours, u.day, u.daily),
        window(w.settingsLast_30Days, u.month, u.monthly),
        if (phone && u.paid(w) != null)
          PhoneRow(w.phoneUsageCost, value: u.paid(w)),
        if (!phone && u.costs.isNotEmpty)
          SettingsItem(
            w.aiUsageReported(u.reported(w)),
            detail: w.settingsReportedCostNote,
          ),
        if (!phone && u.unpriced > 0)
          SettingsItem(
            w.aiUsageUnknown(u.unpriced),
            detail: w.settingsCostUnknownNote,
          ),
      ],
      if (phone)
        PhoneRow(w.phoneAiRequests, onTap: activity)
      else
        ListTile(
          title: Text(w.settingsRecentActivity),
          subtitle: Text(description),
          trailing: const WpGlyph(Icons.chevron_right),
          onTap: activity,
        ),
      if (!phone && (review || unknown > 0))
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
          child: Text(
            review ? w.settingsReviewUsage : w.settingsToCheck(unknown),
          ),
        ),
    ];
    if (phone) {
      return PhoneGroup(
        rows,
        title: w.settingsUsage,
        footer: u?.limitNote(w) ?? w.phoneUsageNote,
      );
    }
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            header: true,
            child: ListTile(title: Text(w.settingsUsage)),
          ),
          ...rows,
        ],
      ),
    );
  }
}
