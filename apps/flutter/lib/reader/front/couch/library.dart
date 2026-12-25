import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/grid.dart';
import '../../../ui/couch/side_list.dart';
import '../../../ui/couch/strip.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../looks_again.dart';
import '../../shelves.dart';
import '../empty_shelf.dart';
import '../groups_page.dart' show GroupSort, fileGroups;
import '../lettered_list.dart';
import 'book_feed.dart';
import 'library_views.dart';
import 'look.dart';
import 'shelved_grid.dart';

class CouchLibrary extends StatefulWidget {
  const CouchLibrary(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;

  @override
  State<CouchLibrary> createState() => _CouchLibraryState();
}

class _CouchLibraryState extends State<CouchLibrary> {
  static const _list = 360.0, _pill = 50.0, _stripUp = 56.0;

  final _feeds = <LibraryView, BookFeed>{};
  final _filed = <GroupType, List<LetteredRow<CollectionRef>>>{};
  final _side = GlobalKey<CouchSideListState>();
  final _strip = GlobalKey<CouchStripState>();
  final _handle = CouchGridHandle();
  final _scrolls = <LibraryView, ScrollController>{};
  LibraryContents? _contents;
  Object? _problem;
  LibraryView _view = const PartView(LibraryPart.added);
  int _request = 0;

  LibrarySession get session => widget.session;

  @override
  void initState() {
    super.initState();
    session.addListener(_load);
    unawaited(_load());
  }

  @override
  void dispose() {
    session.removeListener(_load);
    for (final feed in _feeds.values) {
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
      final found = await LibraryContents.load(session);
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

  List<LetteredRow<CollectionRef>> _rows(GroupType type) =>
      _filed[type] ??= fileGroups(_contents!.groups(type), GroupSort.filed);

  void _group(CollectionRef one) =>
      unawaited(showGroup(context, session, widget.open, one.type, one.id));

  KeyEventResult _across(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (!CouchKeys.moves(event) || !CouchKeys.sideways(key)) {
      return KeyEventResult.ignored;
    }
    if (_side.currentState?.here ?? false) return KeyEventResult.ignored;
    if (!_handle.focused || event is KeyRepeatEvent) {
      return KeyEventResult.handled;
    }
    final outward = Directionality.of(context) == TextDirection.rtl
        ? LogicalKeyboardKey.arrowRight
        : LogicalKeyboardKey.arrowLeft;
    if (key == outward) {
      _side.currentState?.enter();
    } else if (_lettered case final type?) {
      _strip.currentState?.enter(_letterAt(type, _handle.at));
    }
    return KeyEventResult.handled;
  }

  GroupType? get _lettered => switch (_view) {
    PartView(part: LibraryPart.series) => _worth(GroupType.series),
    PartView(part: LibraryPart.authors) => _worth(GroupType.author),
    _ => null,
  };

  GroupType? _worth(GroupType type) {
    final rows = _rows(type);
    return rows.length >= 24 &&
            rows.every((row) => row.letter != null) &&
            _letters(type).length > 3
        ? type
        : null;
  }

  List<String> _letters(GroupType type) =>
      {for (final row in _rows(type)) row.letter!}.toList();

  int _letterAt(GroupType type, int index) =>
      _letters(type).indexOf(_rows(type)[index].letter!);

  void _toLetter(GroupType type, int index) {
    final letter = _letters(type)[index];
    _handle.bring(_rows(type).indexWhere((row) => row.letter == letter));
  }

  Widget _grid(LibraryContents contents) => switch (_view) {
    PartView(part: LibraryPart.series) => _groups(GroupType.series),
    PartView(part: LibraryPart.authors) => _groups(GroupType.author),
    PartView(part: LibraryPart.collections) => CollectionShelf(
      session,
      contents.shelf.collections,
      widget.open,
      handle: _handle,
    ),
    _ => FeedShelf(
      session,
      _feeds[_view] ??= LibraryContents.feed(session, _view),
      widget.open,
      memory: _view,
      handle: _handle,
    ),
  };

  Widget _groups(GroupType type) => GroupShelf(
    session,
    [for (final row in _rows(type)) row.item],
    _group,
    memory: _view,
    handle: _handle,
  );

  @override
  Widget build(BuildContext context) {
    final contents = _contents;
    if (contents == null) {
      return _problem == null
          ? const CouchWaiting()
          : Center(child: Notice(humanError(_problem!), retry: _load));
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
    final lettered = _lettered;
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
                  child: SizedBox(height: room.top + _down(_view)),
                ),
                _grid(contents),
              ],
            ),
          ),
        ),
        Positioned(
          left: _pill,
          top: 0,
          bottom: 0,
          width: CouchSideList.wide,
          child: CouchBands(
            child: CouchSideList(
              key: _side,
              items: contents.items(context),
              chosen: _view,
              choose: _choose,
              into: _handle.enter,
              top: room.top + 23,
              bottom: room.bottom + 40,
              first: true,
            ),
          ),
        ),
        if (lettered != null)
          Positioned(
            right: 24,
            top: room.top + 24,
            bottom: _stripUp,
            width: CouchStrip.wide,
            child: CouchStrip(
              _letters(lettered),
              go: (index) => _toLetter(lettered, index),
              leave: _handle.enter,
              name: context.words.libraryLetters,
              key: _strip,
            ),
          ),
      ],
    );
  }
}
