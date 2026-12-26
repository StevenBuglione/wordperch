import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/settings_map.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../inbox.dart';
import '../library_session.dart';
import '../owner_page.dart' if (dart.library.js_interop) '../owner_web.dart';
import '../wide/keys.dart';
import 'diagnostics.dart';
import 'heading.dart';
import 'phone_licences.dart';
import 'phone_rows.dart';
import 'route.dart';
import 'version.dart';

class PhoneHelpPage extends StatefulWidget {
  const PhoneHelpPage(this.session, {super.key});
  final LibrarySession session;

  @override
  State<PhoneHelpPage> createState() => _PhoneHelpPageState();
}

class _PhoneHelpPageState extends State<PhoneHelpPage> {
  LibrarySession get session => widget.session;
  bool quietly = false;

  @override
  void initState() {
    super.initState();
    unawaited(_stand());
  }

  Future<void> _stand() async {
    if (session.offline) return;
    final standing = await session.access.standing();
    if (mounted) setState(() => quietly = standing.asksInHelp);
  }

  Future<void> _runServer() async {
    await Navigator.of(context).push(
      SettingsDetail<void>(
        sheet: inSettingsSheet(context),
        builder: (_) =>
            OwnerPage(session.access, reader: true, runsServer: true),
        settings: const RouteSettings(arguments: ReaderLocation.admin),
        reduced: MediaQuery.disableAnimationsOf(context),
      ),
    );
    await _stand();
  }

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
        if (WideKeys.listOf(context) case final show? when !heldScreen())
          PhoneRow(w.wideShortcuts, onTap: show),
      ]),
      VersionDetails(session.api, key: const ValueKey(PhoneSetting.version)),
      if (!session.offline) DiagnosticsSettings(session.api),
      PhoneGroup([
        PhoneRow(
          w.phoneLicenses,
          key: const ValueKey(PhoneSetting.licenses),
          onTap: () => openPreference<void>(context, const PhoneLicences()),
        ),
      ]),
      if (quietly)
        PhoneGroup([
          PhoneRow(w.phoneRunServer, onTap: () => unawaited(_runServer())),
        ], footer: w.phoneRunServerNote),
    ]);
  }
}
