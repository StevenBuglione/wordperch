import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../data/films.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/keypad.dart';
import '../../../ui/couch/resume_key.dart';
import '../../../ui/tones.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../rereads.dart';
import '../../search/library_find.dart';
import '../../search/results_model.dart';
import '../../shelves.dart';
import '../../tv_typing.dart';
import '../../watch/open.dart';
import '../../watch/words.dart';
import '../library_shelf.dart' show NamedShelf;
import '../parts.dart' show bookCount;
import 'search_field.dart';
import 'search_found.dart';
import 'search_start.dart';
import 'shelf_page.dart' show openCouchShelf;
import 'unreached.dart';

void findInLibrary(
  BuildContext context,
  LibrarySession session,
  BookAction open,
  FindIn within, {
  Iterable<CatalogBook> before = const [],
}) => unawaited(
  showPage<void>(
    context,
    CouchLibraryFind(session, open, within, before: before),
  ),
);

class CouchLibraryFind extends StatefulWidget {
  const CouchLibraryFind(
    this.session,
    this.open,
    this.within, {
    this.before = const [],
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final FindIn within;
  final Iterable<CatalogBook> before;

  @override
  State<CouchLibraryFind> createState() => _CouchLibraryFindState();
}

class _CouchLibraryFindState extends State<CouchLibraryFind>
    with Rereads<CouchLibraryFind> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() => _find.refresh();

  static const _left = 518.0, _right = 20.0;

  final _scroll = ScrollController();
  late final _find = LibraryFind(session, within: widget.within, list: _scroll);
  final _keypad = GlobalKey<CouchKeypadState>();
  final _editor = GlobalKey<EditableTextState>();
  final _results = GlobalKey<CouchFoundState>();
  final _found = FocusScopeNode(debugLabel: 'Library results');

  LibrarySession get session => widget.session;

  @override
  void dispose() {
    _find.dispose();
    _found.dispose();
    _scroll.dispose();
    super.dispose();
  }

  void _write(String letters) {
    final before = _find.input.text;
    if (letters == ' ' && (before.isEmpty || before.endsWith(' '))) return;
    _find.type('$before$letters');
  }

  void _erase() =>
      _find.type(_find.input.text.characters.skipLast(1).toString());

  void _outside(String value) {
    if (_found.hasFocus) _keypad.currentState?.enter();
    _find.type(value);
  }

  void _complete(String whole) {
    _keypad.currentState?.enter();
    _find.type(whole, now: true);
  }

  void _group(CollectionRef one) =>
      unawaited(showGroup(context, session, widget.open, one.type, one.id));

  void _shelf(NamedShelf one) => openCouchShelf(
    context,
    session,
    widget.open,
    one.id,
    one.name,
    list: one.list,
  );

  void _film(VideoCard one) =>
      unawaited(openFilm(context, session, one, widget.open));

  void _back() {
    if (_found.hasFocus) {
      _keypad.currentState?.enter();
    } else {
      _find.clear();
    }
  }

  KeyEventResult _across(FocusNode _, KeyEvent event) {
    if (ResumeKey.plays(event.logicalKey)) return KeyEventResult.handled;
    if (!CouchKeys.moves(event) || !CouchKeys.sideways(event.logicalKey)) {
      return KeyEventResult.ignored;
    }
    final again = event is KeyRepeatEvent;
    final right = event.logicalKey == LogicalKeyboardKey.arrowRight;
    if (_found.hasFocus) {
      if (!right && !again) _keypad.currentState?.enter();
      return KeyEventResult.handled;
    }
    if (!right) return KeyEventResult.ignored;
    if (!again && !(_results.currentState?.enter() ?? false)) {
      enterFound(_found);
    }
    return KeyEventResult.handled;
  }

  Widget _side(BuildContext context) => switch (_find) {
    LibraryFind(:final problem?) => Center(
      child: CouchFailure(session.api, problem, _find.refresh),
    ),
    LibraryFind(:final found?) => _cards(SearchResults.library(found), found),
    _ when widget.before.isEmpty => CouchStart(
      session,
      widget.open,
      recent: const [],
      search: _complete,
    ),
    _ => _cards(
      SearchResults.library(LibraryFound('', books: [...widget.before])),
      null,
    ),
  };

  String? _heading(LibraryFound? found) {
    final words = context.words;
    return switch (_find.within) {
      FindIn(whole: true) => null,
      FindIn(group: GroupType.series) => words.librarySeries,
      FindIn(group: GroupType.author) => words.libraryAuthors,
      FindIn(named: true) => words.libraryCollections,
      FindIn(filmed: true) => filmsTitle(words, session.films),
      _ => bookCount(context, found?.count ?? 0),
    };
  }

  ({String label, VoidCallback run})? _wider(LibraryFound? found) =>
      switch (found?.elsewhere) {
        final more? when more > 0 => (
          label: context.words.findInWholeLibrary(more),
          run: _find.widen,
        ),
        _ => null,
      };

  Widget _cards(SearchResults hits, LibraryFound? found) => CouchFound(
    session,
    widget.open,
    hits,
    found?.term ?? '',
    heading: _heading(found),
    shelves: found?.collections ?? const [],
    shelf: _shelf,
    films: found?.films ?? const [],
    film: _film,
    near: _find.more,
    nothing: found == null || _find.within.whole || found.elsewhere == 0
        ? null
        : findNothing(context.words, _find, found.term),
    wider: _wider(found),
    scroll: _scroll,
    group: _group,
    complete: _complete,
    key: _results,
  );

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: Tones.of(context).canvas,
    body: ListenableBuilder(
      listenable: Listenable.merge([_find.input, _found]),
      builder: (context, child) => PopScope(
        canPop: _find.input.text.isEmpty && !_found.hasFocus,
        onPopInvokedWithResult: (popped, _) {
          if (!popped) _back();
        },
        child: child!,
      ),
      child: Builder(builder: _page),
    ),
  );

  Widget _page(BuildContext context) {
    final words = context.words;
    final top = MediaQuery.paddingOf(context).top;
    final hint = findHint(words, widget.within);
    return TypesInto(
      _editor,
      label: hint,
      child: Focus(
        canRequestFocus: false,
        skipTraversal: true,
        includeSemantics: false,
        onKeyEvent: _across,
        child: Stack(
          children: [
            Positioned(
              left: _left,
              right: _right,
              top: 0,
              bottom: 0,
              child: FocusScope(
                node: _found,
                child: CouchEdge(
                  LogicalKeyboardKey.arrowLeft,
                  also: LogicalKeyboardKey.arrowRight,
                  child: ListenableBuilder(
                    listenable: _find,
                    builder: (context, _) => _side(context),
                  ),
                ),
              ),
            ),
            Positioned(
              left: 84,
              right: 84,
              top: top + 14,
              child: SearchField(
                _find.input,
                _editor,
                _outside,
                scroll: _scroll,
                hint: hint,
              ),
            ),
            Positioned(
              left: 78,
              top: top + 130,
              child: CouchBands(child: _keys(context, words)),
            ),
            if (session.tv?.phone case final phone?)
              Positioned(
                left: 80,
                top: top + 690,
                width: 430,
                child: PhoneOffer(phone),
              ),
          ],
        ),
      ),
    );
  }

  Widget _keys(BuildContext context, ReaderStrings words) => CouchKeypad(
    key: _keypad,
    write: _write,
    erase: _erase,
    clear: _find.clear,
    words: (
      space: words.tvSearchSpace,
      erase: words.tvSearchDelete,
      clear: words.tvSearchClear,
    ),
    extra: Localizations.localeOf(context).languageCode == 'es' ? 'ñ' : '',
  );
}
