import 'package:material_ui/material_ui.dart';

import '../../domain/settings_map.dart';
import '../i18n/language.dart';
import '../inbox.dart';
import '../library_session.dart';
import 'diagnostics.dart';
import 'heading.dart';
import 'phone_rows.dart';
import 'version.dart';

class PhoneHelpPage extends StatelessWidget {
  const PhoneHelpPage(this.session, {super.key});
  final LibrarySession session;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PhoneSettingsPage(w.settingsHelp, [
      PhoneGroup([
        PhoneRow(
          w.phoneContactAdmin,
          key: const ValueKey(PhoneSetting.contactAdmin),
          onTap: () =>
              openPreference<void>(context, FeedbackPage(session.account)),
        ),
      ]),
      VersionDetails(session.api, key: const ValueKey(PhoneSetting.version)),
      if (!session.offline) DiagnosticsSettings(session.api),
      PhoneGroup([
        PhoneRow(
          w.phoneLicenses,
          key: const ValueKey(PhoneSetting.licenses),
          onTap: () =>
              showLicensePage(context: context, applicationName: 'WordPerch'),
        ),
      ]),
    ]);
  }
}
