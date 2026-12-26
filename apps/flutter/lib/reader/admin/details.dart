import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import '../settings/phone_disclosure.dart';
import '../settings/phone_rows.dart';
import 'code_commands.dart';
import 'common.dart';
import 'health.dart';
import 'update_steps.dart';

class OwnerDetails extends StatelessWidget {
  const OwnerDetails(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminOverview,
    (context, overview, _) =>
        OwnerSection(api, Operation.adminSettings, (context, value, page) {
          final w = context.words;
          final count = overview['signInCovers'] as int? ?? 0;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              PhoneGroup([
                _Copyable(w.settingsServerAddress, api.server.toString()),
                if (overview['kavitaOrigin'] case final String origin)
                  _Copyable('Kavita', origin),
              ]),
              UpdateSteps(api),
              ServerHealthGroup(overview),
              PhoneGroup(
                [
                  PhoneToggle(
                    w.adminCoversToggle,
                    value['signInCovers'] == true,
                    (on) => page.send(
                      Operation.updateAdminSettings,
                      body: {'signInCovers': on},
                    ),
                  ),
                ],
                footer: count > 0
                    ? w.adminCoversNoteCount(count)
                    : w.adminCoversNote,
              ),
              PhoneDisclosure(w.adminOwnerAccess, [
                Padding(
                  padding: const EdgeInsets.all(18),
                  child: CodeCommands(
                    api,
                    builder: (_, commands) => CodeCommandText(commands),
                  ),
                ),
              ], footer: w.adminOwnerAccessNote),
            ],
          );
        }),
  );
}

class _Copyable extends StatelessWidget {
  const _Copyable(this.label, this.value);
  final String label, value;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 12, 18, 12),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(label, PhoneType.row),
        gap(2),
        ReadableText(
          value,
          style: type(PhoneType.detail, color: Tones.of(context).secondary),
        ),
      ],
    ),
  );
}
