import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import 'common.dart';

class LendingSwitch extends StatelessWidget {
  const LendingSwitch(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminSettings,
    (context, value, page) =>
        SettingsGroup(footer: context.words.ownerLibraryLend, [
          SettingsSwitch(
            context.words.adminLendingToggle,
            (on) =>
                page.send(Operation.updateAdminSettings, body: {'lending': on}),
            on: value['lending'] != false,
            leading: const LiveTile(ServerPlace.people),
          ),
        ]),
  );
}
