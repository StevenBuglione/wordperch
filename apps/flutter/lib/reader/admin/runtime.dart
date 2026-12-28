import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../i18n/moments.dart';
import '../settings/phone_rows.dart';
import 'agent_downloads.dart';
import 'agent_program.dart';
import 'agent_programs.dart';
import 'card.dart';
import 'common.dart';
import 'runtime_words.dart';

class ContainerStatus extends StatelessWidget {
  const ContainerStatus(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminAgentRuntime,
    (c, data, page) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (api.powers.install && !displayOf(c).mobile)
          AgentPrograms(data, page),
        SandboxActivity(data, page),
      ],
    ),
    poll: const Duration(seconds: 1),
    pollWhile: installingAny,
    idle: const Duration(seconds: 20),
  );
}

class SandboxActivity extends StatefulWidget {
  const SandboxActivity(this.data, this.page, {super.key});
  final Json data;
  final OwnerSectionState page;

  @override
  State<SandboxActivity> createState() => _SandboxActivityState();
}

class _SandboxActivityState extends State<SandboxActivity> {
  bool shown = false;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    void toggle() => setState(() => shown = !shown);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          expanded: shown,
          child: PhoneGroup([
            PhoneRow(
              w.adminProgramActivity,
              disclosure: false,
              onTap: toggle,
              trailing: WpGlyph(
                shown ? Icons.keyboard_arrow_up : Icons.keyboard_arrow_down,
                size: 22,
                color: Tones.of(context).secondary,
              ),
            ),
          ]),
        ),
        if (shown) _SandboxDetails(widget.data, widget.page),
      ],
    );
  }
}

class _SandboxDetails extends StatelessWidget {
  const _SandboxDetails(this.data, this.page);
  final Json data;
  final OwnerSectionState page;

  String imageLabel(ReaderStrings w, Json image) {
    final hash = (image['digest'] as String).replaceFirst('sha256:', '');
    return [
      image['version'],
      image['revision'],
      'sha256:${hash.substring(0, hash.length.clamp(0, 12))}',
      image['verified'] == true
          ? w.adminImageVerified
          : w.adminImageNotVerified,
    ].nonNulls.join(' · ');
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final engine = data['engine'] as Json?;
    final all = items(data, 'harnesses');
    final recipes = data['recipes'] as Json?;
    final runs = [
      for (final h in all)
        for (final j in items(h, 'runs')) {...j, 'program': h['label']},
    ]..sort((a, b) => (b['startedAt'] as int).compareTo(a['startedAt'] as int));
    final refusals =
        [
          for (final p in items(data, 'egress'))
            for (final attempt in items(p, 'refusals'))
              {...attempt, 'program': p['label']},
        ]..sort(
          (a, b) =>
              (b['at'] as String? ?? '').compareTo(a['at'] as String? ?? ''),
        );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (engine != null)
          panel([
            Text(
              [
                engine['kind'],
                engine['version'],
                if (engine['rootless'] == true) w.adminSandboxRootless,
                if (engine['virtualMachine'] == true) w.adminSandboxMachine,
              ].join(' · '),
            ),
            for (final h in all)
              for (final image in [h['image'], h['previous']])
                if (image case final Json image)
                  ReadableText('${h['label']} · ${imageLabel(w, image)}'),
          ]),
        if (recipes != null && page.api.powers.browse)
          AgentRegistry(recipes['registry'] as Json?, page),
        if (runs.isNotEmpty) section(w.adminColumnRecentRuns),
        for (final run in runs.take(6))
          panel([
            CardHeading('${run['program']} · ${runKind(w, run['kind'])}', [
              [
                dateAt(context, run['startedAt'] as int?),
                runOutcome(w, run['outcome']),
                run['reason'],
                if (run['seconds'] case final int seconds)
                  w.aiElapsedSeconds(seconds),
              ].nonNulls.join(' · '),
            ]),
          ]),
        for (final proxy in items(data, 'egress'))
          panel([
            text(
              '${proxy['label']} · ${filterState(w, proxy['state'])}',
              17,
              bold: true,
            ),
            Text(
              proxy['openWeb'] == true
                  ? w.clientOpenWeb
                  : listText(proxy['hosts']),
            ),
            Text(
              w.adminProxyCounts(
                proxy['admitted'],
                proxy['refused'],
                proxy['restarts'],
              ),
            ),
            if (proxy['problem'] case final String problem) Text(problem),
          ]),
        if (refusals.isNotEmpty) section(w.clientRecentRefusals),
        for (final refusal in refusals.take(6))
          Text(
            [
              refusal['program'],
              if (DateTime.tryParse('${refusal['at']}') case final at?)
                dayAndTime(context, at.toLocal()),
              refusal['method'],
              (refusal['host'] as String? ?? w.adminUnknownSite) +
                  (refusal['port'] == null || refusal['port'] == '443'
                      ? ''
                      : ':${refusal['port']}'),
              filterReason(w, refusal['reason']),
            ].nonNulls.join(' · '),
          ),
      ],
    );
  }
}
