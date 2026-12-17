import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/computer_links.dart';
import '../../kit.dart';
import '../account_controls.dart';
import '../components.dart';
import 'computers_controller.dart';
import 'sign_in.dart';

String sampleTitle(String status) => switch (status) {
  'completed' => 'Explanation',
  'pending' => 'Approve on your computer',
  'claimed' => 'Preparing your explanation…',
  'declined' => 'Declined on your computer',
  'cancelled' => 'Request cancelled',
  'changed' => 'Account or model changed',
  'limit' => 'Plan limit reached',
  'failed' => 'No verified response',
  'offline' => 'Computer offline',
  _ => 'Trial expired',
};

class ComputerTrial extends StatefulWidget {
  const ComputerTrial(
    this.controller,
    this.device, {
    this.managed = false,
    super.key,
  });
  final bool managed;
  final ComputersController controller;
  final LinkedComputer device;
  @override
  State<ComputerTrial> createState() => _ComputerTrialState();
}

class _ComputerTrialState extends State<ComputerTrial> {
  Choice? selected;
  Future<void> choose(Choice choice) async {
    final result = await showPanel<Choice>(
      context,
      Builder(
        builder: (c) => Column(
          children: [
            text(context.words.optionsChooseModel, 20, bold: true),
            for (final item in widget.device.choices)
              ListTile(
                title: Text(item.label),
                selected: choice == item,
                trailing: choice == item ? const WpGlyph(Icons.check) : null,
                onTap: () => Navigator.pop(c, item),
              ),
          ],
        ),
      ),
    );
    if (mounted && result != null) setState(() => selected = result);
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.controller, d = widget.device;
    final trial = d.trial, offer = d.offer;
    final model = d.choices.contains(selected)
        ? selected
        : d.choices.firstOrNull;
    return AccountGroup(
      d.simulation
          ? context.words.settingsTrialPractice
          : context.words.settingsTrialChatgpt,
      [
        if (trial == null && model != null)
          Semantics(
            container: true,
            child: ListTile(
              title: Text(context.words.settingsModel),
              subtitle: Text(model.label),
              trailing: const WpGlyph(Icons.chevron_right),
              onTap: c.busy ? null : () => choose(model),
            ),
          ),
        if (trial == null && model == null)
          ListTile(
            title: Text(
              d.closed
                  ? context.words.settingsTrialEnded
                  : context.words.settingsWaitingComputer,
            ),
            subtitle: Text(
              d.closed
                  ? context.words.settingsTrialEndedNote
                  : context.words.settingsWaitingComputerNote,
            ),
          )
        else
          Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _TrialText(d, widget.managed),
                gap(14),
                if (offer != null && trial == null && model != null) ...[
                  FilledButton(
                    onPressed: c.busy ? null : () => c.review(d, offer, model),
                    child: Text('Review ${offer.target} request'),
                  ),
                  TextButton(
                    onPressed: c.busy ? null : () => c.review(d, offer, null),
                    child: Text(context.words.settingsDecline),
                  ),
                ] else if (trial == null && model != null)
                  FilledButton(
                    onPressed: c.busy ? null : () => c.request(d, model: model),
                    child: Text(
                      widget.managed
                          ? context.words.settingsReviewRequest
                          : context.words.settingsRequestExplanation,
                    ),
                  )
                else if (trial?.pending == true)
                  OutlinedButton(
                    onPressed: c.busy ? null : () => c.stopSample(d),
                    child: Text(context.words.optionsCompanionCancel),
                  ),
              ],
            ),
          ),
        if (!d.simulation)
          ListTile(
            title: Text(context.words.optionsManageUsage),
            trailing: const WpGlyph(Icons.open_in_new),
            onTap: () => openProvider(
              context,
              Uri.parse('https://chatgpt.com/settings/usage'),
            ),
          ),
        if (!widget.managed) Disconnect(c, d),
      ],
    );
  }
}

class _TrialText extends StatelessWidget {
  const _TrialText(this.device, this.managed);
  final bool managed;
  final LinkedComputer device;

  String get caption {
    final status = device.trial?.status;
    if (device.offer != null && status == null) {
      return 'Check the code on the other screen. Only that screen will receive this free sample.';
    }
    if (device.offer != null && status == 'completed') {
      return 'Sent to the requesting screen.';
    }
    if (status == null) {
      if (managed && !device.simulation) {
        return 'Review this sample before sending it to OpenAI. Uses your ChatGPT plan or credits.';
      }
      return device.simulation
          ? 'Your computer will simulate the request. No book or note is included.'
          : 'Only this fictional passage goes to OpenAI after you approve on your computer. Uses your ChatGPT plan or credits. The answer returns here through this server.';
    }
    if (status == 'pending') {
      return 'Check the model and passage on your computer. This request expires in 90 seconds.';
    }
    if (status == 'declined') return 'Nothing was sent to a model.';
    if (device.simulation) {
      return switch (status) {
        'cancelled' => 'No sample was shared.',
        'offline' => 'The connection ended. No sample was shared.',
        _ => 'Simulated on your computer',
      };
    }
    return switch (status) {
      'completed' =>
        'Using ChatGPT plan • Check the answer against the passage.',
      'claimed' => 'Using ChatGPT plan • Cancelling may still use allowance.',
      _ => 'No automatic retry. A sent request may have used plan allowance.',
    };
  }

  @override
  Widget build(BuildContext context) {
    final trial = device.trial, offer = device.offer;
    final title = trial == null
        ? offer == null
              ? 'Explain a passage'
              : 'Request from ${offer.target}'
        : trial.status == 'completed' &&
              device.simulation &&
              trial.answer == null
        ? 'Practice finished'
        : managed && trial.status == 'pending'
        ? 'Review in WordPerch Personal'
        : sampleTitle(trial.status);
    return Semantics(
      liveRegion: true,
      container: true,
      child: AnimatedSize(
        alignment: Alignment.topLeft,
        duration: MediaQuery.disableAnimationsOf(context)
            ? Duration.zero
            : const Duration(milliseconds: 200),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            text(title, 17, bold: true),
            if (offer != null && (trial == null || trial.pending)) ...[
              gap(14),
              text(
                'Match ${offer.target} ${offer.code}',
                23,
                bold: true,
                color: gold,
              ),
            ],
            gap(14),
            text(
              '“$samplePassage”',
              trial?.answer == null ? 23 : 17,
              book: true,
              height: 1.3,
            ),
            if (trial?.answer case final String answer) ...[
              gap(14),
              text(answer, 21, book: true, height: 1.32),
            ],
            gap(14),
            text(caption, 15, color: muted, height: 1.35),
          ],
        ),
      ),
    );
  }
}

class Disconnect extends StatelessWidget {
  const Disconnect(
    this.controller,
    this.device, {
    this.label = 'Disconnect',
    super.key,
  });
  final ComputersController controller;
  final LinkedComputer device;
  final String label;
  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    child: ListTile(
      title: Text(label),
      onTap: controller.busy
          ? null
          : () async {
              final note = device.personal
                  ? 'Removes this link and the trial result.${device.simulation ? "" : " A sent request can still use plan allowance."}'
                  : 'Pending requests will stop.';
              if (await confirmChange(
                    context,
                    context.words.settingsDisconnectComputerTitle,
                    note,
                    context.words.settingsDisconnect,
                  ) &&
                  context.mounted) {
                final current = controller.devices
                    .where((d) => d.id == device.id && d.kind == device.kind)
                    .firstOrNull;
                if (current != null) await controller.disconnect(current);
              }
            },
    ),
  );
}
