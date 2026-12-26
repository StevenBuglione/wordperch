import 'package:material_ui/material_ui.dart';

import '../../data/helpers.dart' show AdminHelpers;
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import 'common.dart';

class OwnerHelpers extends StatelessWidget {
  const OwnerHelpers(this.api, {super.key});
  final Api api;

  String _time(BuildContext context, int ms) {
    final w = context.words;
    final seconds = (ms / 1000).round();
    if (seconds < 1) return w.helpersUnderSecond;
    if (seconds < 120) return w.helpersSeconds(seconds, seconds);
    final minutes = (seconds / 60).round();
    return w.helpersMinutes(minutes, minutes);
  }

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminHelpers,
    (context, value, page) {
      final w = context.words;
      final found = AdminHelpers.fromJson(value);
      String shown(int count) =>
          MaterialLocalizations.of(context).formatDecimal(count);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SettingsGroup(footer: w.helpersAdminNote, [
            SettingsSwitch(
              w.helpersAdminOn,
              (on) => page.send(Operation.turnHelpers, body: {'on': on}),
              on: found.on,
              leading: const LiveTile(ServerPlace.helpers),
            ),
          ]),
          SettingsGroup(
            title: w.helpersAdminCost,
            footer: w.helpersAdminPrivate,
            indent: ListMeasure.start,
            [
              SettingsLine(w.helpersAdminCount, value: shown(found.helpers)),
              SettingsLine(
                w.helpersAdminReaders,
                value: shown(found.readersWithHelpers),
              ),
              SettingsLine(w.helpersAdminRuns, value: shown(found.runs)),
              SettingsLine(
                w.helpersAdminTime,
                value: _time(context, found.tookMs),
              ),
            ],
          ),
          if (found.on && found.readers.isNotEmpty)
            SettingsGroup(title: w.helpersAdminWho, indent: ListMeasure.start, [
              for (final reader in found.readers)
                SettingsSwitch(
                  reader.name_,
                  (on) => page.send(
                    Operation.turnHelpers,
                    body: {'reader': reader.id, 'on': on},
                  ),
                  on: reader.on,
                ),
            ]),
        ],
      );
    },
  );
}
