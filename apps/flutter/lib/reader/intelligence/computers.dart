import 'package:flutter/material.dart';
import '../../data/computer_links.dart';
import '../../data/reading_models.dart';
import '../../kit.dart';
import '../account_controls.dart';
import '../components.dart';
import 'computers_controller.dart';
import 'computer_trial.dart';

class ComputerRow extends StatelessWidget {
  const ComputerRow(this.store, this.trials, {super.key});
  final ReadingModels store;
  final bool trials;
  @override
  Widget build(BuildContext context) {
    if (store.api.isDisplay || displayOf(context).couch) {
      return const SizedBox.shrink();
    }
    final title = trials ? 'Personal connections' : 'Try the connector';
    return ListTile(
      title: Text(title),
      subtitle: Text(
        trials
            ? 'Paired computer · One-time ChatGPT trial'
            : 'Paired computer · A private sample with no account or charges',
      ),
      trailing: const Icon(Icons.chevron_right),
      onTap: () => showPage<void>(
        context,
        Computers(title, ComputerLinks(store.api, store.reader), trials),
      ),
    );
  }
}

class Computers extends StatefulWidget {
  const Computers(this.title, this.remote, this.trials, {super.key});
  final String title;
  final ComputerLinks remote;
  final bool trials;
  @override
  State<Computers> createState() => _ComputersState();
}

class _ComputersState extends State<Computers> {
  late final controller = ComputersController(widget.remote, widget.trials)
    ..refresh();
  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final c = controller;
    return Subpage(
      widget.title,
      ListenableBuilder(
        listenable: c,
        builder: (context, _) {
          final trials = c.devices.where((d) => c.trials && d.personal);
          final demo = c.devices.where((d) => d.kind == 'demo' || d.highlight);
          final practice = demo.any((v) => v.highlight);
          return ListView(
            padding: const EdgeInsets.all(18),
            children: [
              if (c.error case final String error)
                Semantics(
                  liveRegion: true,
                  child: ListTile(title: Text(error)),
                ),
              for (final d in trials) ComputerTrial(c, d, key: ValueKey(d.id)),
              if (trials.isEmpty || demo.isNotEmpty || c.link != null)
                AccountGroup('Personal computer', [
                  ListTile(
                    title: Text(
                      practice || c.link?.kind == 'highlight-practice'
                          ? 'Notes practice sends one selected passage to the linked computer. The answer is simulated. Your note stays private.'
                          : c.trials
                          ? 'Use the connector on this computer. Only the fictional sample is available. A ChatGPT trial requires separate approval before it uses your plan.'
                          : 'This trial uses a sample passage and a simulated answer. No account, book data or charges.',
                    ),
                  ),
                  if (c.link case final LinkCode code)
                    _Pairing(c, code)
                  else if (c.trials ||
                      !practice ||
                      demo.any((d) => !d.highlight))
                    ListTile(
                      title: const Text('Link a computer'),
                      subtitle: const Text(
                        'Open the WordPerch connector on your computer.',
                      ),
                      onTap: c.busy ? null : c.start,
                      trailing: const Icon(Icons.chevron_right),
                    ),
                  for (final d in demo) _PracticeDevice(c, d),
                ]),
              if (c.sample case final Sample sample)
                AccountGroup('Explain sample', [
                  Semantics(
                    liveRegion: true,
                    child: ListTile(
                      title: Text(sampleTitle(sample.status)),
                      subtitle: Text(sample.answer ?? samplePassage),
                    ),
                  ),
                  if (sample.pending)
                    TextButton(
                      onPressed: c.busy ? null : () => c.stopSample(),
                      child: const Text('Cancel'),
                    ),
                ]),
            ],
          );
        },
      ),
    );
  }
}

class _Pairing extends StatelessWidget {
  const _Pairing(this.controller, this.code);
  final ComputersController controller;
  final LinkCode code;
  @override
  Widget build(BuildContext context) {
    final c = controller;
    final confirmation = code.confirmation;
    final instruction = switch (code.kind) {
      'chatgpt-lab' =>
        'ChatGPT plan trial. Confirm only on your own computer if both codes match.',
      'chatgpt-fixture' => 'Practice only. Confirm if both codes match.',
      'highlight-practice' =>
        'Practice with a highlight on your computer. Confirm only if both codes match.',
      _ => 'Only confirm if the codes match.',
    };
    final value =
        confirmation ??
        RegExp('.{1,4}').allMatches(code.code).map((m) => m[0]).join('  ');
    return Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          text(
            confirmation == null ? 'Enter this code' : 'Check both screens',
            18,
            bold: true,
          ),
          gap(6),
          text(
            confirmation == null
                ? 'Enter it in the connector within two minutes.'
                : instruction,
            15,
            color: muted,
          ),
          gap(14),
          Semantics(liveRegion: true, child: text(value, 26, bold: true)),
          gap(12),
          Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              if (confirmation != null)
                FilledButton(
                  onPressed: c.busy ? null : () => c.confirm(code),
                  child: const Text('Confirm'),
                ),
              TextButton(
                onPressed: c.busy ? null : () => c.cancel(code),
                child: const Text('Cancel'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _PracticeDevice extends StatelessWidget {
  const _PracticeDevice(this.controller, this.device);
  final ComputersController controller;
  final LinkedComputer device;
  @override
  Widget build(BuildContext context) {
    final d = device, c = controller;
    final name =
        '${d.highlight ? "Practice reader" : "Computer"} ${d.id.length <= 4 ? d.id : d.id.substring(d.id.length - 4)}';
    final detail = d.highlight
        ? d.closed
              ? 'Ended · Open WordPerch Notes Practice again for another sample.'
              : !d.online
              ? 'Offline · Reopen WordPerch Notes Practice on your computer.'
              : '${d.trial?.status == "pending" ? "Waiting" : "Linked"} · In Notes, choose Explain, then My computer. No account or charges.'
        : d.online
        ? 'Approve once on the linked computer.'
        : 'Offline · Keep the connector open on your computer. If you closed it, link again.';
    return Column(
      children: [
        ListTile(title: Text(name), subtitle: Text(detail)),
        if (!d.highlight && d.online && c.sample?.pending != true)
          FilledButton(
            onPressed: c.busy ? null : () => c.request(d),
            child: const Text('Try sample'),
          ),
        Disconnect(c, d, label: 'Disconnect $name'),
      ],
    );
  }
}
