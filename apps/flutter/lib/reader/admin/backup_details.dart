import 'package:material_ui/material_ui.dart';

import '../../domain/server_backups.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'agent_program_row.dart';
import 'common.dart';

enum BackupChoice { restore, delete }

String backupOrigin(ReaderStrings w, BackupOrigin origin) => switch (origin) {
  BackupOrigin.manual => w.backupsOriginManual,
  BackupOrigin.nightly => w.backupsOriginNightly,
  BackupOrigin.beforeRestore => w.backupsOriginRestore,
};

class BackupDetails extends StatelessWidget {
  const BackupDetails(this.backup, {super.key});
  final SavedBackup backup;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(
            dateAt(context, backup.at) ?? '',
            23,
            bold: true,
            phone: PhoneText.heading,
          ),
        ),
        gap(18),
        PhoneGroup(
          [
            PhoneRow(w.backupsMade, value: backupOrigin(w, backup.origin)),
            PhoneRow(w.backupsSize, value: w.figures(fileSize(backup.bytes))),
          ],
          elevated: true,
          footer: [
            if (backup.origin == BackupOrigin.beforeRestore)
              w.backupsOriginRestoreNote,
            if (backup.origin == BackupOrigin.manual) w.backupsManualNote,
            w.backupsKeyWhere,
          ].join(' '),
        ),
        PhoneGroup([
          PhoneRow(
            w.backupsRestore,
            tint: Tones.of(context).accent,
            disclosure: false,
            onTap: () => Navigator.pop(context, BackupChoice.restore),
          ),
          PhoneRow(
            w.backupsDelete,
            tint: ProgramTones(context).bad,
            disclosure: false,
            onTap: () => Navigator.pop(context, BackupChoice.delete),
          ),
        ], elevated: true),
      ],
    );
  }
}

class BackupRunning extends StatelessWidget {
  const BackupRunning(this.backups, {super.key});
  final ServerBackups backups;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final waiting = backups.running?['state'] != 'running';
    return ProgressRow(
      waiting ? w.backupsWaiting : w.backupsRunning,
      waiting ? null : backups.share,
    );
  }
}

class ProgressRow extends StatelessWidget {
  const ProgressRow(this.title, this.share, {this.leading, super.key});
  final Widget? leading;
  final String title;
  final double? share;

  @override
  Widget build(BuildContext context) {
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        text(title, PhoneType.row, tracking: -.12),
        gap(10),
        ClipRRect(
          borderRadius: BorderRadius.circular(3),
          child: LinearProgressIndicator(value: share, minHeight: 6),
        ),
        gap(8),
        text(
          context.words.backupsRunningNote,
          PhoneType.detail,
          color: muted,
          tracking: -.1,
        ),
      ],
    );
    return Semantics(
      container: true,
      liveRegion: true,
      child: Padding(
        padding: EdgeInsets.fromLTRB(leading == null ? 20 : 18, 14, 20, 16),
        child: switch (leading) {
          null => words,
          final mark => Row(
            children: [
              mark,
              const SizedBox(width: 15),
              Expanded(child: words),
            ],
          ),
        },
      ),
    );
  }
}
