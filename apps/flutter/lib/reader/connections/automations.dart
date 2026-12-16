import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/reader_automations.dart';
import '../account_controls.dart';
import '../components.dart';
import 'activity.dart';
import 'destinations.dart';

class Automations extends StatelessWidget {
  const Automations(this.store, {super.key});
  final ReaderAutomations store;
  @override
  Widget build(BuildContext context) => AccountPanel(
    'Automations',
    store.load,
    (c, snapshot, change) => SingleChildScrollView(
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Destinations(store, snapshot, change),
          if (snapshot.entries.isEmpty)
            const AccountGroup('Your automations', [
              ListTile(title: Text('None yet')),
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
            ? 'It worked. ${detail ?? ''}'.trim()
            : detail ?? 'Test failed.',
      );
    }
    return widget.snapshot;
  });
  Future<void> remove(String id, String label) async {
    if (await confirmChange(
          context,
          'Delete $label?',
          'Nothing more is sent, and what was waiting is dropped. What was already sent stays where it went.',
          'Delete',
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
      ListTile(
        title: Text(deliverySummary(entry)),
        subtitle: last?['detail'] == null
            ? null
            : Text(last!['detail'] as String),
      ),
      SwitchListTile.adaptive(
        title: const Text('Paused'),
        subtitle: const Text(
          'While paused, nothing is sent. New events are sent in order when you resume.',
        ),
        value: entry['paused'] == true,
        onChanged: (v) => widget.change(() => widget.store.pause(id, v)),
      ),
      ListTile(
        title: const Text('Send a test'),
        subtitle: const Text(
          'Check the destination without sending your reading.',
        ),
        onTap: () => test(id),
      ),
      if (last?['state'] == 'failed')
        ListTile(
          title: const Text('Try failed sends again'),
          onTap: () => widget.change(() => widget.store.retry(id)),
        ),
      ListTile(
        title: const Text('Recent sends'),
        trailing: Icon(id == open ? Icons.expand_less : Icons.expand_more),
        onTap: () => toggle(id),
      ),
      if (id == open)
        Pending(
          recent!,
          (rows) => Column(
            children: [
              if (rows.isEmpty) const ListTile(title: Text('Nothing sent yet')),
              for (final send in rows)
                ListTile(
                  title: Text(eventLabel(send['kind'] as String)),
                  subtitle: Text(
                    [
                      switch (send['state']) {
                        'delivered' => 'Sent',
                        'skipped' => 'Skipped',
                        'pending' => 'Waiting',
                        _ => 'Stopped',
                      },
                      ago(send['happenedAt'] as int),
                      if (send['detail'] != null) send['detail'],
                    ].join(' · '),
                  ),
                ),
            ],
          ),
          retry: () => setState(() => recent = widget.store.recent(id)),
        ),
      ListTile(
        title: const Text('Delete automation'),
        trailing: const Icon(Icons.delete_outline),
        onTap: () => remove(id, label),
      ),
    ]);
  }
}
