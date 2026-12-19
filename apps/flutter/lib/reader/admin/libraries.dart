import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

import 'package:flutter/material.dart';

import 'common.dart';

class OwnerLibraries extends StatelessWidget {
  const OwnerLibraries(this.api, {super.key});
  final Api api;
  Future<void> kavita(
    BuildContext c,
    OwnerSectionState page,
    bool replace,
  ) async {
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
      final archive = review['archived'];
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

  Future<void> add(BuildContext c, OwnerSectionState page, Json kind) async {
    final values = await ownerForm(
      c,
      'Add ${kind['name']}',
      [
        OwnerField('name', c.words.clientLibraryName),
        OwnerField(
          'location',
          kind['location'] as String,
          hint: kind['example'] as String?,
        ),
        if (kind['credential'] != null)
          OwnerField('credential', kind['credential'] as String, secret: true),
      ],
      ok: kind['accounts'] == true
          ? c.words.libraryContinue
          : c.words.adminAddLibrary,
    );
    if (!c.mounted || values == null) return;
    bool? own = false;
    if (kind['accounts'] == true) {
      own = await showDialog<bool>(
        context: c,
        builder: (context) => SimpleDialog(
          title: Text('Accounts for ${values['name']}'),
          children: [
            SimpleDialogOption(
              onPressed: () => Navigator.pop(context, true),
              child: Text(c.words.clientReadersLinkTheirOwnAccounts),
            ),
            SimpleDialogOption(
              onPressed: () => Navigator.pop(context, false),
              child: Text(c.words.clientUseTheSharedAccount),
            ),
          ],
        ),
      );
    }
    if (own != null && c.mounted) {
      await page.send(
        Operation.adminLibraryAdd,
        body: {...values, 'provider': kind['id'], 'readerAccounts': own},
      );
    }
  }

  @override
  Widget build(BuildContext context) =>
      OwnerSection(api, Operation.adminOverview, (c, overview, p) {
        if (overview['kavitaOrigin'] == null) {
          return actions([
            FilledButton(
              onPressed: () => kavita(c, p, false),
              child: Text(context.words.adminConnectKavita),
            ),
          ]);
        }
        return OwnerSection(api, Operation.adminLibraries, (c, value, page) {
          final all = items(value, 'libraries'),
              others = all.where((l) => l['first'] != true).toList();
          void reorder(int from, int to) {
            if (from == to || page.busy) return;
            final ids = others.map((l) => l['id']).toList();
            ids.insert(to, ids.removeAt(from));
            page.send(Operation.adminLibraryOrder, body: {'ids': ids});
          }

          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final first in all.where((l) => l['first'] == true))
                panel([_Summary(first)]),
              if (others.isNotEmpty)
                ReorderableListView.builder(
                  buildDefaultDragHandles: false,
                  primary: false,
                  shrinkWrap: true,
                  physics: const NeverScrollableScrollPhysics(),
                  itemCount: others.length,
                  onReorderItem: reorder,
                  itemBuilder: (c, i) {
                    final l = others[i];
                    final id = l['id'] as String;
                    final enabled = l['state'] != 'disabled';
                    return KeyedSubtree(
                      key: ValueKey(id),
                      child: panel([
                        Row(
                          children: [
                            Expanded(child: _Summary(l)),
                            ReorderableDragStartListener(
                              index: i,
                              child: const Padding(
                                padding: EdgeInsets.all(12),
                                child: WpGlyph(Icons.drag_indicator),
                              ),
                            ),
                          ],
                        ),
                        if (l['accounts'] == true)
                          SwitchListTile(
                            contentPadding: EdgeInsets.zero,
                            title: Text(
                              context.words.clientReadersLinkTheirOwnAccounts,
                            ),
                            value: l['readerAccounts'] == true,
                            subtitle: Text('${l['linkedReaders'] ?? 0} linked'),
                            onChanged: (v) => page.send(
                              Operation.adminLibraryEnable,
                              id: id,
                              body: {'readerAccounts': v},
                            ),
                          ),
                        actions([
                          IconButton(
                            tooltip: 'Move ${l['name']} up',
                            onPressed: i > 0 ? () => reorder(i, i - 1) : null,
                            icon: const WpGlyph(Icons.arrow_upward),
                          ),
                          IconButton(
                            tooltip: 'Move ${l['name']} down',
                            onPressed: i + 1 < others.length
                                ? () => reorder(i, i + 1)
                                : null,
                            icon: const WpGlyph(Icons.arrow_downward),
                          ),
                          TextButton(
                            onPressed: () => page.send(
                              Operation.adminLibraryEnable,
                              id: id,
                              body: {'enabled': !enabled},
                            ),
                            child: Text(
                              enabled
                                  ? context.words.adminDisable
                                  : context.words.adminEnable,
                            ),
                          ),
                          TextButton(
                            onPressed: () async {
                              if (await confirm(
                                c,
                                'Remove ${l['name']}?',
                                context
                                    .words
                                    .clientReadingPositionsAndNotesWillBeKept,
                                context.words.commonRemove,
                              )) {
                                await page.send(
                                  Operation.adminLibraryRemove,
                                  id: id,
                                );
                              }
                            },
                            child: Text(context.words.commonRemove),
                          ),
                        ]),
                      ]),
                    );
                  },
                ),
              actions([
                for (final kind in items(value, 'kinds'))
                  OutlinedButton.icon(
                    onPressed: () => add(c, page, kind),
                    icon: const WpGlyph(Icons.add),
                    label: Text('Add ${kind['name']}'),
                  ),
              ]),
              section(
                context.words.adminReplaceKavita,
                'Review the new connection first. Your current library stays active during review.',
              ),
              actions([
                OutlinedButton(
                  onPressed: () => kavita(c, page, true),
                  child: Text(context.words.adminReplaceReviewNew),
                ),
              ]),
            ],
          );
        });
      });
}

class _Summary extends StatelessWidget {
  const _Summary(this.library);
  final Json library;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(library['name'] as String, 18, bold: true),
      Text(
        [
          library['kind'],
          library['state'],
          if (library['books'] != null) '${library['books']} books',
        ].nonNulls.join(' · '),
      ),
      SelectableText(library['location'] as String),
    ],
  );
}
