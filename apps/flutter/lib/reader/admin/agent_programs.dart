import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'agent_program.dart';
import 'agent_program_details.dart';
import 'agent_program_row.dart';
import 'common.dart';
import 'provider_review.dart';

class AgentPrograms extends StatefulWidget {
  const AgentPrograms(this.data, this.page, {super.key});
  final Json data;
  final OwnerSectionState page;

  @override
  State<AgentPrograms> createState() => _AgentProgramsState();
}

class _AgentProgramsState extends State<AgentPrograms> {
  final intents = <String, ProgramIntent>{};
  final followed = <String>{};

  Future<void> send(
    AgentProgram program,
    ProgramIntent? intent,
    Operation operation, {
    Json? body,
  }) async {
    if (intents.containsKey(program.id)) return;
    setState(() {
      if (intent != null) intents[program.id] = intent;
      followed.add(program.id);
    });
    try {
      final reply = await widget.page.api.call(
        operation,
        path: {'program': program.id},
        body: body,
        allow: const {422},
      );
      if (reply.status == 422 && mounted) {
        toast(context, reply.object['message'] as String? ?? '');
      }
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
    await widget.page.reload();
    if (mounted) setState(() => intents.remove(program.id));
  }

  Future<void> approve(AgentProgram program, bool approved) => send(
    program,
    approved
        ? ProgramIntent.start
        : program.stage.busy
        ? ProgramIntent.stop
        : null,
    Operation.adminApproveAgentDownload,
    body: {
      'approved': approved,
      'terms': approved ? program.recipe!['terms'] : '',
    },
  );

  Future<void> start(AgentProgram program) async {
    if (program.approved || program.recipe == null) {
      return send(
        program,
        ProgramIntent.start,
        Operation.adminUpdateAgentImage,
      );
    }
    final w = context.words;
    final recipe = program.recipe!;
    final sure = await reviewProvider(
      context,
      (w) => w.adminAgentAllowTitle(program.name),
      [
        w.adminAgentAllowTerms(program.vendor, recipe['terms'] as String),
        if (recipe['reviewed'] != true) w.adminAgentNotReviewed(program.vendor),
        w.adminAgentAllowSources(listText(recipe['sources'])),
        w.adminProgramKeeps,
      ],
      (w) => w.adminAgentAllowConfirm,
    );
    if (sure && mounted) await approve(program, true);
  }

  Future<void> open(AgentProgram program) async {
    final chosen = await showPanel<ProgramChoice>(
      context,
      ProgramDetails(program, widget.data['updates'] as String?),
    );
    if (!mounted) return;
    switch (chosen) {
      case null:
        return;
      case ProgramChoice.goBack:
        await widget.page.send(
          Operation.adminRollBackAgentImage,
          path: {'program': program.id},
        );
      case ProgramChoice.turnOff:
        if (await confirm(
              context,
              (w) => w.adminProgramTurnOffTitle(program.name),
              (w) => w.adminProgramTurnOffHelp,
              (w) => w.adminProgramTurnOff,
              destructive: true,
            ) &&
            mounted) {
          await approve(program, false);
        }
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final programs = agentPrograms(widget.data, intents);
    if (programs.isEmpty) return const SizedBox.shrink();
    for (final program in programs) {
      if (program.stage.busy) followed.add(program.id);
    }
    final problems = [
      widget.data['unavailable'] as String?,
      widget.data['warning'] as String?,
    ].nonNulls.join('\n\n');
    final rows = [
      for (final program in programs)
        ProgramRow(
          key: ValueKey(program.id),
          program,
          live: followed.contains(program.id),
          open: () => unawaited(open(program)),
          start: () => unawaited(start(program)),
          stop: () => unawaited(approve(program, false)),
        ),
    ];
    final phone = displayOf(context).readerChrome;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (!phone) section(w.adminPrograms, w.adminProgramsHelp),
        if (problems.isNotEmpty) panel([Text(problems)]),
        PhoneGroup(
          rows,
          title: phone ? w.adminPrograms : null,
          footer: phone ? w.adminProgramsHelp : null,
          indent: 62,
        ),
      ],
    );
  }
}
