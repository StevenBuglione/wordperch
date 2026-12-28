import 'package:material_ui/material_ui.dart';

import '../../domain/backup_storage.dart';
import '../../domain/marketplace.dart';
import '../../domain/server_backups.dart';
import '../i18n/language.dart';
import '../market/part.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import 'backup_details.dart';
import 'common.dart';
import 'copy_storage.dart';
import 'copy_words.dart';
import 'decision_sheet.dart';
import 'recovery_key.dart';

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

  Future<bool> _ready(BuildContext context) async {
    final need = found.storagePlugin;
    if (need == null) return true;
    final added = await addPart(context, api, need);
    if (context.mounted) {
      await _during(context, () async {
        changed(await api.get(Operation.serverBackups));
      });
    }
    return added && context.mounted;
  }

  Future<void> _enter(BuildContext context, BackupStorage? storage) async {
    if (!await _ready(context) || !context.mounted) return;
    final reply = await enterStorage(context, api, storage);
    if (reply != null && context.mounted) await _saved(context, reply);
  }

  Future<void> _details(BuildContext context, BackupStorage storage) async {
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
              (w) => w.copiesRenewTitle,
              (w) => w.copiesRenewBody,
              (w) => w.copiesRenewConfirm,
            ) &&
            context.mounted) {
          await _renew(context);
        }
      case StorageChoice.stop:
        if (await confirm(
              context,
              (w) => w.copiesStopTitle,
              (w) => w.copiesStopBody,
              (w) => w.copiesStop,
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
    if (!await _ready(context) || !context.mounted) return;
    final results = await findCopies(context, api, found.storage);
    if (results == null || !context.mounted) return;
    final copy = await showPanel<StoredCopy>(context, CopyList(results.copies));
    if (copy == null || !context.mounted) return;
    final agreed = await showDecision(
      context,
      (w) => w.copiesRestoreTitle,
      (w) => [w.copiesRestoreBody(dateAt(context, copy.madeAt))],
      (w) => w.backupsRestoreConfirm,
    );
    if (agreed) restore({...results.search, 'copy': copy.id});
  }

  List<Widget> _state(BuildContext context, BackupStorage storage) {
    final w = context.words;
    final last = storage.lastMade;
    final need = found.storagePlugin;
    return [
      if (need != null)
        SettingsLine(
          partState(w, need),
          detail: [
            w.copiesPluginNote,
            if (need.off)
              w.copiesPluginTurnOn
            else if (need.missing)
              w.copiesPluginInstall
            else
              w.copiesPluginOpen,
          ].join(' '),
          leading: LiveTile(
            need.off || need.missing
                ? ServerPlace.plugins
                : ServerPlace.problems,
          ),
          open: busy ? null : () => _ready(context),
        ),
      if (storage.unconfirmed && need == null)
        SettingsLine(
          storage.on ? w.copiesRenewing : w.copiesUnfinished,
          detail: storage.on ? w.copiesRenewingNote : w.copiesUnfinishedNote,
          leading: const LiveTile(ServerPlace.setup),
          open: busy ? null : () => _confirm(context, null),
        ),
      if (storage.sending case final sending?)
        ProgressRow(
          w.copiesSending,
          sending.share,
          leading: const LiveTile(ServerPlace.storage),
        )
      else if (storage.trouble case final trouble? when need == null)
        SettingsLine(
          w.copiesFailed,
          detail: w.copiesFailedNote(copyAdvice(w, trouble)),
          leading: const LiveTile(ServerPlace.problems),
        ),
      if (storage.on &&
          (last != null || storage.sending == null && need == null))
        SettingsLine(
          last == null ? w.copiesNone : w.copiesLast,
          value: last == null ? null : dateAt(context, last),
          detail: last == null ? w.copiesNoneNote : null,
          leading: const LiveTile(ServerPlace.aside),
        ),
      if (storage.lostOne(DateTime.now()))
        SettingsLine(
          w.copiesGone,
          detail: w.copiesGoneNote,
          leading: const LiveTile(ServerPlace.problems),
        ),
      SettingsLine(
        w.copiesStorage,
        value: storage.bucket,
        leading: const LiveTile(ServerPlace.storage),
        open: busy ? null : () => _details(context, storage),
      ),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final storage = found.storage;
    return SettingsGroup(
      [
        if (storage == null) ...[
          if (found.storageLost)
            SettingsLine(
              w.copiesLost,
              detail: w.copiesLostNote,
              leading: const LiveTile(ServerPlace.problems),
            ),
          SettingsLine(
            found.storageLost ? w.copiesLostSetUp : w.copiesSetUp,
            value: found.storageLost ? null : w.marketOff,
            leading: const LiveTile(ServerPlace.storage),
            open: busy ? null : () => _enter(context, null),
          ),
        ] else
          ..._state(context, storage),
        SettingsLine(
          w.copiesRestore,
          leading: const LiveTile(ServerPlace.restore),
          open: busy ? null : () => _restore(context),
        ),
      ],
      title: w.copiesTitle,
      footer: storage == null ? w.copiesIntro : w.copiesNote,
    );
  }
}
