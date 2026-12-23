import 'package:material_ui/material_ui.dart';

import '../../domain/backup_storage.dart';
import '../../domain/server_backups.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'agent_program_row.dart';
import 'backup_details.dart';
import 'common.dart';
import 'copy_storage.dart';
import 'copy_words.dart';
import 'recovery_key.dart';
import 'restore_decision.dart';

class BackupCopiesGroup extends StatelessWidget {
  const BackupCopiesGroup(
    this.api,
    this.found, {
    required this.busy,
    required this.changed,
    required this.restore,
    super.key,
  });
  final Api api;
  final ServerBackups found;
  final bool busy;
  final ValueChanged<Json> changed;
  final ValueChanged<Json> restore;

  Future<void> _during(
    BuildContext context,
    Future<void> Function() work,
  ) async {
    try {
      await work();
    } on Object catch (e) {
      if (context.mounted) {
        toast(context, copyRefusal(context.words, e));
      }
    }
  }

  Future<void> _saved(BuildContext context, Json reply) async {
    changed(reply['backups'] as Json);
    if (reply['recoveryKey'] case final String key) {
      await _confirm(context, key);
    }
  }

  Future<void> _confirm(BuildContext context, String? key) async {
    final end = await showRecoveryKey(context, key, (end) async {
      final reply = await api.call(
        Operation.confirmRecoveryKey,
        body: {'end': end},
      );
      changed(reply.object);
    });
    if (end == RecoveryKeyEnd.lost && context.mounted) await _renew(context);
  }

  Future<void> _renew(BuildContext context) => _during(context, () async {
    final reply = await api.call(Operation.renewRecoveryKey);
    if (context.mounted) await _saved(context, reply.object);
  });

  Future<void> _enter(BuildContext context, BackupStorage? storage) async {
    final reply = await enterStorage(context, api, storage);
    if (reply != null && context.mounted) await _saved(context, reply);
  }

  Future<void> _details(BuildContext context, BackupStorage storage) async {
    final w = context.words;
    final choice = await showPanel<StorageChoice>(
      context,
      StorageDetails(storage),
    );
    if (!context.mounted) return;
    switch (choice) {
      case null:
        return;
      case StorageChoice.change:
        await _enter(context, storage);
      case StorageChoice.renew:
        if (await confirm(
              context,
              w.copiesRenewTitle,
              w.copiesRenewBody,
              w.copiesRenewConfirm,
            ) &&
            context.mounted) {
          await _renew(context);
        }
      case StorageChoice.stop:
        if (await confirm(
              context,
              w.copiesStopTitle,
              w.copiesStopBody,
              w.copiesStop,
              destructive: true,
            ) &&
            context.mounted) {
          await _during(context, () async {
            final reply = await api.call(Operation.deleteBackupStorage);
            changed(reply.object);
          });
        }
    }
  }

  Future<void> _restore(BuildContext context) async {
    final w = context.words;
    final results = await findCopies(context, api, found.storage);
    if (results == null || !context.mounted) return;
    final copy = await showPanel<StoredCopy>(context, CopyList(results.copies));
    if (copy == null || !context.mounted) return;
    final agreed = await showPanel<bool>(
      context,
      RestoreDecision([
        w.copiesRestoreBody(dateAt(context, copy.madeAt)),
      ], title: w.copiesRestoreTitle),
    );
    if (agreed == true) restore({...results.search, 'copy': copy.id});
  }

  List<Widget> _state(BuildContext context, BackupStorage storage) {
    final w = context.words;
    final bad = ProgramTones(context).bad;
    final last = storage.lastMade;
    return [
      if (storage.unconfirmed)
        PhoneRow(
          storage.on ? w.copiesRenewing : w.copiesUnfinished,
          subtitle: storage.on ? w.copiesRenewingNote : w.copiesUnfinishedNote,
          tint: Tones.of(context).accent,
          onTap: busy ? null : () => _confirm(context, null),
        ),
      if (storage.on && (last != null || storage.sending == null))
        PhoneRow(
          last == null ? w.copiesNone : w.copiesLast,
          value: last == null ? null : dateAt(context, last),
          subtitle: last == null ? w.copiesNoneNote : null,
        ),
      if (storage.sending case final sending?)
        ProgressRow(w.copiesSending, sending.share)
      else if (storage.trouble case final trouble?)
        PhoneRow(
          w.copiesFailed,
          tint: bad,
          subtitle: w.copiesFailedNote(copyAdvice(w, trouble)),
        ),
      if (storage.lostOne(DateTime.now()))
        PhoneRow(w.copiesGone, tint: bad, subtitle: w.copiesGoneNote),
      PhoneRow(
        w.copiesStorage,
        value: storage.bucket,
        onTap: busy ? null : () => _details(context, storage),
      ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final storage = found.storage;
    return PhoneGroup(
      [
        if (storage == null)
          PhoneRow(
            w.copiesSetUp,
            onTap: busy ? null : () => _enter(context, null),
          )
        else
          ..._state(context, storage),
        PhoneRow(w.copiesRestore, onTap: busy ? null : () => _restore(context)),
      ],
      title: w.copiesTitle,
      footer: storage == null ? w.copiesIntro : w.copiesNote,
    );
  }
}
