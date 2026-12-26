import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/owner_place.dart';
import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../activity_page.dart';
import '../components.dart';
import '../device_style.dart';
import '../finish_account.dart' as account;
import '../helpers/list_page.dart';
import '../i18n/language.dart';
import '../inbox.dart';
import '../intelligence/activity_standing.dart';
import '../library_session.dart';
import '../owner_page.dart' if (dart.library.js_interop) '../owner_web.dart';
import '../primary_bar.dart';
import '../shelves.dart';
import '../slots.dart';
import '../wide/settings_find.dart';
import '../wide/settings_index.dart';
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
    SettingsRow.inbox => Icons.inbox_outlined,
    SettingsRow.activity => Icons.insights,
    SettingsRow.aiActivity => Icons.history_rounded,
    SettingsRow.helpers => Icons.lightbulb_outline,
    SettingsRow.theme => Icons.format_size,
    SettingsRow.intelligence => Icons.auto_awesome_outlined,
    SettingsRow.devices => Icons.devices_rounded,
    SettingsRow.notifications => Icons.notifications_none_rounded,
    SettingsRow.library => Icons.library_books_outlined,
    SettingsRow.server || SettingsRow.claim => Icons.dns_outlined,
    SettingsRow.help => Icons.help_outline,
  };

  String title(ReaderStrings w) => switch (this) {
    SettingsRow.account => w.settingsAccount,
    SettingsRow.inbox => w.appTabInbox,
    SettingsRow.activity => w.clientReadingActivity,
    SettingsRow.aiActivity => w.phoneAiActivity,
    SettingsRow.helpers => w.helpersTitle,
    SettingsRow.theme => w.phoneThemeText,
    SettingsRow.intelligence => w.phoneAiVoice,
    SettingsRow.devices => w.settingsSectionDevices,
    SettingsRow.notifications => w.settingsSectionNotifications,
    SettingsRow.library => w.phoneLibraryDownloads,
    SettingsRow.server => w.phoneYourServer,
    SettingsRow.claim => w.phoneRunServer,
    SettingsRow.help => w.settingsHelp,
  };

  ReaderLocation location(ReaderStrings w) => switch (this) {
    SettingsRow.server || SettingsRow.claim => ReaderLocation.admin,
    SettingsRow.inbox => ReaderLocation(const ['inbox'], title(w)),
    _ => ReaderLocation(['settings', name], title(w)),
  };

  Widget page(LibrarySession session, BookAction open) => switch (this) {
    SettingsRow.account => PhoneAccountPage(session),
    SettingsRow.inbox => Inbox(session, open),
    SettingsRow.activity => ActivityPage(session, open),
    SettingsRow.aiActivity => aiActivityPage(session),
    SettingsRow.helpers => HelpersPage(session, open),
    SettingsRow.theme => PhoneThemePage(session),
    SettingsRow.intelligence => PhoneAiPage(session),
    SettingsRow.devices => devicesPage(session),
    SettingsRow.notifications => PhoneNotificationsPage(session),
    SettingsRow.library => PhoneLibraryPage(session),
    SettingsRow.server ||
    SettingsRow.claim => OwnerPage(session.access, reader: true),
    SettingsRow.help => PhoneHelpPage(session),
  };
}

typedef SettingsBeside = ({
  SettingsRow? chosen,
  Future<void> Function(SettingsRow row) choose,
});

class PhoneSettings extends StatefulWidget {
  const PhoneSettings(
    this.session, {
    required this.open,
    this.initial,
    this.beside,
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final String? initial;
  final SettingsBeside? beside;
  @override
  State<PhoneSettings> createState() => _PhoneSettingsState();
}

class _PhoneSettingsState extends State<PhoneSettings> {
  LibrarySession get session => widget.session;
  late final summary = SettingsSummary.load(
    session,
    StyleScope.of(context)?.settings,
  );
  ServerStanding standing = const ServerStanding();
  Set<OwnerPlace> _offered = const {};

  @override
  void initState() {
    super.initState();
    if (session.offline) return;
    unawaited(_stand());
    unawaited(_count());
  }

  Future<void> _stand() async {
    final found = await session.access.standing();
    if (!mounted) return;
    setState(() => standing = found);
    if (widget.beside == null || !found.open) return;
    final places = await offeredPlaces(session.api);
    if (mounted) setState(() => _offered = places);
  }

  Future<void> _count() async {
    try {
      await session.account.inbox();
    } on Object catch (_) {}
  }

  Future<void> _show(SettingsRow row) => switch (widget.beside) {
    final beside? => beside.choose(row),
    null => Navigator.of(context).push(
      SettingsDetail<void>(
        sheet: staysInSettingsSheet(context),
        builder: (_) => row.page(session, widget.open),
        settings: RouteSettings(arguments: row.location(context.words)),
        reduced: MediaQuery.disableAnimationsOf(context),
      ),
    ),
  };

  Future<void> open(SettingsRow row) async {
    await _show(row);
    if (row.administers) await session.refreshReader();
    if (mounted && (row.administers || row == SettingsRow.help)) {
      await _stand();
    }
  }

  Future<void> finishAccount() async {
    final admin = standing.finishes;
    final made = await account.finishAccount(
      context,
      session.api,
      session.reader,
    );
    if (made) await session.refreshReader();
    if (!mounted) return;
    if (made && admin) {
      setState(() => standing = const ServerStanding(linked: true));
      await open(SettingsRow.server);
    } else {
      await _stand();
    }
  }

  static const _parts = [
    {SettingsRow.account},
    {
      SettingsRow.inbox,
      SettingsRow.activity,
      SettingsRow.aiActivity,
      SettingsRow.helpers,
    },
    {SettingsRow.theme, SettingsRow.intelligence},
    {SettingsRow.devices, SettingsRow.notifications, SettingsRow.library},
    {SettingsRow.server, SettingsRow.claim, SettingsRow.help},
  ];

  Widget? _news(SettingsRow row, int devices) => switch (row) {
    SettingsRow.inbox => UnreadCount(session.account.unread),
    SettingsRow.aiActivity => ActivityStanding(session.activity!),
    SettingsRow.devices when devices > 0 => text(
      '$devices',
      PhoneText.second.size,
      color: muted,
    ),
    _ => null,
  };

  List<Widget> _menu(BuildContext context, int devices) {
    final w = context.words, name = session.reader.name;
    final chosen = widget.beside?.chosen;
    final rows = SettingsRow.visible(standing, asks: session.activity != null);
    return [
      if (standing.finishes || session.reader.finishAccount)
        SettingsMenuRow(
          w.finishAccountTitle,
          () => unawaited(finishAccount()),
          leading: PreferenceIcon(
            SettingsRow.server.name,
            Icons.person_add_alt_1_outlined,
          ),
        ),
      for (final (i, part) in _parts.indexed) ...[
        if (i > 0) const SizedBox(height: 14),
        for (final row in rows.where(part.contains))
          SettingsMenuRow(
            row == SettingsRow.account ? name : row.title(w),
            () => unawaited(open(row)),
            subtitle: row == SettingsRow.account ? row.title(w) : null,
            leading: row == SettingsRow.account
                ? ExcludeSemantics(child: AccountPortrait(name, 40))
                : PreferenceIcon(row.name, row.icon),
            trailing: _news(row, devices),
            chosen: row == chosen,
          ),
      ],
    ];
  }

  @override
  Widget build(BuildContext context) {
    final link = widget.initial;
    if (dataLinks.contains(link)) return PhoneDataPage(session);
    if (settingsLinks[link] case final row?) {
      return row.page(session, widget.open);
    }
    final w = context.words;
    final sheet = ModalRoute.of(context) is ModalBottomSheetRoute;
    final name = session.reader.name;
    final rows = SettingsRow.visible(
      standing,
      asks: session.activity != null,
      helped: session.reader.helpers && !session.offline,
    );
    final beside = widget.beside;
    final still = beside?.chosen != null;
    Widget item(SettingsRow row, int? paired) => PhoneRow(
      row.title(w),
      leading: PreferenceIcon(
        row == SettingsRow.helpers ? 'notes' : row.name,
        row.icon,
      ),
      value: row == SettingsRow.devices && paired != 0
          ? paired?.toString()
          : null,
      trailing: switch (row) {
        SettingsRow.inbox => UnreadCount(session.account.unread),
        SettingsRow.aiActivity => ActivityStanding(session.activity!),
        _ => null,
      },
      disclosure: !still,
      selected: still ? row == beside?.chosen : null,
      open: still && row == beside?.chosen,
      onTap: () => unawaited(open(row)),
    );
    Widget group(Set<SettingsRow> wanted, [int? paired]) => PhoneGroup(
      [for (final row in rows.where(wanted.contains)) item(row, paired)],
      indent: 62,
      elevated: sheet,
    );
    return FutureBuilder(
      future: summary,
      builder: (context, facts) {
        final groups = [
          if (standing.finishes || session.reader.finishAccount)
            PhoneGroup([
              PhoneRow(
                w.finishAccountTitle,
                emphasis: true,
                leading: PreferenceIcon(
                  SettingsRow.server.name,
                  Icons.person_add_alt_1_outlined,
                ),
                subtitle: standing.finishes
                    ? (displayOf(context).roomy
                          ? w.wideFinishAccountRow
                          : w.finishAccountRow)
                    : w.finishAccountReaderRow,
                onTap: () => unawaited(finishAccount()),
              ),
            ], elevated: sheet),
          PhoneGroup([
            PhoneRow(
              SettingsRow.account.title(w),
              emphasis: true,
              leading: ExcludeSemantics(child: AccountPortrait(name, 58)),
              subtitle: name,
              disclosure: !still,
              selected: still ? beside?.chosen == SettingsRow.account : null,
              open: beside?.chosen == SettingsRow.account,
              onTap: () => unawaited(open(SettingsRow.account)),
            ),
          ], elevated: sheet),
          group({
            SettingsRow.inbox,
            SettingsRow.activity,
            SettingsRow.aiActivity,
            SettingsRow.helpers,
          }),
          group({SettingsRow.theme, SettingsRow.intelligence}),
          group({
            SettingsRow.devices,
            SettingsRow.notifications,
            SettingsRow.library,
          }, facts.data?.devices),
          group({SettingsRow.server, SettingsRow.claim, SettingsRow.help}),
        ];
        return beside == null
            ? PhoneSettingsPage(w.settingsTitle, groups, sheet: sheet)
            : SettingsIndex(
                w.settingsTitle,
                find: SettingsFinder(session, standing, _offered, w).find,
                cards: (_) => groups,
                menu: (_) => _menu(context, facts.data?.devices ?? 0),
              );
      },
    );
  }
}
