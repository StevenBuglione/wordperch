import 'package:material_ui/material_ui.dart';

import '../data/reader_automations.dart';
import '../data/reader_grants.dart';
import '../domain/settings_map.dart';
import 'connections/automations.dart';
import 'connections/grants.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'settings/heading.dart';
import 'settings/phone_rows.dart';

class AccountAdvanced extends StatelessWidget {
  const AccountAdvanced(this.session, {super.key});
  final LibrarySession session;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PhoneSettingsPage(w.phoneAdvanced, [
      PhoneGroup([
        PhoneRow(
          w.settingsAutomations,
          key: const ValueKey(PhoneSetting.automations),
          onTap: () => openPreference<void>(
            context,
            Automations(ReaderAutomations(session.api)),
          ),
        ),
        PhoneRow(
          w.settingsYourScripts,
          key: const ValueKey(PhoneSetting.scripts),
          onTap: () => openPreference<void>(
            context,
            GrantPage(
              session.api,
              ReaderGrant.script,
              agents: session.reader.canAsk,
            ),
          ),
        ),
      ], footer: w.phoneAdvancedNote),
    ]);
  }
}
