import 'package:material_ui/material_ui.dart';

import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'place.dart';

class PhoneOwnerOverview extends StatelessWidget {
  const PhoneOwnerOverview(this.value, this.open, {super.key});
  final Json value;
  final ValueChanged<OwnerPlace> open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final health = value['health'] as Json? ?? {};
    final origin = value['kavitaOrigin'] as String?;
    final waiting = value['pluginsWaiting'] as int? ?? 0;
    final uptime = Duration(seconds: value['uptimeSeconds'] as int? ?? 0);
    final alerts = <Widget>[
      if (origin == null)
        PhoneRow(
          w.clientConnectYourFirstLibrary,
          onTap: () => open(OwnerPlace.libraries),
        ),
      if ((health['diskPercent'] as int? ?? 0) >= 90)
        PhoneRow(w.clientStorageIsNearlyFullCheckTheDisk),
      if (waiting > 0)
        PhoneRow(
          w.adminAttentionPluginsWaiting(waiting, waiting),
          onTap: () => open(OwnerPlace.plugins),
        ),
      if (origin != null && value['readers'] == 0)
        PhoneRow(
          w.clientInviteYourFirstReader,
          onTap: () => open(OwnerPlace.readers),
        ),
    ];
    Widget group(List<OwnerPlace> places) => PhoneGroup([
      for (final place in places)
        PhoneRow(
          place == OwnerPlace.settings ? w.adminServerSettings : place.title(w),
          leading: PreferenceIcon(place.name, place.icon),
          onTap: () => open(place),
        ),
    ], indent: 62);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (alerts.isNotEmpty)
          PhoneGroup(alerts, title: w.adminJobsAttention)
        else
          PhoneGroup([
            PhoneRow(
              w.clientEverythingIsRunningNormally,
              subtitle: origin,
              leading: WpGlyph(
                Icons.check_circle,
                size: 30,
                color: Tones.of(context).isDark
                    ? const Color(0xff30d158)
                    : const Color(0xff248a3d),
              ),
              onTap: () => open(OwnerPlace.libraries),
            ),
          ]),
        group(const [
          OwnerPlace.libraries,
          OwnerPlace.readers,
          OwnerPlace.identity,
        ]),
        group(const [
          OwnerPlace.home,
          OwnerPlace.intelligence,
          OwnerPlace.plugins,
        ]),
        group(const [
          OwnerPlace.jobs,
          OwnerPlace.keys,
          OwnerPlace.feedback,
          OwnerPlace.settings,
        ]),
        PhoneGroup([
          if (origin != null && alerts.isNotEmpty)
            PhoneRow(
              'Kavita',
              subtitle: origin,
              onTap: () => open(OwnerPlace.libraries),
            ),
          for (final entry in {
            'books': w.adminStatBooks,
            'readers': w.adminReaders,
            'devices': w.settingsSectionDevices,
            'plugins': w.adminPlacePlugins,
          }.entries)
            PhoneRow(entry.value, value: value[entry.key]?.toString() ?? '—'),
          for (final entry in {
            'cpuPercent': w.adminHealthCpu,
            'memoryPercent': w.adminHealthMemory,
            'diskPercent': w.adminHealthDisk,
          }.entries)
            if (health[entry.key] case final int n)
              PhoneRow(entry.value, value: '$n%'),
          if (value['version'] case final String version)
            PhoneRow(w.adminVersion, value: version),
          if (value['uptimeSeconds'] != null)
            PhoneRow(
              w.adminUptime,
              value: [
                if (uptime.inDays > 0)
                  w.adminUptimeDays(uptime.inDays, uptime.inDays),
                if (uptime.inHours > 0)
                  w.adminUptimeHours(uptime.inHours % 24, uptime.inHours % 24),
                w.adminUptimeMinutes(
                  uptime.inMinutes % 60,
                  uptime.inMinutes % 60,
                ),
              ].join(' '),
            ),
        ], title: w.clientSystemHealth),
      ],
    );
  }
}
