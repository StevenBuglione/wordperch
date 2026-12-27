import 'package:material_ui/material_ui.dart';

import '../../domain/server_backups.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'agent_program_row.dart';
import 'common.dart';
import 'copy_words.dart';

String _people(ReaderStrings w, List<String> people) {
  final (:names, :more) = namedPeople(people);
  return more == 0 ? names : w.backupsPeopleMore(names, more);
}

List<String> restoreWarning(
  ReaderStrings w,
  String date,
  SignInChanges changes,
) => [
  w.backupsRestoreBody(date),
  if (changes.passkeys case final people?)
    if (people.isNotEmpty) w.backupsPasskeysBefore(_people(w, people)),
  if (changes.passwords case final people?) ...[
    if (people.isNotEmpty) w.backupsPasswordsBefore(_people(w, people)),
  ] else
    w.backupsPasswordsBeforeUnknown,
];

String _finished(
  ReaderStrings w,
  RestoreWatch watch, {
  required bool copying,
}) => [
  w.backupsStageDoneNote,
  if (watch.ofCopy && !copying) w.copiesSetUpAgain,
  if (watch.accessUnknown) w.backupsAccessUnknown,
  if (watch.changes.passkeys case final people?)
    if (people.isNotEmpty) w.backupsPasskeysAfter(_people(w, people)),
  if (watch.changes.passwords case final people?) ...[
    if (people.isNotEmpty) w.backupsPasswordsAfter(_people(w, people)),
  ] else
    w.backupsPasswordsAfterUnknown,
].join('\n\n');

class RestoreProgress extends StatelessWidget {
  const RestoreProgress(
    this.watch,
    this.leave, {
    required this.copying,
    super.key,
  });
  final RestoreWatch watch;
  final bool copying;
  final VoidCallback leave;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = ProgramTones(context);
    final (title, note) = switch (watch.stage) {
      RestoreStage.fetching => (w.copiesFetching, w.copiesFetchingNote),
      RestoreStage.preparing => (
        w.backupsStagePreparing,
        w.backupsStagePreparingNote,
      ),
      RestoreStage.restarting => (
        w.backupsStageRestarting,
        w.backupsStageRestartingNote,
      ),
      RestoreStage.slow => (w.backupsStageSlow, w.backupsStageSlowNote),
      RestoreStage.done => (
        w.backupsStageDone,
        _finished(w, watch, copying: copying),
      ),
      RestoreStage.failed => (
        w.backupsStageFailed,
        [
          w.backupsStageFailedNote,
          if (watch.unfetched case final trouble?)
            copyAdvice(w, trouble)
          else
            watch.advice,
        ].nonNulls.join('\n\n'),
      ),
    };
    final mark = switch (watch.stage) {
      RestoreStage.done => WpGlyph(
        Icons.check_circle_outline,
        size: 56,
        color: tones.good,
      ),
      RestoreStage.failed => WpGlyph(
        Icons.error_outline,
        size: 56,
        color: tones.bad,
      ),
      RestoreStage.fetching ||
      RestoreStage.preparing ||
      RestoreStage.restarting ||
      RestoreStage.slow => const SizedBox.square(
        dimension: 44,
        child: CircularProgressIndicator.adaptive(),
      ),
    };
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 48, 12, 24),
      child: Column(
        children: [
          ExcludeSemantics(
            child: SizedBox(height: 60, child: Center(child: mark)),
          ),
          gap(22),
          Semantics(
            container: true,
            liveRegion: true,
            header: true,
            child: Column(
              children: [
                text(
                  title,
                  23,
                  bold: true,
                  align: TextAlign.center,
                  phone: PhoneText.heading,
                ),
                gap(10),
                text(
                  note,
                  PhoneType.row,
                  color: muted,
                  tracking: -.12,
                  height: 1.35,
                  align: TextAlign.center,
                ),
              ],
            ),
          ),
          if (watch.stage == RestoreStage.fetching) ...[
            gap(26),
            ClipRRect(
              borderRadius: BorderRadius.circular(3),
              child: LinearProgressIndicator(
                value: watch.fetched?.share,
                minHeight: 6,
              ),
            ),
          ],
          if (watch.ended) ...[
            gap(30),
            SizedBox(
              width: double.infinity,
              child: FilledButton(
                onPressed: leave,
                child: Text(w.backupsSeeAll),
              ),
            ),
          ],
        ],
      ),
    );
  }
}
