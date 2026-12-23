import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../settings/item.dart';
import '../settings/phone_rows.dart';
import 'common.dart';

class OwnerBackups extends StatelessWidget {
  const OwnerBackups(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.adminJobs,
    (context, value, page) {
      final w = context.words;
      final backups = items(value, 'jobs').where((j) => j['kind'] == 'backup');
      final running = backups.any((job) => !_ended(job));
      final finished = backups.where(_ended).toList()
        ..sort((a, b) => _at(b).compareTo(_at(a)));
      final last = finished.firstOrNull;
      return PhoneGroup([
        PhoneRow(
          w.serverLastBackup,
          value: switch (last?['state']) {
            null => w.serverNoBackup,
            'done' => dateAt(context, _at(last!)),
            _ => w.serverBackupFailed,
          },
          subtitle: last?['state'] == 'failed'
              ? last!['advice'] as String?
              : null,
        ),
        SettingsItem(
          running ? w.serverBackupRunning : w.adminBackUpNow,
          action: SettingAction.perform,
          onTap: running || page.busy
              ? null
              : () => page.send(Operation.startBackupJob),
        ),
      ], footer: w.serverBackupsNote);
    },
    poll: const Duration(seconds: 3),
    pollWhile: (data) => items(
      data,
      'jobs',
    ).any((job) => job['kind'] == 'backup' && !_ended(job)),
  );
}

bool _ended(Json job) =>
    const {'done', 'failed', 'cancelled'}.contains(job['state']);

int _at(Json job) => (job['finishedAt'] ?? job['createdAt'] ?? 0) as int;
