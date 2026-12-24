import 'package:material_ui/material_ui.dart';

import '../../data/model_usage.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'recent_activity.dart';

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
    final u = usage;
    final unknown = recent.where((r) => r.state == 'unknown').length;
    final review = recent.any((r) => r.review);
    final description = review
        ? 'An unconfirmed request may have used your plan. Check usage before trying again.'
        : u?.limitNote ??
              (u?.daily != null || u?.monthly != null
                  ? 'Your server owner sets these limits. A request counts once it’s sent to a model.'
                  : recent.any((r) => r.destination == 'openai')
                  ? 'Check ${displayOf(context).mobile ? context.words.phoneAiRequests : context.words.settingsRecentActivity} for requests made with your ChatGPT plan.'
                  : 'Requests sent to a model. Questions, passages and answers aren’t kept here.');
    final phone = displayOf(context).mobile;
    Widget window(String label, int used, int? limit) => phone
        ? PhoneRow(
            label,
            value: limit == null ? groupedCount(used) : '$used of $limit',
          )
        : ListTile(
            title: Text(label),
            trailing: Text(
              limit == null ? groupedCount(used) : '$used of $limit',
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
        window('Last 24 hours', u.day, u.daily),
        window('Last 30 days', u.month, u.monthly),
        if (phone && u.paid != null)
          PhoneRow(context.words.phoneUsageCost, value: u.paid),
        if (!phone && u.costs.isNotEmpty)
          SettingsItem(
            'Reported cost · ${u.reported}',
            detail: context.words.settingsReportedCostNote,
          ),
        if (!phone && u.unpriced > 0)
          SettingsItem(
            'Cost unknown · ${u.unpriced}',
            detail: context.words.settingsCostUnknownNote,
          ),
      ],
      if (phone)
        PhoneRow(context.words.phoneAiRequests, onTap: activity)
      else
        ListTile(
          title: Text(context.words.settingsRecentActivity),
          subtitle: Text(description),
          trailing: const WpGlyph(Icons.chevron_right),
          onTap: activity,
        ),
      if (!phone && (review || unknown > 0))
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
          child: Text(
            review ? context.words.settingsReviewUsage : '$unknown to check',
          ),
        ),
    ];
    if (phone) {
      return PhoneGroup(
        rows,
        title: context.words.settingsUsage,
        footer: u?.limitNote ?? context.words.phoneUsageNote,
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
            child: ListTile(title: Text(context.words.settingsUsage)),
          ),
          ...rows,
        ],
      ),
    );
  }
}
