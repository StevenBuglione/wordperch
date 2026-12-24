import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/marketplace.dart';
import '../../domain/server_libraries.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../market/part.dart';
import '../market/parts.dart';
import '../server/list_action.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import 'common.dart';
import 'folders.dart';

class LibraryTile extends StatelessWidget {
  const LibraryTile(
    this.source,
    this.plugin, {
    this.side = ListMeasure.tile,
    super.key,
  });
  final LibrarySource source;
  final String plugin;
  final double side;

  static const _own = Color(0xffff8b12), _folder = Color(0xff3979ea);
  static const _added = Color(0xff28b856);

  @override
  Widget build(BuildContext context) => switch (source) {
    LibrarySource.own => PlainTile(WpSymbol.library, _own, side: side),
    LibrarySource.folder => PlainTile(WpSymbol.folder, _folder, side: side),
    LibrarySource.added => PlainTile(WpSymbol.people, _added, side: side),
    LibrarySource.server => MarketIcon(
      plugin.replaceFirst('wordperch-', ''),
      side: side,
    ),
  };
}

String librarySourceWords(ReaderStrings w, ServerLibrary library) =>
    switch (library.source) {
      LibrarySource.own => w.ownerLibraryOwn,
      LibrarySource.folder => w.ownerLibraryFolderAbout,
      LibrarySource.added => w.ownerLibraryAddedAbout,
      LibrarySource.server => w.ownerLibraryServerNote(library.kind),
    };

String bookCount(BuildContext context, int books) =>
    context.words.adminLibraryBooks(books, shownNumber(context, books));

String shownNumber(BuildContext context, int number) =>
    MaterialLocalizations.of(context).formatDecimal(number);

class QuietLibraries extends StatefulWidget {
  const QuietLibraries(this.api, this.builder, {super.key});
  final Api api;
  final Widget Function(
    BuildContext context,
    Set<String> quiet,
    Future<void> Function() again,
  )
  builder;

  @override
  State<QuietLibraries> createState() => _QuietLibrariesState();
}

class _QuietLibrariesState extends State<QuietLibraries>
    with KeepsFresh<QuietLibraries> {
  Set<String> _quiet = const {};

  @override
  void initState() {
    super.initState();
    unawaited(look());
  }

  @override
  Future<void> look() async {
    try {
      final alerts = await widget.api.get(Operation.serverAlerts);
      if (mounted) setState(() => _quiet = quietLibraries(alerts));
    } on Object {
      return;
    }
  }

  @override
  Widget build(BuildContext context) => widget.builder(context, _quiet, look);
}

class LibraryTrouble extends StatelessWidget {
  const LibraryTrouble(
    this.page,
    this.library, {
    required this.again,
    required this.openPlugins,
    super.key,
  });
  final OwnerSectionState page;
  final ServerLibrary library;
  final Future<void> Function() again;
  final VoidCallback openPlugins;

  bool get _files => library.source != LibrarySource.server;

  Future<void> _retry() async {
    if (_files) {
      await scanFolder(page, library.id);
    } else {
      await page.reload();
    }
    await again();
  }

  Future<void> _bring(BuildContext context) async {
    if (await addPart(context, page.api, library.need)) await page.reload();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final need = library.need;
    final (title, note) = switch (library.health) {
      LibraryHealth.pluginAway => (partState(w, need!), w.libraryPluginNote),
      LibraryHealth.quiet => (
        w.careLibrarySilent(library.name),
        w.ownerLibraryQuietNote,
      ),
      _ when _files => (
        w.ownerLibraryUnreadable(library.name),
        w.ownerLibraryUnreadableNote,
      ),
      _ => (w.ownerLibraryUnwell(library.name), w.ownerLibraryUnwellNote),
    };
    return SettingsGroup([
      SettingsLine(
        title,
        detail: note,
        leading: const LiveTile(ServerPlace.problems),
      ),
      ListSteps([
        if (library.health == LibraryHealth.pluginAway)
          (
            words: need!.off
                ? w.marketTurnOn
                : need.missing
                ? w.marketInstall
                : w.partOpen,
            run: page.busy ? null : () => unawaited(_bring(context)),
          )
        else ...[
          (
            words: w.commonTryAgain,
            run: page.busy ? null : () => unawaited(_retry()),
          ),
          if (library.health == LibraryHealth.unwell && !_files)
            (words: w.ownerLibrarySeePlugins, run: openPlugins),
        ],
      ]),
    ]);
  }
}
