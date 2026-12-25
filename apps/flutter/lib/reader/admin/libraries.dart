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
import 'library_changes.dart';
import 'matches.dart';
import 'phone_style.dart';

class OwnerLibraries extends StatelessWidget {
  const OwnerLibraries(this.api, {super.key});
  final Api api;

  LibraryChanges get changes => LibraryChanges(api);

  @override
  Widget build(
    BuildContext context,
  ) => OwnerSection(api, Operation.adminOverview, (c, overview, p) {
    final connected = overview['kavitaOrigin'] != null;
    return OwnerSection(api, Operation.adminLibraries, (c, value, page) {
      final all = items(value, 'libraries'),
          others = all.where((l) => l['first'] != true).toList();
      final kinds = items(value, 'kinds');
      final kavitaPart = libraryNeed(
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
              if (libraryNeed(first) case final need?)
                _PluginAway(api, page, need),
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
                    if (libraryNeed(l) case final need?)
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
                      () => changes.remove(c, page, id, l['name'] as String),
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
                label: context.words.ownerLibraryAddNamed('${kind['name']}'),
                icon: Icons.add,
                run: () => changes.add(c, page, kind),
              ),
            if (!connected)
              (
                label: context.words.adminConnectKavita,
                icon: Icons.link,
                run: () => changes.kavita(c, p, false, kavitaPart),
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
                () => changes.kavita(c, page, true, kavitaPart),
              )
            else
              actions([
                OutlinedButton(
                  onPressed: () => changes.kavita(c, page, true, kavitaPart),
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
            if (libraryNeed(library) == null)
              switch (library['kind']) {
                'managed' => 'WordPerch',
                'folder' => 'Read-only folder',
                final kind => kind,
              },
            if (library['state'] == 'disabled') 'Paused',
            if (libraryNeed(library) case final need?)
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
