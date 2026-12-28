import 'package:material_ui/material_ui.dart';

import '../../domain/backup_storage.dart';
import '../../domain/server_backups.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'agent_program_row.dart';
import 'common.dart';
import 'copy_words.dart';

enum StorageChoice { change, renew, stop }

const _patience = Duration(minutes: 2);

List<OwnerField> _place(ReaderStrings w, BackupStorage? storage) => [
  OwnerField(
    'address',
    (w) => w.copiesAddress,
    value: storage?.address ?? '',
    hint: (w) => w.copiesAddressHint,
  ),
  OwnerField('bucket', (w) => w.copiesBucket, value: storage?.bucket ?? ''),
  OwnerField(
    'region',
    (w) => w.copiesRegion,
    value: storage?.region ?? '',
    optional: true,
    hint: (w) => w.copiesRegionHint,
  ),
  OwnerField('keyId', (w) => w.copiesKeyId, value: storage?.keyId ?? ''),
  OwnerField(
    'secret',
    (w) => w.copiesSecret,
    secret: true,
    optional: storage != null,
    hint: storage != null ? (w) => w.copiesSecretSaved : null,
  ),
];

Json _entered(Map<String, String> values) => {
  for (final name in ['address', 'bucket', 'keyId']) name: values[name],
  for (final name in ['region', 'secret'])
    if (values[name]?.isNotEmpty == true) name: values[name],
};

Future<Json?> enterStorage(
  BuildContext context,
  Api api,
  BackupStorage? storage,
) async {
  final w = context.words;
  Json? saved;
  await ownerForm(
    context,
    (w) => storage == null ? w.copiesSetUp : w.copiesStorage,
    _place(w, storage),
    ok: (w) => w.copiesCheck,
    detail: (w) => w.copiesCheckNote,
    send: (values) async {
      try {
        final reply = await api.call(
          Operation.setBackupStorage,
          body: _entered(values),
          requestTimeout: _patience,
        );
        saved = reply.object;
        return null;
      } on Object catch (e) {
        return (ReaderStrings w) => copyRefusal(w, e);
      }
    },
  );
  return saved;
}

class FoundCopies {
  const FoundCopies(this.search, this.copies);
  final Json search;
  final List<StoredCopy> copies;
}

Future<FoundCopies?> findCopies(
  BuildContext context,
  Api api,
  BackupStorage? storage,
) async {
  final w = context.words;
  FoundCopies? found;
  await ownerForm(
    context,
    (w) => w.copiesRestore,
    [
      if (storage == null) ..._place(w, null),
      OwnerField(
        'recoveryKey',
        (w) => w.copiesRecoveryKey,
        hint: (w) => w.copiesRecoveryKeyHint,
        wraps: true,
      ),
    ],
    ok: (w) => w.copiesFind,
    send: (values) async {
      final search = {
        if (storage == null) 'storage': _entered(values),
        'recoveryKey': values['recoveryKey'],
      };
      try {
        final reply = await api.call(
          Operation.findBackupCopies,
          body: search,
          requestTimeout: _patience,
        );
        final copies = items(reply.object, 'copies');
        found = FoundCopies(search, [
          for (final row in copies) StoredCopy.from(row),
        ]);
        return null;
      } on Object catch (e) {
        return (ReaderStrings w) => copyRefusal(w, e);
      }
    },
  );
  return found;
}

class CopyList extends StatelessWidget {
  const CopyList(this.copies, {super.key});
  final List<StoredCopy> copies;

  String _about(ReaderStrings w, StoredCopy copy) {
    final size = w.figures(fileSize(copy.bytes));
    if (!copy.complete) return w.copiesIncomplete;
    return switch (copy.books) {
      0 => size,
      1 => w.copiesBooksOne(size),
      final books => w.copiesBooksMany(size, books),
    };
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(w.copiesChoose, 23, bold: true, phone: PhoneText.heading),
        ),
        gap(18),
        PhoneGroup([
          for (final copy in copies)
            PhoneRow(
              dateAt(context, copy.madeAt) ?? '',
              subtitle: _about(w, copy),
              tint: copy.complete ? null : muted,
              onTap: copy.complete ? () => Navigator.pop(context, copy) : null,
            ),
        ], elevated: true),
      ],
    );
  }
}

class StorageDetails extends StatelessWidget {
  const StorageDetails(this.storage, {super.key});
  final BackupStorage storage;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    PhoneRow choice(String label, StorageChoice value, Color tint) => PhoneRow(
      label,
      tint: tint,
      disclosure: false,
      onTap: () => Navigator.pop(context, value),
    );
    final accent = Tones.of(context).accent;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: text(
            w.copiesStorage,
            23,
            bold: true,
            phone: PhoneText.heading,
          ),
        ),
        gap(18),
        PhoneGroup([
          PhoneRow(w.copiesAddress, subtitle: storage.address),
          PhoneRow(w.copiesBucket, value: storage.bucket),
          PhoneRow(w.copiesRegion, value: storage.region),
          PhoneRow(w.copiesKeyId, subtitle: storage.keyId),
        ], elevated: true),
        PhoneGroup([
          choice(w.copiesChange, StorageChoice.change, accent),
          choice(w.copiesRenew, StorageChoice.renew, accent),
          choice(w.copiesStop, StorageChoice.stop, ProgramTones(context).bad),
        ], elevated: true),
      ],
    );
  }
}
