import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart' show FolderScan;
import '../../domain/server_libraries.dart';
import '../../ui/leave_page.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../server/list_action.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'folders.dart';
import 'library_books.dart';
import 'library_changes.dart';
import 'library_order.dart';
import 'library_words.dart';
import 'phone_style.dart';

class LibraryPage extends StatelessWidget {
  const LibraryPage(
    this.api,
    this.id,
    this.name, {
    required this.openPlugins,
    super.key,
  });
  final Api api;
  final String id, name;
  final VoidCallback openPlugins;

  @override
  Widget build(BuildContext context) => PhoneOwnerStyle(
    child: PhoneSettingsPage(name, pictured: true, [
      QuietLibraries(
        api,
        (context, quiet, again) =>
            OwnerSection(api, Operation.adminLibraries, (context, data, page) {
              final all = ServerLibrary.all(data, quiet);
              final library = all.where((one) => one.id == id).firstOrNull;
              if (library == null) return const SizedBox.shrink();
              return _Library(
                page,
                library,
                [
                  for (final one in all)
                    if (!one.first) one,
                ],
                again: again,
                openPlugins: openPlugins,
              );
            }),
      ),
    ]),
  );
}

class _Library extends StatefulWidget {
  const _Library(
    this.page,
    this.library,
    this.others, {
    required this.again,
    required this.openPlugins,
  });
  final OwnerSectionState page;
  final ServerLibrary library;
  final List<ServerLibrary> others;
  final Future<void> Function() again;
  final VoidCallback openPlugins;

  @override
  State<_Library> createState() => _LibraryState();
}

class _LibraryState extends State<_Library> {
  static const _orange = Color(0xffff8b12), _grey = Color(0xff787880);
  static const _green = Color(0xff28b856);

  bool _looking = false;
  FolderScan? _found;

  OwnerSectionState get page => widget.page;
  ServerLibrary get library => widget.library;

  Future<void> _look() async {
    if (_looking || page.busy) return;
    setState(() {
      _looking = true;
      _found = null;
    });
    final found = await scanFolder(page, library.id);
    if (!mounted) return;
    setState(() {
      _looking = false;
      _found = found;
    });
    await widget.again();
  }

  Future<void> _remove() async {
    final gone = await LibraryChanges(page.api).remove(
      context,
      page,
      library.id,
      library.name,
      note: context.words.ownerLibraryRemoveNote,
    );
    if (gone && mounted) leavePage(context);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _head(context),
        if (library.troubled)
          LibraryTrouble(
            page,
            library,
            again: widget.again,
            openPlugins: widget.openPlugins,
          ),
        if (library.holdsFiles) _scan(context),
        ..._details(context),
        if (library.canChange)
          SettingsGroup(footer: w.ownerLibraryShownNote, [
            SettingsSwitch(
              w.ownerLibraryShown,
              (on) => unawaited(
                page.send(
                  Operation.adminLibraryEnable,
                  id: library.id,
                  body: {'enabled': on},
                ),
              ),
              on: !library.paused,
              leading: const PlainTile(WpSymbol.library, _green),
            ),
          ]),
        ..._order(context),
        if (library.canChange)
          SettingsGroup(footer: w.ownerLibraryRemoveNote, [
            SettingsLine(
              w.ownerLibraryRemove,
              action: true,
              danger: true,
              open: () => unawaited(_remove()),
            ),
          ]),
      ],
    );
  }

  Widget _head(BuildContext context) {
    final w = context.words;
    final books = library.books;
    final count = books == null ? null : bookCount(context, books);
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 4, 20, 28),
      child: Column(
        children: [
          LibraryTile(library.source, library.plugin, side: 76),
          const SizedBox(height: 14),
          for (final line in [
            if (count != null)
              library.troubled ? w.ownerLibraryBooksThen(count) : count,
            if (library.paused) w.ownerLibraryPaused,
            librarySourceWords(w, library),
          ])
            Text(
              line,
              textAlign: TextAlign.center,
              style: type(
                15,
                tracking: -.15,
                height: 1.34,
                color: Tones.of(context).secondary,
              ),
            ),
        ],
      ),
    );
  }

  Widget _scan(BuildContext context) {
    final w = context.words;
    final found = _found;
    final more = [if (found != null) ...scanWords(w, found).skip(1)];
    return SettingsGroup([
      ListAction(
        _looking ? w.ownerLibraryLooking : w.ownerLibraryLook,
        Icons.refresh,
        _looking ? null : () => unawaited(_look()),
      ),
      if (found != null)
        Semantics(
          liveRegion: true,
          child: SettingsLine(
            scanWords(w, found).first,
            detail: more.isEmpty ? null : more.join('\n'),
          ),
        ),
    ]);
  }

  List<Widget> _details(BuildContext context) {
    final w = context.words;
    final server = library.source == LibrarySource.server;
    final lines = [
      if (library.holdsFiles)
        SettingsLine(
          w.ownerLibraryCorrect,
          leading: const PlainTile(WpSymbol.edit, _orange),
          open: () => unawaited(
            openPreference<void>(context, LibraryBooks(page.api, library.id)),
          ),
        ),
      if (library.accounts)
        SettingsLine(
          w.ownerLibraryAccounts,
          value: shownNumber(context, library.linked),
          leading: const LiveTile(ServerPlace.people),
        ),
      if (library.location.isNotEmpty)
        SelectionArea(
          child: SettingsLine(
            server ? w.ownerLibraryAddress : w.ownerLibraryDirectory,
            value: library.location,
            leading: PlainTile(server ? WpSymbol.link : WpSymbol.folder, _grey),
          ),
        ),
    ];
    return [if (lines.isNotEmpty) SettingsGroup(lines)];
  }

  List<Widget> _order(BuildContext context) {
    final w = context.words;
    final others = widget.others;
    final at = others.indexWhere((one) => one.id == library.id);
    if (at < 0 || others.length < 2) return const [];
    void move(int to) => unawaited(moveLibrary(page, others, at, to));
    return [
      SettingsGroup([
        if (at > 0)
          ListAction(w.adminMoveUp, Icons.arrow_upward, () => move(at - 1)),
        if (at + 1 < others.length)
          ListAction(w.adminMoveDown, Icons.arrow_downward, () => move(at + 1)),
      ]),
    ];
  }
}
