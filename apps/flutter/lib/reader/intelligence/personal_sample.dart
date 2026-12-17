import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/computer_links.dart';
import '../../data/personal.dart';
import '../../kit.dart';
import '../components.dart';
import 'computer_trial.dart';
import 'computers_controller.dart';
import 'device_controller.dart';
import 'device_controls.dart';
import 'sign_in.dart';

/// Only a single slot belongs to a disposable Personal preview. Retain its
/// controller across viewport changes and let DeviceControls own disposal.
class PersonalSample extends StatefulWidget {
  const PersonalSample(this.accounts, this.links, {super.key});
  final PersonalAccounts accounts;
  final ComputerLinks links;
  @override
  State<PersonalSample> createState() => _PersonalSampleState();
}

class _PersonalSampleState extends State<PersonalSample> {
  late final controller = DeviceController(
    widget.accounts,
    widget.links.reader,
    PersonalProvider.chatgpt,
    0,
  );
  @override
  Widget build(BuildContext context) => DeviceControls(
    controller,
    sample: (reply) {
      if (reply.state != 'PLAN') return _Introduction(reply, controller);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (reply.sample.startsWith('NOTES_'))
            _SampleNote(widget.links, reply.liveSample)
          else
            _SampleTrial(widget.links, reply.liveSample),
          gap(14),
          OutlinedButton(
            onPressed: () => controller.run(PersonalAction.revoke),
            child: Text(
              reply.liveSample
                  ? context.words.optionsSignOutRevoke
                  : context.words.optionsEndPractice,
            ),
          ),
        ],
      );
    },
  );
}

class _Introduction extends StatelessWidget {
  const _Introduction(this.reply, this.controller);
  final DeviceAccount reply;
  final DeviceController controller;
  String get description {
    if (reply.notice == 'CHECK_CHATGPT') {
      return 'We couldn’t confirm that access ended. In ChatGPT, open Settings → Security and login → Sign in with ChatGPT and check WordPerch.';
    }
    if (reply.ended) {
      if (reply.notice == 'FAILED') {
        return 'Couldn’t load the models. No sample was sent. Close the preview and reopen it to try again.';
      }
      if (reply.liveSample && reply.notice == 'REVOKED') {
        return 'ChatGPT confirmed revocation. You can close this window.';
      }
      return 'You can close this window. The sample and its answer will be discarded.';
    }
    if (reply.notice == 'FAILED') {
      return 'Couldn’t connect. No sample was sent.';
    }
    if (reply.notice == 'CANCELLED') {
      return 'Sign-in cancelled. No sample was sent.';
    }
    return switch (reply.sample) {
      'NOTES_PLAN' =>
        'Choose a model in Notes and review one fictional highlight. Only Allow once sends it to OpenAI using your ChatGPT plan or credits. The note stays on this computer.',
      'NOTES_PRACTICE' =>
        'Choose a model in Notes, check the highlight and save a simulated explanation. No sign-in or credits needed.',
      'PLAN' =>
        'Choose a model for one fictional passage. Only Allow once uses your ChatGPT plan or credits. No personal books or notes are included.',
      _ =>
        'Choose a sample model and review a request on this computer. No sign-in or credits needed.',
    };
  }

  @override
  Widget build(BuildContext context) {
    final live = reply.liveSample;
    final title = reply.ended
        ? (live ? 'Session ended' : 'Practice complete')
        : (live ? 'Try Explain with ChatGPT' : 'Practice an explanation');
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(header: true, child: text(title, 20, bold: true)),
          gap(16),
          Semantics(
            liveRegion: true,
            child: text(description, 15, height: 1.4),
          ),
          gap(16),
          if (reply.notice == 'CHECK_CHATGPT')
            TextButton(
              onPressed: () => openProvider(
                context,
                Uri.parse(
                  'https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites',
                ),
              ),
              child: Text(context.words.optionsHowToDisconnect),
            )
          else if (!reply.ended) ...[
            if (live) ...[
              text(
                context.words.optionsSampleEligible,
                14,
                height: 1.35,
                color: muted,
              ),
              gap(16),
            ],
            FilledButton(
              onPressed: () => controller.run(PersonalAction.connect),
              child: Text(
                live
                    ? context.words.optionsContinueChatgpt
                    : context.words.optionsStartPractice,
              ),
            ),
          ],
        ],
      ),
    );
  }
}

class _SampleTrial extends StatefulWidget {
  const _SampleTrial(this.links, this.live);
  final ComputerLinks links;
  final bool live;
  @override
  State<_SampleTrial> createState() => _SampleTrialState();
}

class _SampleTrialState extends State<_SampleTrial> {
  late final controller = ComputersController(widget.links, true);
  late final Future<void> first = controller.refresh();
  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: first,
    builder: (_, snapshot) {
      if (snapshot.connectionState != ConnectionState.done) {
        return const LinearProgressIndicator();
      }
      final kind = widget.live ? 'chatgpt-lab' : 'chatgpt-fixture';
      return ListenableBuilder(
        listenable: controller,
        builder: (_, _) {
          final devices = controller.devices.where((d) => d.kind == kind);
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (controller.error != null)
                Semantics(liveRegion: true, child: Text(controller.error!))
              else if (devices.isEmpty)
                Text(context.words.settingsSampleDisconnected),
              for (final d in devices)
                ComputerTrial(
                  controller,
                  d,
                  managed: true,
                  key: ValueKey(d.id),
                ),
            ],
          );
        },
      );
    },
  );
}

class _SampleNote extends StatefulWidget {
  const _SampleNote(this.links, this.live);
  final ComputerLinks links;
  final bool live;
  @override
  State<_SampleNote> createState() => _SampleNoteState();
}

class _SampleNoteState extends State<_SampleNote> {
  late final devices = widget.links.devices();
  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: devices,
    builder: (context, snapshot) {
      final kind = widget.live ? 'notes-chatgpt-lab' : 'notes-fixture';
      final link = snapshot.data?.where((d) => d.kind == kind).singleOrNull;
      final ready =
          link != null &&
          link.online &&
          !link.closed &&
          link.choices.isNotEmpty;
      final closed = link?.closed == true;
      final status = switch (snapshot) {
        _ when snapshot.hasError => 'Couldn’t check this connection.',
        _ when !snapshot.hasData => 'Checking your connection…',
        _ when closed =>
          'This one-time request has ended. You can close the preview or return to your notes.',
        _ when !ready =>
          'This connection isn’t available. End this session and open a new preview.',
        _ when widget.live =>
          'Choose Explain in the sample note, then ChatGPT. Review the model and passage before using your plan.',
        _ =>
          'Choose Explain in the sample note, then Practice models. The answer is simulated.',
      };
      final visit = ReaderNavigation.of(context)?.visit;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          text(
            widget.live
                ? context.words.notesUsingPlan
                : context.words.notesPracticeTitle,
            21,
            bold: true,
          ),
          gap(14),
          Semantics(liveRegion: true, child: text(status, 16, height: 1.35)),
          gap(14),
          if (visit != null && (closed || ready))
            FilledButton(
              onPressed: () {
                Navigator.of(context).popUntil((r) => r.isFirst);
                visit(const ReaderLocation(['notebook'], 'Notes'));
              },
              child: Text(
                ready
                    ? context.words.notesOpenSample
                    : context.words.notesBackToNotes,
              ),
            ),
        ],
      );
    },
  );
}
