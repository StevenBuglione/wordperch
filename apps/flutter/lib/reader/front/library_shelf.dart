import 'dart:math' as math;

import '../../data/api.dart';
import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' as wire;
import '../../data/arrival.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/offline/saved_copy.dart';
import '../library_session.dart';

typedef ShelfTile = ({int count, List<CoverRef> books});
typedef NamedShelf = ({
  String id,
  String name,
  int? count,
  List<CoverRef> books,
  bool list,
});

class LibraryShelf {
  const LibraryShelf({
    required this.newest,
    required this.total,
    required this.syncing,
    this.tiles = const {},
    this.series = const [],
    this.authors = const [],
    this.collections = const [],
    this.arriving,
    this.partial = false,
    this.away,
    this.missed = const {},
    this.first,
  });
  final ShelfPage? first;
  final List<CatalogBook> newest;
  final int total;
  final Json? syncing;
  final Map<String, ShelfTile> tiles;
  final List<CollectionRef> series, authors;
  final List<NamedShelf> collections;
  final Arrival? arriving;
  final bool partial;
  final Object? away;
  final Map<String, Object> missed;

  static const few = 8, states = ['reading', 'unread', 'finished'];
  static const _asked = ['finished', 'listening'];
  static const _grid = 18, _stacks = 12, _rows = 3;
  bool get isSmall => total < few;

  LibraryShelf waitingFor(Arrival? late) => LibraryShelf(
    newest: newest,
    total: total,
    syncing: syncing,
    tiles: tiles,
    series: series,
    authors: authors,
    collections: collections,
    arriving: late,
    partial: partial,
    first: first,
  );

  LibraryShelf keeping(LibraryShelf? before) {
    final late = {...missed};
    T kept<T>(String part, T now, T? was, bool Function(T was) holds) {
      if (was == null || !late.containsKey(part) || !holds(was)) return now;
      late.remove(part);
      return was;
    }

    ShelfTile? tile(String state) =>
        kept(state, null, before?.tiles[state], (one) => one != null);
    return LibraryShelf(
      newest: newest,
      total: total,
      syncing: syncing,
      tiles: {...tiles, for (final state in _asked) state: ?tile(state)},
      series: kept('series', series, before?.series, (all) => all.isNotEmpty),
      authors: kept(
        'authors',
        authors,
        before?.authors,
        (all) => all.isNotEmpty,
      ),
      collections: kept(
        'collections',
        collections,
        before?.collections,
        (all) => all.isNotEmpty,
      ),
      arriving: arriving,
      partial: partial,
      away: away,
      missed: late,
      first: first,
    );
  }

  static int count(ShelfPage page) =>
      page.total ?? page.counts['all'] ?? page.books.length;

  static Future<LibraryShelf> load(
    LibrarySession session,
    String sort, {
    void Function(LibraryShelf shelf)? early,
    int rows = _rows,
  }) async {
    final kept = await _kept(session);
    final ShelfPage page;
    try {
      page = await session.catalog.page(sort: sort);
    } on Object catch (error) {
      if (kept.isEmpty) rethrow;
      return LibraryShelf(
        newest: [for (final entry in kept) entry.book],
        total: kept.length,
        syncing: null,
        away: error,
      );
    }
    if (page.arriving case final late?) {
      final found = LibraryShelf(
        newest: page.books.take(_grid).toList(),
        total: count(page),
        syncing: page.syncing,
        arriving: late,
        partial: page.books.isNotEmpty,
        first: page,
      );
      if (page.books.isEmpty) return found;
      early?.call(found);
    }
    final missed = <String, Object>{};
    void Function(Object) misses(String part) =>
        (error) => missed[part] = error;
    final (tiles, series, authors, collections) = await (
      _tiles(
        session,
        [...states, if (page.counts.containsKey('listening')) 'listening'],
        kept,
        misses,
      ),
      _quietly(
        session.browse.index(GroupType.series, covers: 3),
        misses('series'),
      ),
      _quietly(
        session.browse.index(GroupType.author, covers: 3),
        misses('authors'),
      ),
      _quietly(named(session, misses('collections')), misses('collections')),
    ).wait;
    return LibraryShelf(
      newest: page.books.take(_grid).toList(),
      total: count(page),
      syncing: page.syncing,
      arriving: page.arriving,
      tiles: tiles,
      series: seriesFirst(
        series ?? const [],
      ).take(math.max(rows, _stacks)).toList(),
      authors: authorsFirst(authors ?? const []).take(rows).toList(),
      collections: (collections ?? const []).take(rows).toList(),
      missed: missed,
      first: page,
    );
  }

  static List<CollectionRef> seriesFirst(List<CollectionRef> all) {
    int place(CollectionRef one) => switch (one.status) {
      'reading' => 0,
      _ when one.read > 0 && one.read < (one.count ?? 0) => 1,
      'finished' => 3,
      _ => 2,
    };
    return _ordered(all, (a, b) => place(a).compareTo(place(b)));
  }

  static List<CollectionRef> authorsFirst(List<CollectionRef> all) {
    int place(CollectionRef one) => one.status == 'reading' ? 0 : 1;
    return _ordered(all, (a, b) {
      final now = place(a).compareTo(place(b));
      return now == 0 ? (b.count ?? 0).compareTo(a.count ?? 0) : now;
    });
  }

  static List<CollectionRef> _ordered(
    List<CollectionRef> all,
    int Function(CollectionRef a, CollectionRef b) compare,
  ) {
    final rows = all.indexed.toList()
      ..sort((a, b) {
        final way = compare(a.$2, b.$2);
        return way == 0 ? a.$1.compareTo(b.$1) : way;
      });
    return [for (final (_, one) in rows) one];
  }

  static Future<T?> _quietly<T>(
    Future<T> request, [
    void Function(Object error)? missed,
  ]) async {
    try {
      return await request;
    } on Exception catch (error) {
      if (!_answered(error)) missed?.call(error);
      return null;
    }
  }

  static bool _answered(Object error) =>
      error is ApiFailure &&
      error.status ~/ 100 == 4 &&
      !const {401, 408, 429}.contains(error.status);

  static Future<Map<String, ShelfTile>> _tiles(
    LibrarySession session,
    List<String> states,
    List<SavedEntry> kept,
    void Function(Object) Function(String part) misses,
  ) async {
    final pages = await Future.wait([
      for (final state in states)
        _quietly(session.catalog.page(status: state), misses(state)),
    ]);
    return {
      for (final (i, state) in states.indexed)
        if (pages[i] case final page? when page.books.isNotEmpty)
          state: (
            count: page.total ?? page.books.length,
            books: page.books.take(3).map(CoverRef.of).toList(),
          ),
      if (kept.isNotEmpty)
        'saved': (
          count: kept.length,
          books: [for (final entry in kept.take(3)) CoverRef.of(entry.book)],
        ),
    };
  }

  static Future<List<SavedEntry>> _kept(LibrarySession session) async {
    final books = session.downloads?.books;
    if (books == null || session.api.isDisplay) return const [];
    return [
      for (final entry in await _quietly(books.list()) ?? const <SavedEntry>[])
        if (!entry.automatic) entry,
    ]..sort((a, b) => b.date.compareTo(a.date));
  }

  static Future<List<NamedShelf>> named(
    LibrarySession session, [
    void Function(Object error)? missed,
  ]) async {
    final asked = _quietly(session.shelves.lists(), missed);
    final shelves = await ApiCalls(session.api).readerShelves(covers: 3);
    final lists = await asked;
    return [
      for (final wire.ReaderShelf shelf in [
        ...?shelves.mine,
        ...?shelves.shared,
      ])
        (
          id: shelf.id,
          name: shelf.name_,
          count: shelf.books,
          books: [...?shelf.covers?.map(CoverRef.wire)],
          list: false,
        ),
      for (final row in lists ?? const <Json>[])
        (
          id: providerId(row['id']),
          name: row['title'] as String,
          count: row['count'] as int?,
          books: const [],
          list: true,
        ),
    ];
  }
}
