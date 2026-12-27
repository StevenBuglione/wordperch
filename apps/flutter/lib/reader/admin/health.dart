import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class ServerHealthGroup extends StatelessWidget {
  const ServerHealthGroup(this.value, {this.kavita, super.key});
  final Json value;
  final VoidCallback? kavita;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final health = value['health'] as Json? ?? {};
    final origin = value['kavitaOrigin'] as String?;
    final uptime = Duration(seconds: value['uptimeSeconds'] as int? ?? 0);
    return PhoneGroup([
      if (origin != null && kavita != null)
        PhoneRow('Kavita', subtitle: origin, onTap: kavita),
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
          PhoneRow(entry.value, value: context.words.readerChapterShare(n)),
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
            w.adminUptimeMinutes(uptime.inMinutes % 60, uptime.inMinutes % 60),
          ].join(' '),
        ),
    ], title: w.clientSystemHealth);
  }
}
