import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/server_libraries.dart';
import '../../ui/heard_focus.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../market/parts.dart';
import '../perch/look.dart';
import '../server/home_card.dart';
import '../server/ledge.dart';
import '../server/live_tile.dart';
import '../server/moment.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import 'author_sources.dart';
import 'common.dart';
import 'lending.dart';
import 'library_changes.dart';
import 'library_order.dart';
import 'library_page.dart';
import 'library_words.dart';
import 'place.dart';
import 'tidy_up.dart';
import 'waiting_files.dart';

class ServerLibraries extends StatelessWidget {
  const ServerLibraries(this.api, {required this.open, super.key});
  final Api api;
  final ValueChanged<OwnerPlace> open;

  @override
  Widget build(BuildContext context) => QuietLibraries(
    api,
    (context, quiet, again) => OwnerSection(
      api,
      Operation.adminOverview,
      (context, overview, home) => OwnerSection(
        api,
        Operation.adminLibraries,
        (context, data, page) => _Shelves(
          home,
          page,
          libraries: ServerLibrary.all(data, quiet),
          kinds: items(data, 'kinds'),
          connected: overview['kavitaOrigin'] != null,
          again: again,
          openPlugins: () => open(OwnerPlace.plugins),
        ),
      ),
    ),
  );
}

class _Shelves extends StatelessWidget {
  const _Shelves(
    this.home,
    this.page, {
    required this.libraries,
    required this.kinds,
    required this.connected,
    required this.again,
    required this.openPlugins,
  });
  final OwnerSectionState home, page;
  final List<ServerLibrary> libraries;
  final List<Json> kinds;
  final bool connected;
  final Future<void> Function() again;
  final VoidCallback openPlugins;

  static const _grey = Color(0xff787880), _green = Color(0xff28b856);

  Api get api => page.api;
  LibraryChanges get changes => LibraryChanges(api);

  void _openOne(BuildContext context, ServerLibrary library) => unawaited(
    openPreference<void>(
      context,
      LibraryPage(api, library.id, library.name, openPlugins: openPlugins),
    ).then((_) async {
      if (page.mounted) await page.reload();
    }),
  );

  @override
  Widget build(BuildContext context) {
    final pluginsAway = <String>{};
    final head = [
      _card(context),
      for (final library in libraries)
        if (library.troubled &&
            (library.health != LibraryHealth.pluginAway ||
                pluginsAway.add(library.need!.id)))
          LibraryTrouble(page, library, again: again, openPlugins: openPlugins),
    ];
    final shelves = [
      if (libraries.isNotEmpty)
        LibraryOrder(page, libraries, (library) => _openOne(context, library)),
    ];
    final adding = _adding(context);
    final keeping = [
      ..._files(context),
      TidyUpRow(api),
      AuthorSourcesRow(api),
      LendingSwitch(api),
    ];
    final moving = [if (connected) _moving(context)];
    return PaneFlow(
      [...head, ...shelves, adding, ...keeping, ...moving],
      head: head,
      first: [...shelves, ...keeping],
      second: [adding, ...moving],
    );
  }

  Widget _card(BuildContext context) {
    final w = context.words;
    final totals = LibraryTotals(libraries);
    final counted = totals.counted;
    final dark = perchPalette(context).dark;
    if (totals.books == 0) {
      return LedgeCard(
        HomeMoment.clock,
        art: BooksOnShelf(dark, const {}),
        picture: w.serverShelfEmpty,
        words: libraries.isEmpty || counted.length == libraries.length
            ? CardWords(
                w.ownerLibraryNoBooks,
                note: libraries.isEmpty ? w.ownerLibraryNoBooksNote : null,
              )
            : CardWords(
                w.ownerLibraryCount(
                  libraries.length,
                  shownNumber(context, libraries.length),
                ),
              ),
      );
    }
    return LedgeCard(
      HomeMoment.clock,
      art: BooksOnShelf(
        dark,
        {for (final one in counted) one.id: one.books!},
        away: {
          for (final one in counted)
            if (one.troubled) one.id,
        },
      ),
      picture: w.ownerLibraryShelfPicture,
      words: CardWords(
        bookCount(context, totals.books),
        note: w.ownerLibraryFrom(
          counted.length,
          shownNumber(context, counted.length),
        ),
        since: totals.lastKnown.isEmpty
            ? null
            : [
                for (final one in totals.lastKnown)
                  w.ownerLibraryLastKnown(
                    shownNumber(context, one.books!),
                    one.name,
                  ),
              ].join('\n'),
      ),
    );
  }

  Widget _adding(BuildContext context) {
    final w = context.words;
    Json? named(String id) =>
        kinds.where((kind) => kind['id'] == id).firstOrNull;
    final managed = named('managed'), folder = named('folder');
    return SettingsGroup(
      title: w.ownerLibraryAdd,
      footer: connected ? null : w.ownerLibraryMain,
      [
        if (managed != null)
          _kind(
            context,
            managed,
            w.ownerLibraryOwn,
            w.ownerLibraryOwnNote,
            LibrarySource.own,
          ),
        if (folder != null)
          _kind(
            context,
            folder,
            w.ownerLibraryFolder,
            w.ownerLibraryFolderNote,
            LibrarySource.folder,
          ),
        for (final kind in kinds)
          if (kind != managed &&
              kind != folder &&
              (connected || kind['id'] != 'kavita'))
            _kind(
              context,
              kind,
              kind['name'] as String,
              w.ownerLibraryServerNote(kind['name'] as String),
              LibrarySource.server,
            ),
        if (!connected) _mainKavita(context),
      ],
    );
  }

  Widget _mainKavita(BuildContext context) => _source(
    context,
    'Kavita',
    context.words.ownerLibraryServerNote('Kavita'),
    const LibraryTile(LibrarySource.server, 'kavita'),
    home.busy ? null : () => _connection(context),
  );

  void _connection(BuildContext context) => unawaited(
    changes.kavita(
      context,
      connected ? page : home,
      connected,
      libraryNeed(kinds.where((kind) => kind['id'] == 'kavita').firstOrNull),
    ),
  );

  Widget _kind(
    BuildContext context,
    Json kind,
    String title,
    String note,
    LibrarySource source,
  ) => _source(
    context,
    title,
    note,
    LibraryTile(source, '${kind['id']}'.replaceFirst('wasm:', '')),
    page.busy
        ? null
        : () => unawaited(
            changes.add(
              context,
              page,
              kind,
              title: source == LibrarySource.server ? null : title,
            ),
          ),
  );

  Widget _source(
    BuildContext context,
    String title,
    String note,
    Widget tile,
    VoidCallback? add,
  ) {
    final w = context.words;
    return Semantics(
      label: '${w.ownerLibraryAddButton}, $title',
      hint: note,
      button: true,
      enabled: add != null,

      onTap: add,
      child: HeardFocus(
        child: SettingsLine(
          title,
          detail: note,
          leading: tile,
          trailing: MarketCapsule(
            w.ownerLibraryAddButton,
            add,
            fill: Tones.of(context).ink.withValues(alpha: .1),
          ),
          open: add,
        ),
      ),
    );
  }

  List<Widget> _files(BuildContext context) {
    final w = context.words;
    final targets = {
      for (final library in libraries)
        if (library.source == LibrarySource.own &&
            !library.first &&
            !library.paused)
          library.id: library.name,
    };
    final lines = [
      if (targets.isNotEmpty)
        SettingsLine(
          w.ownerLibraryWaiting,
          leading: const PlainTile(WpSymbol.cloudUp, _green),
          open: () async {
            await openPreference<void>(context, WaitingFiles(api, targets));
            if (page.mounted) await page.reload();
          },
        ),
    ];
    return [if (lines.isNotEmpty) SettingsGroup(lines)];
  }

  Widget _moving(BuildContext context) =>
      SettingsGroup(footer: context.words.ownerLibraryMoveNote, [
        SettingsLine(
          context.words.ownerLibraryMove,
          leading: const PlainTile(WpSymbol.history, _grey),
          open: () => _connection(context),
        ),
      ]);
}
