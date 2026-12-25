import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../kit.dart';
import '../../../ui/couch/pills.dart';
import '../../../ui/glass_menu.dart';
import '../../collection_page.dart' show showGroup;
import '../../components.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../looks_again.dart';
import '../../shelves.dart';
import '../empty_shelf.dart';
import '../groups_page.dart' show GroupSort, fileGroups;
import '../library_shelf.dart';
import '../parts.dart';
import 'book_feed.dart';
import 'feed_grid.dart' show bookSorts;
import 'groups.dart' show groupSorts;
import 'look.dart';
import 'shelved_grid.dart';
import 'told.dart';

enum LibraryView { all, reading, series, authors, collections, finished }

class CouchLibrary extends StatefulWidget {
  const CouchLibrary(this.session, this.open, {super.key});
  final LibrarySession session;
  final BookAction open;

  @override
  State<CouchLibrary> createState() => _CouchLibraryState();
}

class _CouchLibraryState extends State<CouchLibrary> {
  static const _everyGroup = 1 << 20;
  static const _pillsUp = 30.0, _toTold = 24.0, _toGrid = 64.0;

  final _feeds = <LibraryView, BookFeed>{};
  final _sorts = <GroupType, GroupSort>{};
  final _filed = <GroupType, List<CollectionRef>>{};
  final _told = Told();
  final _scroll = ScrollController();
  LibraryShelf? _shelf;
  Object? _problem;
  LibraryView _view = LibraryView.all;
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
    _told.dispose();
    _scroll.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    final now = ++_request;
    try {
      final found = await LibraryShelf.load(
        session,
        'added',
        rows: _everyGroup,
      );
      if (!mounted || now != _request) return;
      setState(() {
        _shelf = found;
        _problem = null;
        _filed.clear();
        if (!_views(found).contains(_view)) _view = LibraryView.all;
      });
    } on Object catch (error) {
      if (mounted && now == _request) setState(() => _problem = error);
    }
  }

  static List<LibraryView> _views(LibraryShelf shelf) => [
    LibraryView.all,
    if (shelf.tiles.containsKey('reading')) LibraryView.reading,
    if (shelf.series.isNotEmpty) LibraryView.series,
    if (shelf.authors.isNotEmpty) LibraryView.authors,
    if (shelf.collections.isNotEmpty) LibraryView.collections,
    if (shelf.tiles.containsKey('finished')) LibraryView.finished,
  ];

  static String _name(ReaderStrings words, LibraryView view) => switch (view) {
    LibraryView.all => words.libraryFilterAll,
    LibraryView.reading => words.libraryFilterReading,
    LibraryView.series => words.librarySeries,
    LibraryView.authors => words.libraryAuthors,
    LibraryView.collections => words.libraryCollections,
    LibraryView.finished => words.libraryFilterFinished,
  };

  BookFeed _feed(LibraryView view) => _feeds[view] ??= BookFeed(
    session,
    status: view == LibraryView.all ? 'all' : view.name,
  );

  List<CollectionRef> _groups(GroupType type) => _filed[type] ??= [
    for (final row in fileGroups(
      type == GroupType.series ? _shelf!.series : _shelf!.authors,
      _sorts[type] ?? GroupSort.filed,
    ))
      row.item,
  ];

  void _group(CollectionRef one) =>
      unawaited(showGroup(context, session, widget.open, one.type, one.id));

  String _count(BuildContext context, LibraryShelf shelf) {
    String among(int count) =>
        context.words.libraryOnYourShelf(grouped(context, count));
    return switch (_view) {
      LibraryView.all => bookCount(context, shelf.total),
      LibraryView.reading || LibraryView.finished => bookCount(
        context,
        shelf.tiles[_view.name]!.count,
      ),
      LibraryView.series => among(shelf.series.length),
      LibraryView.authors => among(shelf.authors.length),
      LibraryView.collections => among(shelf.collections.length),
    };
  }

  CouchPillEnd? _sort(BuildContext context) {
    switch (_view) {
      case LibraryView.collections:
        return null;
      case LibraryView.series || LibraryView.authors:
        final type = _view == LibraryView.series
            ? GroupType.series
            : GroupType.author;
        return _menu(
          context,
          groupSorts(context, type),
          _sorts[type] ?? GroupSort.filed,
          (next) => setState(() {
            _sorts[type] = next;
            _filed.remove(type);
          }),
        );
      case LibraryView.all || LibraryView.reading || LibraryView.finished:
        final feed = _feed(_view);
        return _menu(
          context,
          bookSorts(context),
          feed.sort,
          (next) => setState(() => feed.arrange(next)),
        );
    }
  }

  static CouchPillEnd _menu<T>(
    BuildContext context,
    Map<T, String> choices,
    T now,
    ValueChanged<T> choose,
  ) => (
    name: context.words.librarySortMenu,
    value: choices[now]!,
    icon: Icons.swap_vert,
    run: (button) async {
      final chosen = await showGlassMenu<T>(
        button,
        dismiss: context.words.commonClose,
        width: 420,
        items: [
          for (final MapEntry(:key, :value) in choices.entries)
            GlassMenuItem(key, value, null, checked: key == now),
        ],
      );
      if (chosen != null && button.mounted) choose(chosen);
    },
  );

  Widget _grid(BuildContext context, LibraryShelf shelf) {
    final above = ToldLine.room(context);
    return switch (_view) {
      LibraryView.all ||
      LibraryView.reading ||
      LibraryView.finished => FeedShelf(
        session,
        _feed(_view),
        widget.open,
        told: _told,
        roomAbove: above,
        key: ValueKey(_view),
      ),
      LibraryView.series => GroupShelf(
        session,
        _groups(GroupType.series),
        _group,
        memory: _view,
        told: _told,
        roomAbove: above,
        key: ValueKey(_view),
      ),
      LibraryView.authors => GroupShelf(
        session,
        _groups(GroupType.author),
        _group,
        memory: _view,
        told: _told,
        roomAbove: above,
        key: ValueKey(_view),
      ),
      LibraryView.collections => CollectionShelf(
        session,
        shelf.collections,
        widget.open,
        told: _told,
        roomAbove: above,
        key: ValueKey(_view),
      ),
    };
  }

  @override
  Widget build(BuildContext context) {
    final shelf = _shelf;
    if (shelf == null) {
      return _problem == null
          ? const CouchWaiting()
          : Center(child: Notice(humanError(_problem!), retry: _load));
    }
    return LooksAgain(
      arriving: session.offline ? null : shelf.arriving,
      shown: shelf.total,
      look: _load,
      child: shelf.total == 0
          ? EmptyShelf(session, arriving: shelf.arriving)
          : _page(context, shelf),
    );
  }

  Widget _page(BuildContext context, LibraryShelf shelf) {
    final words = context.words;
    final views = _views(shelf);
    final top = MediaQuery.paddingOf(context).top - _pillsUp;
    final pills = CouchPills.room(context);
    return Stack(
      children: [
        CouchScroll(controller: _scroll, memory: 'tv-library', [
          SliverPadding(
            padding: EdgeInsets.only(top: top),
            sliver: SliverToBoxAdapter(
              child: CouchPills(
                names: [for (final view in views) _name(words, view)],
                chosen: views.indexOf(_view),
                choose: (index) => setState(() => _view = views[index]),
                end: _sort(context),
                first: true,
              ),
            ),
          ),
          SliverToBoxAdapter(
            child: SizedBox(height: ToldLine.tall(context) + _toGrid),
          ),
          _grid(context, shelf),
        ]),
        Positioned.fill(
          child: IgnorePointer(
            child: ToldLine(
              _told,
              _scroll,
              top: top + pills + _toTold - CouchPills.grow,
              rest: _count(context, shelf),
            ),
          ),
        ),
      ],
    );
  }
}
