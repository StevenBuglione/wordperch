import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../data/release.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class OwnerUpdates extends StatelessWidget {
  const OwnerUpdates(this.api, {super.key});
  final Api api;

  Future<void> _notes(BuildContext context) async {
    try {
      if (await launchUrl(
        ReaderRelease(api).notes,
        mode: LaunchMode.externalApplication,
      )) {
        return;
      }
    } on Object catch (_) {}
    if (context.mounted) {
      toast(context, context.words.clientCouldnTOpenTheLink);
    }
  }

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminOverview,
    (context, overview, _) {
      final w = context.words;
      return PhoneGroup([
        PhoneRow(w.adminVersion, value: overview['version']?.toString() ?? '—'),
        SettingsItem(
          w.settingsReleaseNotes,
          action: SettingAction.perform,
          onTap: () => _notes(context),
        ),
      ], footer: w.serverUpdatesNote);
    },
  );
}
