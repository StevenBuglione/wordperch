import 'package:material_ui/material_ui.dart';

import '../../domain/server_backups.dart';
import '../../domain/server_glance.dart';
import '../i18n/language.dart';
import '../perch/look.dart';
import '../server/home_card.dart';
import '../server/ledge.dart';
import '../server/list_action.dart';
import '../server/live_tile.dart';
import '../server/moment.dart';
import '../server/settings_list.dart';
import 'backup_details.dart';
import 'common.dart';

class BackupCard extends StatelessWidget {
  const BackupCard(this.found, {this.nights, this.now, super.key});
  final ({String words, VoidCallback? run})? now;
  final ServerBackups found;
  final ServerNights? nights;

  static const _week = Duration(days: 7);

  bool get _missed => found.failed != null && found.running == null;

  List<SavedBackup> get _shown => [
    for (final backup in found.saved)
      if (backup.origin != BackupOrigin.beforeRestore) backup,
  ].take(NightsKept.most - (_missed ? 1 : 0)).toList().reversed.toList();

  static DateTime _made(SavedBackup backup) =>
      DateTime.fromMillisecondsSinceEpoch(backup.at * 1000).toLocal();

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final shown = _shown;
    final missed = _missed;
    final days = MaterialLocalizations.of(context).narrowWeekdays;
    final oneWeek =
        shown.isNotEmpty &&
        _made(shown.last).difference(_made(shown.first)) < _week;
    final places = shown.length + (missed ? 1 : 0) + (found.nightly ? 1 : 0);
    return LedgeCard(
      HomeMoment.clock,
      art: NightsKept(
        perchPalette(context).dark,
        kept: shown.length,
        missed: missed,
        next: found.nightly,
      ),
      scale: 2,
      under: [
        if (oneWeek)
          for (var i = 0; i < places; i++)
            i < shown.length ? days[_made(shown[i]).weekday % 7] : '',
      ],
      picture: shown.isEmpty
          ? w.serverShelfEmpty
          : w.serverBackupsPicture(shown.length, '${shown.length}'),
      words: NewsChange(child: _words(context, missed: missed)),
    );
  }

  Widget _words(BuildContext context, {required bool missed}) {
    final w = context.words;
    final last = found.last;
    final date = last == null ? null : dateAt(context, last.at);
    if (missed) {
      return CardWords(
        key: ValueKey(w.backupsFailed),
        w.backupsFailed,
        note: found.failed!['advice'] as String?,
        since: date == null ? w.backupsNone : w.serverLastGood(date),
        action: now?.words,
        act: now?.run,
      );
    }
    if (last == null || date == null) {
      return CardWords(
        key: ValueKey(w.backupsNone),
        w.backupsNone,
        note: found.nightly ? w.backupsNoneNightly : w.backupsNoneManual,
        action: now?.words,
        act: now?.run,
      );
    }
    final lastNight = nights?.last == last.at && nights!.lastNight;
    return CardWords(
      key: ValueKey(date),
      lastNight ? w.serverBackupLastNight : w.backupsLast,
      note: lastNight ? w.serverBackupAt(timeAt(context, last.at)) : date,
      since: _ahead(w),
      action: now?.words,
      act: now?.run,
    );
  }

  String? _ahead(ReaderStrings w) {
    final said = [
      if (nights case ServerNights(:final missed) when missed > 0)
        w.serverMissedNights(missed, '$missed'),
      if (nights?.nextTonight ?? false) w.serverNextTonight,
    ];
    return said.isEmpty ? null : said.join(' ');
  }
}

class BackupActions extends StatelessWidget {
  const BackupActions(
    this.found, {
    required this.backUp,
    required this.copying,
    required this.again,
    this.failure,
    this.told = true,
    super.key,
  });
  final ServerBackups found;
  final bool copying, told;
  final String? failure;
  final VoidCallback? backUp;
  final VoidCallback again;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final lines = [
      if (failure case final failure?)
        SettingsLine(
          failure,
          leading: const LiveTile(ServerPlace.problems),
          open: again,
        ),
      if (found.unrestored(DateTime.now()) case final failed?)
        SettingsLine(
          w.backupsStageFailed,
          leading: const LiveTile(ServerPlace.problems),
          detail: [
            w.backupsStageFailedNote,
            failed['advice'] as String?,
          ].nonNulls.join(' '),
        ),
      if (found.running != null)
        BackupRunning(found)
      else if (told)
        ListAction(
          copying ? w.copiesNow : w.backupsNow,
          Icons.cloud_upload_outlined,
          backUp,
        ),
    ];
    if (lines.isEmpty) return const SizedBox.shrink();
    return SettingsGroup(lines, footer: told ? keepingNote(w, found) : null);
  }

  static String keepingNote(ReaderStrings w, ServerBackups found) => [
    found.nightly ? w.backupsNightlyNote : w.backupsNoNightlyNote,
    if (!found.keyCopied) w.backupsElsewhereNote,
  ].join(' ');
}

class SavedBackups extends StatelessWidget {
  const SavedBackups(this.found, this.open, {this.note, super.key});
  final String? note;
  final ServerBackups found;
  final ValueChanged<SavedBackup>? open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SettingsGroup(title: w.backupsSaved, footer: note, indent: 20, [
      for (final backup in found.saved)
        SettingsLine(
          dateAt(context, backup.at) ?? '',
          value:
              '${backupOrigin(w, backup.origin)} · ${w.figures(fileSize(backup.bytes))}',
          open: open == null ? null : () => open!(backup),
        ),
    ]);
  }
}
