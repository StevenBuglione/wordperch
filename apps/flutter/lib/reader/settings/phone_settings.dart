import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/settings_map.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../owner_page.dart' if (dart.library.js_interop) '../owner_web.dart';
import '../primary_bar.dart';
import '../slots.dart';
import 'heading.dart';
import 'phone_account_page.dart';
import 'phone_ai.dart';
import 'phone_data.dart';
import 'phone_help.dart';
import 'phone_library.dart';
import 'phone_notifications.dart';
import 'phone_rows.dart';
import 'phone_theme.dart';
import 'route.dart';
import 'summary.dart';

extension SettingsRowLook on SettingsRow {
  IconData get icon => switch (this) {
    SettingsRow.account => Icons.person_outline,
    SettingsRow.theme => Icons.format_size,
    SettingsRow.intelligence => Icons.auto_awesome_outlined,
    SettingsRow.devices => Icons.devices_rounded,
    SettingsRow.notifications => Icons.notifications_none_rounded,
    SettingsRow.library => Icons.library_books_outlined,
    SettingsRow.server => Icons.dns_outlined,
    SettingsRow.help => Icons.help_outline,
  };

  String title(ReaderStrings w) => switch (this) {
    SettingsRow.account => w.settingsAccount,
    SettingsRow.theme => w.phoneThemeText,
    SettingsRow.intelligence => w.phoneAiVoice,
    SettingsRow.devices => w.settingsSectionDevices,
    SettingsRow.notifications => w.settingsSectionNotifications,
    SettingsRow.library => w.phoneLibraryDownloads,
    SettingsRow.server => w.phoneYourServer,
    SettingsRow.help => w.settingsHelp,
  };

  ReaderLocation location(ReaderStrings w) => this == SettingsRow.server
      ? ReaderLocation.admin
      : ReaderLocation(['settings', name], title(w));

  Widget page(LibrarySession session) => switch (this) {
    SettingsRow.account => PhoneAccountPage(session),
    SettingsRow.theme => PhoneThemePage(session),
    SettingsRow.intelligence => PhoneAiPage(session),
    SettingsRow.devices => devicesPage(session),
    SettingsRow.notifications => PhoneNotificationsPage(session),
    SettingsRow.library => PhoneLibraryPage(session),
    SettingsRow.server => OwnerPage(session.access, reader: true),
    SettingsRow.help => PhoneHelpPage(session),
  };
}

class PhoneSettings extends StatefulWidget {
  const PhoneSettings(this.session, {this.initial, super.key});
  final LibrarySession session;
  final String? initial;
  @override
  State<PhoneSettings> createState() => _PhoneSettingsState();
}

class _PhoneSettingsState extends State<PhoneSettings> {
  LibrarySession get session => widget.session;
  late final summary = SettingsSummary.load(
    session,
    StyleScope.of(context)?.settings,
  );
  bool admin = false;

  @override
  void initState() {
    super.initState();
    if (!session.offline) unawaited(_administers());
  }

  Future<void> _administers() async {
    try {
      final yes = await session.admin;
      if (mounted && yes) setState(() => admin = true);
    } on Object catch (_) {}
  }

  void open(SettingsRow row) {
    final server = row == SettingsRow.server;
    unawaited(
      Navigator.of(context).push(
        SettingsDetail<void>(
          sheet: !server && ModalRoute.of(context) is ModalBottomSheetRoute,
          builder: (_) => row.page(session),
          settings: RouteSettings(arguments: row.location(context.words)),
          reduced: MediaQuery.disableAnimationsOf(context),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final link = widget.initial;
    if (dataLinks.contains(link)) return PhoneDataPage(session);
    if (settingsLinks[link] case final row?) return row.page(session);
    final w = context.words;
    final sheet = ModalRoute.of(context) is ModalBottomSheetRoute;
    final name = session.reader.name;
    final rows = SettingsRow.visible(admin: admin);
    Widget item(SettingsRow row) => PhoneRow(
      row.title(w),
      leading: PreferenceIcon(row.name, row.icon),
      value: row == SettingsRow.devices ? _devices() : null,
      onTap: () => open(row),
    );
    Widget group(Set<SettingsRow> wanted) => PhoneGroup(
      [for (final row in rows.where(wanted.contains)) item(row)],
      indent: 62,
      elevated: sheet,
    );
    return FutureBuilder(
      future: summary,
      builder: (context, facts) {
        _paired = facts.data?.devices;
        return PhoneSettingsPage(w.settingsTitle, [
          PhoneGroup([
            PhoneRow(
              SettingsRow.account.title(w),
              emphasis: true,
              leading: ExcludeSemantics(child: AccountPortrait(name, 58)),
              subtitle: name,
              onTap: () => open(SettingsRow.account),
            ),
          ], elevated: sheet),
          group({SettingsRow.theme, SettingsRow.intelligence}),
          group({
            SettingsRow.devices,
            SettingsRow.notifications,
            SettingsRow.library,
          }),
          group({SettingsRow.server, SettingsRow.help}),
        ], sheet: sheet);
      },
    );
  }

  int? _paired;
  String? _devices() => _paired?.toString();
}
