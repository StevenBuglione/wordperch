import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/big_letter.dart';
import '../../../ui/couch/grid.dart';
import '../../../ui/couch/side_list.dart';
import '../../collection_page.dart' show showGroup;
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../looks_again.dart';
import '../../rereads.dart';
import '../../search/library_find.dart';
import '../../shelves.dart';
import '../../watch/couch_shelf.dart';
import '../../watch/film_feed.dart';
import '../covers_once_still.dart';
import '../empty_shelf.dart';
import 'book_feed.dart';
import 'filed_groups.dart';
import 'find_entry.dart';
import 'library_find.dart';
import 'library_views.dart';
import 'look.dart';
import 'missed_shelf.dart';
import 'shelved_grid.dart';
import 'unreached.dart';

class CouchLibrary extends StatefulWidget {
  const CouchLibrary(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;

  @override
  State<CouchLibrary> createState() => _CouchLibraryState();
}

class _CouchLibraryState extends State<CouchLibrary>
    with Rereads<CouchLibrary> {
  @override
  LibrarySession get source => widget.session;
  @override
  void reread() {
    unawaited(_load());
    unawaited(session.films.look());
    for (final feed in _feeds.values) {
      feed.seen();
    }
  }

  static const _list = 360.0, _pill = 50.0;

  final _feeds = <LibraryView, BookFeed>{};
  final _films = <LibraryView, FilmFeed>{};
  final _filed = <GroupType, FiledGroups>{};
  final _side = GlobalKey<CouchSideListState>();
  final _handle = CouchGridHandle();
  final _again = FocusNode(debugLabel: 'Try again');
  final _scrolls = <LibraryView, ScrollController>{};
  LibraryContents? _contents;
  Object? _problem;
  LibraryView _view = const PartView(LibraryPart.added);
  int _request = 0;

  LibrarySession get session => widget.session;

  @override
  void initState() {
    super.initState();
    session.films.addListener(_filmsMoved);
    unawaited(session.films.look());
    unawaited(_load());
  }

  void _filmsMoved() => setState(() {
    final view = _view;
    if (view is FilmView && !FilmView.all(session.films).contains(view)) {
      _view = const PartView(LibraryPart.added);
    }
  });

  @override
  void dispose() {
    _handle.dispose();
    _again.dispose();
    session.films.removeListener(_filmsMoved);
    for (final feed in _feeds.values) {
      feed.dispose();
    }
    for (final feed in _films.values) {
      feed.dispose();
    }
    for (final scroll in _scrolls.values) {
      scroll.dispose();
    }
    super.dispose();
  }

  Future<void> _load() async {
    final now = ++_request;
    try {
      final found = await LibraryContents.load(session, _contents);
      if (!mounted || now != _request) return;
      setState(() {
        _contents = found;
        _problem = null;
        _filed.clear();
        if (!found.has(_view)) _view = const PartView(LibraryPart.added);
      });
    } on Object catch (error) {
      if (mounted && now == _request) setState(() => _problem = error);
    }
  }

  void _choose(Object view) {
    setState(() => _view = view as LibraryView);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final scroll = _scrolls[_view];
      if (mounted && (scroll?.hasClients ?? false)) {
        scroll!.position.didUpdateScrollPositionBy(0);
      }
    });
  }

  FiledGroups _rows(GroupType type) =>
      _filed[type] ??= FiledGroups(_contents!.groups(type));

  void _look(FindIn within) => findInLibrary(
    context,
    session,
    widget.open,
    within,
    before: within.whole ? const [] : _feeds[_view]?.first(24) ?? const [],
  );

  void _group(CollectionRef one) =>
      unawaited(showGroup(context, session, widget.open, one.type, one.id));

  KeyEventResult _across(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (!CouchKeys.moves(event) || !CouchKeys.sideways(key)) {
      return KeyEventResult.ignored;
    }
    if (_side.currentState?.here ?? false) return KeyEventResult.ignored;
    if (event is KeyRepeatEvent) return KeyEventResult.handled;
    final outward = Directionality.of(context) == TextDirection.rtl
        ? LogicalKeyboardKey.arrowRight
        : LogicalKeyboardKey.arrowLeft;
    if (key == outward) _side.currentState?.enter();
    return KeyEventResult.handled;
  }

  void _into() {
    if (!_handle.enter()) MissedShelf.enter(_again);
  }

  VoidCallback _retries(VoidCallback retry) => () {
    _side.currentState?.enter();
    retry();
  };

  bool _empty(LibraryContents contents) => switch (_view) {
    PartView(part: LibraryPart.series) => contents.shelf.series.isEmpty,
    PartView(part: LibraryPart.authors) => contents.shelf.authors.isEmpty,
    PartView(part: LibraryPart.collections) =>
      contents.shelf.collections.isEmpty,
    _ => false,
  };

  Widget _grid(LibraryContents contents) => switch (_view) {
    _ when _empty(contents) => MissedShelf(
      session.api,
      contents.missed(_view),
      _retries(_load),
      node: _again,
    ),
    PartView(part: LibraryPart.series) => _groups(GroupType.series),
    PartView(part: LibraryPart.authors) => _groups(GroupType.author),
    PartView(part: LibraryPart.collections) => CollectionShelf(
      session,
      contents.shelf.collections,
      widget.open,
      handle: _handle,
    ),
    FilmView(:final kind) => CouchFilmShelf(
      session,
      _films[_view] ??= FilmFeed(session.films, kind: kind),
      widget.open,
      memory: _view,
      handle: _handle,
      missed: (problem, retry) =>
          MissedShelf(session.api, problem, _retries(retry), node: _again),
    ),
    _ => FeedShelf(
      session,
      _feeds[_view] ??= LibraryContents.feed(session, _view)
        ..hidden = (() => !inView),
      widget.open,
      memory: _view,
      handle: _handle,
      missed: (problem, retry) =>
          MissedShelf(session.api, problem, _retries(retry), node: _again),
    ),
  };

  Widget _groups(GroupType type) => GroupShelf(
    session,
    _rows(type).items,
    _group,
    letters: _rows(type).letters,
    memory: _view,
    handle: _handle,
  );

  @override
  Widget build(BuildContext context) {
    final contents = _contents;
    if (contents == null) {
      return _problem == null
          ? const CouchWaiting()
          : CouchFailure(session.api, _problem!, _load);
    }
    final shelf = contents.shelf;
    return LooksAgain(
      arriving: session.offline ? null : shelf.arriving,
      shown: shelf.total,
      look: _load,
      child: shelf.total == 0
          ? EmptyShelf(session, arriving: shelf.arriving)
          : Focus(
              canRequestFocus: false,
              skipTraversal: true,
              includeSemantics: false,
              onKeyEvent: _across,
              child: _page(context, contents),
            ),
    );
  }

  static double _down(LibraryView view) =>
      view == const PartView(LibraryPart.authors) ? 34 : 24;

  Widget _page(BuildContext context, LibraryContents contents) {
    final room = MediaQuery.paddingOf(context);
    final within = LibraryContents.finds(_view);
    return Stack(
      children: [
        Positioned.fill(
          left: _list,
          child: CouchEdge(
            LogicalKeyboardKey.arrowLeft,
            also: LogicalKeyboardKey.arrowRight,
            child: CouchScroll(
              key: ValueKey(_view),
              controller: _scrolls[_view] ??= ScrollController(),
              memory: ('tv-library', _view),
              [
                SliverToBoxAdapter(
                  child: SizedBox(
                    height: room.top + _down(_view),
                    child: within == null
                        ? null
                        : FindEntry(
                            findHint(context.words, within),
                            () => _look(within),
                          ),
                  ),
                ),
                PassingRow(held: _handle.run.passing, _grid(contents)),
              ],
            ),
          ),
        ),
        Positioned(
          left: _pill,
          top: 0,
          bottom: 0,
          width: CouchSideList.widest,
          child: CouchBands(
            child: CouchSideList(
              key: _side,
              items: contents.items(context, session.films),
              chosen: _view,
              choose: _choose,
              into: _into,
              acts: {
                LibraryContents.search: () => _look(const FindIn.library()),
              },
              top: room.top + 23,
              bottom: room.bottom + 40,
              first: true,
            ),
          ),
        ),
        Positioned.fill(child: CouchBigLetter(_handle.run.letter)),
      ],
    );
  }
}
