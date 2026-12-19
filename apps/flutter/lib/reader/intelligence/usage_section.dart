import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

import 'package:flutter/material.dart';

import '../../data/model_usage.dart';
import '../components.dart';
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
                  ? 'Check Recent activity for requests made with your ChatGPT plan.'
                  : 'Requests sent to a model. Questions, passages and answers aren’t kept here.');
    Widget window(String label, int used, int? limit) => ListTile(
      title: Text(label),
      trailing: Text(limit == null ? groupedCount(used) : '$used of $limit'),
      subtitle: limit != null && limit > 0
          ? LinearProgressIndicator(value: (used / limit).clamp(0, 1))
          : null,
    );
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
          if (u != null) ...[
            window('Last 24 hours', u.day, u.daily),
            window('Last 30 days', u.month, u.monthly),
            if (u.costs.isNotEmpty)
              ListTile(
                title: Text('Reported cost · ${u.reported}'),
                subtitle: Text(context.words.settingsReportedCostNote),
              ),
            if (u.unpriced > 0)
              ListTile(
                title: Text('Cost unknown · ${u.unpriced}'),
                subtitle: Text(context.words.settingsCostUnknownNote),
              ),
          ],
          ListTile(
            title: Text(context.words.settingsRecentActivity),
            subtitle: Text(description),
            trailing: const WpGlyph(Icons.chevron_right),
            onTap: () async {
              await showPage<void>(context, RecentActivity(store));
              if (context.mounted) reload();
            },
          ),
          if (review || unknown > 0)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16),
              child: Text(
                review
                    ? context.words.settingsReviewUsage
                    : '$unknown to check',
              ),
            ),
        ],
      ),
    );
  }
}
