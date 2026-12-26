import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import 'common.dart';

class LendingSwitch extends StatelessWidget {
  const LendingSwitch(this.api, {super.key});
  final Api api;

  static const _tile = LiveTile(ServerPlace.people);

  Widget _group(BuildContext context, Widget row) =>
      SettingsGroup(footer: context.words.ownerLibraryLend, [row]);

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminSettings,
    waiting: _group(
      context,
      SettingsLine(context.words.adminLendingToggle, leading: _tile),
    ),
    (context, value, page) => _group(
      context,
      SettingsSwitch(
        context.words.adminLendingToggle,
        (on) => page.send(Operation.updateAdminSettings, body: {'lending': on}),
        on: value['lending'] != false,
        leading: _tile,
      ),
    ),
  );
}
