import 'package:material_ui/material_ui.dart';

import '../../domain/marketplace.dart';
import '../i18n/language.dart';
import '../market/part.dart';
import 'common.dart';
import 'folders.dart';

PluginNeed? libraryNeed(Json? row) => switch (row?['plugin']) {
  final Json need => PluginNeed.fromJson(need),
  _ => null,
};

class LibraryChanges {
  const LibraryChanges(this.api);
  final Api api;

  Future<void> kavita(
    BuildContext c,
    OwnerSectionState page,
    bool replace,
    PluginNeed? need,
  ) async {
    if (!await addPart(c, api, need) || !c.mounted) return;
    final fields = await ownerForm(
      c,
      replace ? c.words.adminReplaceKavita : c.words.adminConnectKavita,
      [
        OwnerField('origin', c.words.setupKavitaAddress),
        OwnerField('authKey', c.words.adminReplaceKey, secret: true),
      ],
      ok: replace ? c.words.adminReplaceReview : c.words.adminAttentionConnect,
    );
    if (fields == null || !c.mounted) return;
    if (!replace) {
      await page.send(Operation.connectKavita, body: fields);
      return;
    }
    await page.change(() async {
      final review = await api.get(
        Operation.previewSourceReplacement,
        body: fields,
      );
      if (!c.mounted) return;
      final archive = review['archived'] as Json;
      final yes = await confirm(
        c,
        c.words.adminReplaceReview,
        [
          '${review['origin']} · ${review['availableLibraries']} libraries',
          review['matchesCurrentInstallation'] == true
              ? 'Kavita reports the current installation ID.'
              : 'Kavita reports a new or unverified installation ID.',
          'Switch from generation ${review['currentGeneration']} to ${review['nextGeneration']}.',
          'Archives ${archive['readers']} reader links, ${archive['titles']} titles and ${archive['checkpoints']} reading positions. Readers will need to sign in again.',
        ].join('\n\n'),
        c.words.adminReplaceActivate,
        destructive: true,
      );
      if (!yes || !c.mounted) return;
      final result = await api.get(
        Operation.activateSourceReplacement,
        body: {'reviewId': review['reviewId'], 'authKey': fields['authKey']},
      );
      if (c.mounted) {
        toast(
          c,
          'Kavita replaced. Generation ${result['generation']} is active.',
        );
      }
    });
  }

  Future<void> add(
    BuildContext c,
    OwnerSectionState page,
    Json kind, {
    String? title,
  }) async {
    if (!await addPart(c, api, libraryNeed(kind)) || !c.mounted) return;
    final readOnly = kind['id'] == 'folder';
    final folder = readOnly ? await chooseFolder(c, page) : null;
    if (!c.mounted || (readOnly && folder == null)) return;
    final values = await ownerForm(
      c,
      title ?? c.words.ownerLibraryAddNamed('${kind['name']}'),
      [
        OwnerField('name', c.words.clientLibraryName, value: folder ?? ''),
        if (!readOnly)
          OwnerField(
            'location',
            kind['location'] as String,
            hint: kind['example'] as String?,
          ),
        if (kind['credential'] != null)
          OwnerField('credential', kind['credential'] as String, secret: true),
      ],
      ok: c.words.adminAddLibrary,
      detail: kind['accounts'] == true ? c.words.ownerLibraryKeyNote : null,
    );
    if (!c.mounted || values == null) return;
    await page.send(
      Operation.adminLibraryAdd,
      body: {
        ...values,
        'location': ?folder,
        'provider': kind['id'],
        'readerAccounts': kind['accounts'] == true,
      },
    );
  }

  Future<bool> remove(
    BuildContext context,
    OwnerSectionState page,
    String id,
    String name, {
    String? note,
  }) async =>
      await confirm(
        context,
        context.words.ownerLibraryRemoveTitle(name),
        note ?? context.words.clientReadingPositionsAndNotesWillBeKept,
        context.words.commonRemove,
        destructive: true,
      ) &&
      await page.send(Operation.adminLibraryRemove, id: id);
}
