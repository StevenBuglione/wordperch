import 'package:material_ui/material_ui.dart';

import '../../domain/person_role.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/person_bird.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'household_devices.dart';
import 'person_ai.dart';
import 'person_role.dart';
import 'phone_style.dart';
import 'readers.dart';

class PersonPage extends StatelessWidget {
  const PersonPage(this.api, this.id, this.name, {super.key});
  final Api api;
  final String id, name;

  @override
  Widget build(BuildContext context) => PhoneOwnerStyle(
    child: PhoneSettingsPage(name, pictured: true, [
      OwnerSection(api, Operation.adminReaders, (context, data, page) {
        final all = items(data, 'readers');
        final index = all.indexWhere((reader) => reader['id'] == id);
        if (index < 0) return empty(context.words.clientNoReadersYet);
        return _Person(page, all[index], index);
      }),
    ]),
  );
}

class _Person extends StatelessWidget {
  const _Person(this.page, this.reader, this.index);
  final OwnerSectionState page;
  final Json reader;
  final int index;

  Api get api => page.api;
  String get id => reader['id'] as String;
  bool get away => reader['active'] == false;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final role = reader['role'] as String?;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _head(context),
        SettingsGroup([
          if (!away) PersonAiSwitch(api, id, key: ValueKey((id, page.data))),
          if (roleCanChange(
            isAdmin: role == null ? null : role == 'admin',
            active: !away,
          ))
            PersonRoleChoice(api, reader, page.reload),
          SettingsLine(
            w.adminPermissions,
            leading: const LiveTile(ServerPlace.permissions),
            open: () async {
              await openPermissions(context, api, reader);
              if (page.mounted) await page.reload();
            },
          ),
        ]),
        SettingsGroup([
          SettingsLine(
            w.settingsSectionDevices,
            leading: const LiveTile(ServerPlace.devices),
            open: () => openPreference<void>(
              context,
              HouseholdDevicesPage(api, id, reader['name'] as String),
            ),
          ),
          if (reader['active'] == true)
            SettingsLine(
              w.readerCodeMake,
              leading: const LiveTile(ServerPlace.signIn),
              open: () => giveSignInCode(context, page, reader),
            ),
        ]),
      ],
    );
  }

  Widget _head(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    Widget line(String words) => Text(
      words,
      textAlign: TextAlign.center,
      style: type(15, tracking: -.15, height: 1.34, color: tones.secondary),
    );
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 4, 20, 28),
      child: Column(
        children: [
          PersonBird(index, side: 92, away: away),
          const SizedBox(height: 12),
          line(
            away
                ? w.adminReaderRemoved
                : reader['signedIn'] == true
                ? w.adminReaderSignedIn
                : w.adminReaderSignedOut,
          ),
          if (reader['wordPerchAccount'] != true) line(w.serverNoAccount),
          if (reader['oidcLinked'] == true) line(w.serverCompanyAccount),
          PersonUsage(api, id, line),
        ],
      ),
    );
  }
}

class PersonUsage extends StatefulWidget {
  const PersonUsage(this.api, this.id, this.line, {super.key});
  final Api api;
  final String id;
  final Widget Function(String words) line;

  @override
  State<PersonUsage> createState() => _PersonUsageState();
}

class _PersonUsageState extends State<PersonUsage> {
  late final _all = widget.api.call(Operation.adminIntelligenceUsage);

  @override
  Widget build(BuildContext context) => FutureBuilder<Reply>(
    future: _all,
    builder: (context, found) {
      final usage = [
        for (final entry in found.data?.objects ?? <Json>[])
          if (entry['reader'] == widget.id) entry['usage'] as Json,
      ].firstOrNull;
      if (usage == null) return const SizedBox.shrink();
      final w = context.words;
      final month = usage['month'] as int? ?? 0;
      final limit = (usage['limits'] as Json?)?['monthly'];
      final shown = limit == null ? '$month' : '$month / $limit';
      return widget.line(w.adminUsageAi(w.adminUsageRequests(month, shown)));
    },
  );
}
