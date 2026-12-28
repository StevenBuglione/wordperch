import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reader_automations.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'activity.dart';
import 'destinations.dart';

class Automations extends StatelessWidget {
  const Automations(this.store, {super.key});
  final ReaderAutomations store;
  @override
  Widget build(BuildContext context) => AccountPanel(
    context.words.settingsAutomations,
    store.load,
    (c, snapshot, change) => SingleChildScrollView(
      padding: flowInsets(c, const EdgeInsets.all(18)),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Destinations(store, snapshot, change),
          if (snapshot.entries.isEmpty)
            AccountGroup(context.words.settingsYourAutomations, [
              PhoneRow(context.words.settingsNoneYet),
            ]),
          _Sends(store, snapshot, change),
        ],
      ),
    ),
  );
}

class _Sends extends StatefulWidget {
  const _Sends(this.store, this.snapshot, this.change);
  final ReaderAutomations store;
  final AutomationSummary snapshot;
  final ChangeAutomation change;
  @override
  State<_Sends> createState() => _SendsState();
}

class _SendsState extends State<_Sends> {
  String? open;
  Future<List<Json>>? recent;
  void toggle(String id) => setState(() {
    open = open == id ? null : id;
    recent = open == null ? null : widget.store.recent(id);
  });
  Future<void> test(String id) => widget.change(() async {
    final result = await widget.store.test(id);
    final detail = result['detail'] as String?;
    if (mounted) {
      toast(
        context,
        result['state'] == 'delivered'
            ? context.words.settingsTestWorked(detail ?? '').trim()
            : detail ?? context.words.settingsTestFailed,
      );
    }
    return widget.snapshot;
  });
  Future<void> remove(String id, String label) async {
    if (await confirmChange(
          context,
          (w) => w.settingsDeleteNamedTitle(label),
          (w) => w.settingsDeleteAutomationBody,
          (w) => w.settingsDelete,
        ) &&
        mounted) {
      await widget.change(() => widget.store.remove(id));
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final entry in widget.snapshot.entries)
        group(entry, entry['id'] as String, entry['label'] as String),
    ],
  );
  Widget group(Json entry, String id, String label) {
    final last = entry['last'] as Json?;
    return AccountGroup(label, [
      PhoneRow(
        deliverySummary(context.words, entry),
        subtitle: last?['detail'] as String?,
      ),
      PhoneToggle(
        context.words.settingsPaused,
        entry['paused'] == true,
        (v) => widget.change(() => widget.store.pause(id, v)),
        subtitle: context.words.clientWhilePausedNothingIsSentNewEvents,
      ),
      SettingsItem(
        context.words.settingsSendTest,
        detail:
            context.words.clientCheckTheDestinationWithoutSendingYourReading,
        action: SettingAction.perform,
        onTap: () => test(id),
      ),
      if (last?['state'] == 'failed')
        SettingsItem(
          context.words.settingsRetryFailed,
          action: SettingAction.perform,
          onTap: () => widget.change(() => widget.store.retry(id)),
        ),
      PhoneRow(
        context.words.settingsRecentSends,
        disclosure: false,
        trailing: WpGlyph(id == open ? Icons.expand_less : Icons.expand_more),
        onTap: () => toggle(id),
      ),
      if (id == open)
        Pending(
          recent!,
          (rows) => Column(
            children: [
              if (rows.isEmpty) PhoneRow(context.words.settingsNothingSent),
              for (final send in rows)
                PhoneRow(
                  eventLabel(context.words, send['kind'] as String),
                  subtitle: [
                    switch (send['state']) {
                      'delivered' => context.words.settingsSendSent,
                      'skipped' => context.words.settingsSendSkipped,
                      'pending' => context.words.settingsWaiting,
                      _ => context.words.settingsSendStopped,
                    },
                    ago(context.words, send['happenedAt'] as int),
                    if (send['detail'] != null) send['detail'],
                  ].join(' · '),
                ),
            ],
          ),
          retry: () => setState(() => recent = widget.store.recent(id)),
        ),
      SettingsItem(
        context.words.settingsDeleteAutomation,
        action: SettingAction.destructive,
        onTap: () => remove(id, label),
      ),
    ]);
  }
}
