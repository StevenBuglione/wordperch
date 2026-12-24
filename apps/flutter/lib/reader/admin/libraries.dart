import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/marketplace.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../market/part.dart';
import '../settings/heading.dart';
import 'card.dart';
import 'common.dart';
import 'folders.dart';
import 'matches.dart';
import 'phone_style.dart';

PluginNeed? _needed(Json? row) => switch (row?['plugin']) {
  final Json need => PluginNeed.fromJson(need),
  _ => null,
};

class OwnerLibraries extends StatelessWidget {
  const OwnerLibraries(this.api, {super.key});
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

  Future<void> add(BuildContext c, OwnerSectionState page, Json kind) async {
    if (!await addPart(c, api, _needed(kind)) || !c.mounted) return;
    final readOnly = kind['id'] == 'folder';
    final folder = readOnly ? await chooseFolder(c, page) : null;
    if (!c.mounted || (readOnly && folder == null)) return;
    final values = await ownerForm(
      c,
      'Add ${kind['name']}',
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
      detail: kind['accounts'] == true
          ? 'Each reader connects with a personal key. The administrator key verifies the server.'
          : null,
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

  Future<void> remove(
    BuildContext context,
    OwnerSectionState page,
    Json library,
  ) async {
    if (await confirm(
      context,
      'Remove ${library['name']}?',
      context.words.clientReadingPositionsAndNotesWillBeKept,
      context.words.commonRemove,
      destructive: true,
    )) {
      await page.send(
        Operation.adminLibraryRemove,
        id: library['id'] as String,
      );
    }
  }

  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(api, Operation.adminOverview, (c, overview, p) {
    final connected = overview['kavitaOrigin'] != null;
    return OwnerSection(api, Operation.adminLibraries, (c, value, page) {
      final all = items(value, 'libraries'),
          others = all.where((l) => l['first'] != true).toList();
      final kinds = items(value, 'kinds');
      final kavitaPart = _needed(
        kinds.where((kind) => kind['id'] == 'kavita').firstOrNull,
      );
      final targets = <String, String>{
        for (final l in others)
          if (l['kind'] == 'managed' && l['state'] != 'disabled')
            l['id'] as String: l['name'] as String,
      };
      void reorder(int from, int to) {
        if (from == to || page.busy) return;
        final ids = others.map((l) => l['id']).toList();
        ids.insert(to, ids.removeAt(from));
        unawaited(page.send(Operation.adminLibraryOrder, body: {'ids': ids}));
      }

      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (all.isEmpty)
            section(
              'Start your library',
              'Choose WordPerch to upload books, or connect a folder or library server.',
            ),
          if (all.length > 1) ...[
            OwnerAction(
              'Review duplicates',
              Icons.copy_outlined,
              () => openPreference<void>(c, LibraryMatches(api)),
            ),
          ],
          if (targets.isNotEmpty) LibraryInbox(page, targets),
          for (final first in all.where((l) => l['first'] == true))
            panel([
              _Summary(first),
              if (_needed(first) case final need?) _PluginAway(api, page, need),
            ]),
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
                final phone = displayOf(c).readerChrome;
                final card = OwnerCard(
                  Row(
                    children: [
                      Expanded(child: _Summary(l)),
                      if (others.length > 1 && !phone)
                        ReorderableDragStartListener(
                          index: i,
                          child: const Padding(
                            padding: EdgeInsets.all(12),
                            child: WpGlyph(Icons.drag_indicator),
                          ),
                        ),
                    ],
                  ),
                  details: [
                    if (_needed(l) case final need?)
                      _PluginAway(api, page, need)
                    else if (l['state'] == 'unavailable')
                      _UnavailableLibrary(page),
                    if (enabled &&
                        (l['kind'] == 'managed' || l['kind'] == 'folder'))
                      FolderBooks(page, id),
                    if (l['accounts'] == true)
                      Text(
                        'Personal accounts · ${l['linkedReaders'] ?? 0} linked',
                      ),
                  ],
                  choices: [
                    if (i > 0)
                      OwnerChoice(
                        context.words.adminMoveUp,
                        Icons.arrow_upward,
                        () => reorder(i, i - 1),
                      ),
                    if (i + 1 < others.length)
                      OwnerChoice(
                        context.words.adminMoveDown,
                        Icons.arrow_downward,
                        () => reorder(i, i + 1),
                      ),
                    OwnerChoice(
                      enabled
                          ? context.words.adminDisable
                          : context.words.adminEnable,
                      enabled ? Icons.pause : Icons.play_arrow,
                      () => page.send(
                        Operation.adminLibraryEnable,
                        id: id,
                        body: {'enabled': !enabled},
                      ),
                    ),
                    OwnerChoice(
                      context.words.commonRemove,
                      Icons.delete_outline,
                      () => remove(c, page, l),
                      destructive: true,
                    ),
                  ],
                );
                return KeyedSubtree(
                  key: ValueKey(id),
                  child: phone && others.length > 1
                      ? ReorderableDelayedDragStartListener(
                          index: i,
                          child: card,
                        )
                      : card,
                );
              },
            ),
          OwnerActions([
            for (final kind in kinds)
              (
                label: 'Add ${kind['name']}',
                icon: Icons.add,
                run: () => add(c, page, kind),
              ),
            if (!connected)
              (
                label: context.words.adminConnectKavita,
                icon: Icons.link,
                run: () => kavita(c, p, false, kavitaPart),
              ),
          ]),
          if (connected) ...[
            section(
              context.words.adminReplaceKavita,
              'Review the new connection first. Your current library stays active during review.',
            ),
            if (displayOf(c).readerChrome)
              OwnerAction(
                context.words.adminReplaceReviewNew,
                Icons.link,
                () => kavita(c, page, true, kavitaPart),
              )
            else
              actions([
                OutlinedButton(
                  onPressed: () => kavita(c, page, true, kavitaPart),
                  child: Text(context.words.adminReplaceReviewNew),
                ),
              ]),
          ],
        ],
      );
    });
  });
}

class _PluginAway extends StatelessWidget {
  const _PluginAway(this.api, this.page, this.need);
  final Api api;
  final OwnerSectionState page;
  final PluginNeed need;

  Future<void> _bring(BuildContext context) async {
    if (await addPart(context, api, need)) await page.reload();
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      gap(8),
      Text(context.words.libraryPluginNote),
      TextButton(
        onPressed: page.busy ? null : () => unawaited(_bring(context)),
        child: Text(
          need.off
              ? context.words.marketTurnOn
              : need.missing
              ? context.words.marketInstall
              : context.words.partOpen,
        ),
      ),
    ],
  );
}

class _UnavailableLibrary extends StatelessWidget {
  const _UnavailableLibrary(this.page);
  final OwnerSectionState page;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      gap(8),
      const Text(
        'Check the connection and provider in Plugins. Your notes and reading positions are safe.',
      ),
      TextButton.icon(
        icon: const WpGlyph(Icons.refresh),
        label: Text(context.words.commonTryAgain),
        onPressed: page.busy ? null : page.reload,
      ),
    ],
  );
}

class _Summary extends StatelessWidget {
  const _Summary(this.library);
  final Json library;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(library['name'] as String, 17, bold: true),
      if (library['kind'] != null ||
          library['state'] != null ||
          library['books'] != null)
        Text(
          [
            if (_needed(library) == null)
              switch (library['kind']) {
                'managed' => 'WordPerch',
                'folder' => 'Read-only folder',
                final kind => kind,
              },
            if (library['state'] == 'disabled') 'Paused',
            if (_needed(library) case final need?)
              partState(context.words, need)
            else if (library['state'] == 'unavailable')
              'Needs attention',
            if (library['books'] == 1)
              '1 book'
            else if (library['books'] != null)
              '${library['books']} books',
          ].nonNulls.join(' · '),
        ),
      if (library['location'] != library['name'])
        if (displayOf(context).readerChrome)
          _Location(library['location'] as String)
        else
          SelectableText(library['location'] as String),
    ],
  );
}

class _Location extends StatefulWidget {
  const _Location(this.address);
  final String address;

  @override
  State<_Location> createState() => _LocationState();
}

class _LocationState extends State<_Location> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          expanded: _open,
          child: TextButton.icon(
            onPressed: () => setState(() => _open = !_open),
            iconAlignment: IconAlignment.end,
            icon: WpGlyph(
              _open ? Icons.expand_less : Icons.expand_more,
              size: 18,
            ),
            label: Text(context.words.serverConnectionDetails),
          ),
        ),
        if (_open)
          SelectableText(
            widget.address,
            style: type(15, color: tone.secondary),
          ),
      ],
    );
  }
}
