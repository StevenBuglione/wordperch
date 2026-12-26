import 'package:material_ui/material_ui.dart';

import '../../domain/marketplace.dart';
import '../i18n/language.dart';
import '../market/part.dart';
import '../settings/heading.dart';
import '../setup/problem.dart';
import 'common.dart';
import 'folders.dart';
import 'kavita_move.dart';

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
      replace ? c.words.ownerLibraryMove : c.words.adminConnectKavita,
      [
        OwnerField('origin', c.words.setupKavitaAddress),
        OwnerField('authKey', c.words.adminReplaceKey, secret: true),
      ],
      ok: replace
          ? c.words.ownerLibraryMoveCheck
          : c.words.adminAttentionConnect,
      detail: replace ? c.words.ownerLibraryMoveNote : null,
    );
    if (fields == null || !c.mounted) return;
    if (!replace) {
      await page.send(Operation.connectKavita, body: fields);
      return;
    }
    Json? review;
    await page.change(() async {
      try {
        review = await api.get(
          Operation.previewSourceReplacement,
          body: fields,
        );
      } on ApiFailure catch (failure) {
        if (c.mounted) toast(c, setupProblem(c.words, failure));
      }
    });
    final found = review;
    if (found == null || !c.mounted) return;
    final outcome = await openPreference<MoveOutcome>(
      c,
      KavitaMove(api, found, fields['authKey']!),
    );
    if (outcome == null || !page.mounted) return;
    final w = page.context.words;
    toast(page.context, switch (outcome) {
      MoveOutcome.moved => w.ownerLibraryMoved,
      MoveOutcome.outdated => w.ownerLibraryMoveAgain,
    });
    await page.reload();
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
