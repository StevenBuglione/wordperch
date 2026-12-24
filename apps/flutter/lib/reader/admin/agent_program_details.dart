import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'agent_downloads.dart';
import 'agent_program.dart';
import 'agent_program_row.dart';
import 'common.dart';

enum ProgramChoice { goBack, turnOff }

class ProgramDetails extends StatelessWidget {
  const ProgramDetails(this.program, this.schedule, {super.key});
  final AgentProgram program;
  final String? schedule;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final recipe = program.recipe;
    final previous = program.previous;
    final terms = recipe?['terms'] as String?;
    final checked = dateAt(context, program.check?['at'] as int?);
    final notes = [
      if (recipe != null)
        switch (recipe['origin']) {
          'bundled' => w.adminAgentBundled,
          'wordperch' => w.adminAgentSigned,
          'owner' => w.adminAgentOwnKey,
          _ => w.adminAgentFromPlugin,
        },
      if (recipe != null && recipe['reviewed'] != true)
        w.adminAgentNotReviewed(program.vendor),
      recipe?['problem'] as String?,
    ].nonNulls;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(program.name, 23, bold: true, phone: PhoneText.heading),
        ),
        gap(4),
        text(program.use(w), PhoneType.heading, color: muted),
        gap(12),
        ProgramStatus(program),
        gap(18),
        PhoneGroup(
          [
            if (program.installed case final version?
                when version != program.newest)
              PhoneRow(w.adminProgramInstalled, value: version),
            if (program.newest case final version?)
              PhoneRow(w.adminProgramNewest, value: version),
            if (program.installed != null || program.approved)
              PhoneRow(
                w.adminUpdates,
                value: !program.approved
                    ? w.adminProgramOff
                    : schedule == 'manual'
                    ? w.adminUpdatesManual
                    : w.adminUpdatesDaily,
              ),
            if (checked != null &&
                (program.installed != null || program.approved))
              PhoneRow(w.adminProgramChecked, value: checked),
          ],
          elevated: true,
          footer: notes.join('. '),
        ),
        PhoneGroup([
          if (terms != null)
            PhoneRow(
              w.adminAgentReadTerms,
              tint: Tones.of(context).accent,
              disclosure: false,
              onTap: () => openTerms(context, terms),
            ),
          if (previous != null && previous['verified'] == true)
            PhoneRow(
              w.adminProgramBack(previous['version'] as String? ?? ''),
              tint: Tones.of(context).accent,
              disclosure: false,
              onTap: () => Navigator.pop(context, ProgramChoice.goBack),
            ),
          if (program.approved && program.installed != null)
            PhoneRow(
              w.adminProgramTurnOff,
              tint: ProgramTones(context).bad,
              disclosure: false,
              onTap: () => Navigator.pop(context, ProgramChoice.turnOff),
            ),
        ], elevated: true),
      ],
    );
  }
}
