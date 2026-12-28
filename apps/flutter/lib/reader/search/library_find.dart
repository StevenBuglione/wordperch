import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/films.dart';
import '../../domain/filing.dart';
import '../../domain/search_words.dart';
import '../front/library_shelf.dart' show LibraryShelf, NamedShelf;
import '../i18n/language.dart';
import '../library_session.dart';

class FindIn {
  const FindIn.library()
    : status = 'all',
      genre = null,
      shelf = null,
      books = null,
      shown = null,
      whole = true;
  const FindIn.films()
    : status = 'films',
      genre = null,
      shelf = null,
      books = null,
      shown = null,
      whole = false;
  const FindIn.shelf(this.status, {this.genre, this.shelf, this.shown})
    : books = null,
      whole = false;
  const FindIn.books(List<CatalogBook> this.books)
    : status = 'all',
      genre = null,
      shelf = null,
      shown = null,
      whole = false;
  final String status;
  final String? genre, shelf;
  final List<CatalogBook>? books, shown;
  final bool whole;

  GroupType? get group => switch (status) {
    'series' => GroupType.series,
    'authors' => GroupType.author,
    _ => null,
  };
  bool get onDevice => status == 'saved';
  bool get filmed => status == 'films';
  bool get named => _named.contains(status);
  static const _named = {'lists', 'shelves', 'collections'};

  bool holds(CatalogBook book) => switch (status) {
    'all' when shelf != null => shown?.any((one) => one.id == book.id) ?? false,
    'all' || 'saved' => genre == null && shelf == null,
    'listening' => book.recording != null,
    _ => book.status == status,
  };

  @override
  bool operator ==(Object other) =>
      other is FindIn &&
      other.whole == whole &&
      other.status == status &&
      identical(other.books, books) &&
      other.genre == genre &&
      other.shelf == shelf;
  @override
  int get hashCode => Object.hash(whole, status, genre, shelf, books);
}

String findHint(ReaderStrings words, FindIn within) => within.whole
    ? words.librarySearchYourLibrary
    : within.group == GroupType.series
    ? words.tvFindSeries
    : within.group == GroupType.author
    ? words.tvFindAuthor
    : within.named
    ? words.findTheseCollections
    : within.filmed
    ? words.findTheseFilms
    : words.findTheseBooks;

String? findPlace(ReaderStrings words, FindIn within) =>
    switch (within.status) {
      'reading' => words.libraryFilterReading,
      'unread' => words.libraryUnreadShort,
      'finished' => words.libraryFilterFinished,
      'listening' => words.libraryFilterListening,
      'lists' => words.libraryFilterLists,
      'shelves' => words.libraryFilterShelves,
      'collections' => words.libraryCollections,
      'series' => words.librarySeries,
      'authors' => words.libraryAuthors,
      _ => within.genre,
    };

String findNothing(ReaderStrings words, LibraryFind find, String term) {
  if (find.within.whole || find.found?.elsewhere == 0) {
    return words.librarySearchNoMatchesFor(term);
  }
  return switch (findPlace(words, find.within)) {
    final place? => words.findNothingIn(place, term),
    null => words.findNothingHere(term),
  };
}

class LibraryFound {
  const LibraryFound(
    this.term, {
    this.books = const [],
    this.authors = const [],
    this.series = const [],
    this.collections = const [],
    this.films = const [],
    this.count,
    this.cursor,
    this.suggestion,
    this.elsewhere,
    this.kept = false,
  });
  final String term;
  final List<CatalogBook> books;
  final List<CollectionRef> authors, series;
  final List<NamedShelf> collections;
  final List<VideoCard> films;
  final int? count, elsewhere;
  final String? cursor, suggestion;
  final bool kept;

  bool get empty =>
      books.isEmpty &&
      authors.isEmpty &&
      series.isEmpty &&
      collections.isEmpty &&
      films.isEmpty;

  LibraryFound and(ShelfPage page) {
    final known = {for (final book in books) book.id};
    return LibraryFound(
      term,
      books: [...books, ...page.books.where((book) => known.add(book.id))],
      authors: authors,
      series: series,
      collections: collections,
      films: films,
      count: count,
      cursor: page.books.isEmpty || page.cursor == cursor ? null : page.cursor,
      suggestion: suggestion,
      kept: kept,
    );
  }
}

class LibraryFind extends ChangeNotifier {
  LibraryFind(this.session, {FindIn within = const FindIn.library(), this.list})
    : _within = within;
  final LibrarySession session;
  final ScrollController? list;

  static const rests = Duration(milliseconds: 150), longest = 100;

  final input = TextEditingController();
  FindIn _within;
  LibraryFound? _found;
  Object? _problem;
  Future<List<NamedShelf>>? _shelves;
  Timer? _wait;
  String _term = '';
  double _place = 0;
  int _run = 0;
  bool _adding = false, _closed = false, _wide = false;

  FindIn get within => _wide ? const FindIn.library() : _within;
  String get term => _term;
  bool get searching => _term.isNotEmpty;
  bool get waiting => searching && _found == null && _problem == null;
  LibraryFound? get found => _found;
  Object? get problem => _problem;

  void look(FindIn within) {
    if (within == _within) return;
    _within = within;
    _wide = false;
    _found = null;
    if (searching) _ask();
  }

  void widen() {
    if (within.whole) return;
    _wide = true;
    _found = null;
    if (searching) _ask();
  }

  void type(String raw, {bool now = false}) {
    _wait?.cancel();
    final value = raw.characters.take(longest).toString();
    if (value != input.text) {
      input.value = TextEditingValue(
        text: value,
        selection: TextSelection.collapsed(offset: value.length),
      );
    }
    final next = value.trim();
    if (next == _term) return;
    if (next.isEmpty || now) return _seek(next);
    _wait = Timer(rests, () => _seek(next));
  }

  void clear() => type('', now: true);

  bool end() {
    if (input.text.isEmpty) return false;
    clear();
    return true;
  }

  void refresh() {
    _shelves = null;
    if (searching) _ask();
  }

  void _seek(String next) {
    final began = !searching;
    _term = next;
    if (next.isEmpty) {
      _run++;
      _wide = false;
      _found = null;
      _problem = null;
      notifyListeners();
      return _return();
    }
    final scroll = list;
    if (scroll != null && scroll.hasClients) {
      if (began) _place = scroll.offset;
      scroll.jumpTo(0);
    }
    _ask();
  }

  void _return() {
    final place = _place;
    _place = 0;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final scroll = list;
      if (_closed || searching || scroll == null || !scroll.hasClients) return;
      scroll.jumpTo(math.min(place, scroll.position.maxScrollExtent));
    });
  }

  void _ask() {
    _problem = null;
    _adding = false;
    notifyListeners();
    unawaited(_answer(++_run));
  }

  bool _late(int run) => _closed || run != _run;

  Future<void> _answer(int run) async {
    final asked = _term;
    try {
      final found = await _find(asked);
      if (_late(run)) return;
      _found = found.empty ? await _beyond(asked, found) : found;
      if (_late(run)) return;
    } on Object catch (error) {
      if (_late(run)) return;
      _found = null;
      _problem = error;
    }
    notifyListeners();
  }

  Future<LibraryFound> _beyond(String asked, LibraryFound found) async {
    if (within.whole || session.offline) return found;
    try {
      final page = await session.catalog.page(query: asked, sort: 'title');
      return LibraryFound(asked, elsewhere: page.total, kept: found.kept);
    } on Object catch (_) {
      return found;
    }
  }

  Future<LibraryFound> _find(String asked) async {
    if (within.books case final books?) {
      return _matching(asked, books, away: false);
    }
    if (within.onDevice) return _fromDevice(asked, away: false);
    if (session.offline) return _fromDevice(asked, away: true);
    try {
      return await _fromServer(asked);
    } on Object catch (_) {
      final kept = await _kept();
      if (kept.isEmpty) rethrow;
      return _matching(asked, kept, away: true);
    }
  }

  Future<(A, B, C, D)> _together<A, B, C, D>(
    (Future<A>, Future<B>, Future<C>, Future<D>) asked,
  ) async {
    try {
      return await asked.wait;
    } on ParallelWaitError<
      Object?,
      (AsyncError?, AsyncError?, AsyncError?, AsyncError?)
    > catch (failed) {
      final (first, second, third, fourth) = failed.errors;
      final cause = (first ?? second ?? third ?? fourth)!;
      Error.throwWithStackTrace(cause.error, cause.stackTrace);
    }
  }

  Future<LibraryFound> _fromServer(String asked) async {
    if (within.filmed) {
      return LibraryFound(asked, films: await session.films.find(asked));
    }
    if (within.named) {
      return LibraryFound(asked, collections: await _named(asked));
    }
    if (within.group case final type?) {
      return _groups(asked, await session.browse.search(asked), only: type);
    }
    if (!within.whole) {
      final page = await _page(asked);
      return _books(asked, page);
    }
    final (hits, page, named, films) = await _together((
      session.browse.search(asked, covers: 3),
      _page(asked),
      _quietly(_named(asked)),
      _films(asked),
    ));
    final books = _books(asked, page), groups = _groups(asked, hits);
    return LibraryFound(
      asked,
      books: books.books,
      count: books.count,
      cursor: books.cursor,
      authors: groups.authors,
      series: groups.series,
      collections: named,
      films: films,
      suggestion: hits.suggestion,
    );
  }

  LibraryFound _groups(String asked, Matches hits, {GroupType? only}) {
    List<CollectionRef> of(GroupType type) => [
      if (only == null || only == type)
        ...hits.groups.where((one) => one.type == type),
    ];
    return LibraryFound(
      asked,
      authors: of(GroupType.author),
      series: of(GroupType.series),
    );
  }

  LibraryFound _books(String asked, ShelfPage page) => LibraryFound(
    asked,
    books: page.books,
    count: page.total,
    cursor: page.cursor,
  );

  Future<ShelfPage> _page(String asked, [String? cursor]) =>
      session.catalog.page(
        query: asked,
        cursor: cursor,
        status: within.status,
        genre: within.genre,
        shelf: within.shelf,
        sort: 'title',
      );

  Future<List<NamedShelf>> _named(String asked) async {
    final all = await (_shelves ??= LibraryShelf.named(session));
    return [
      for (final one in all)
        if (switch (within.status) {
          'lists' => one.list,
          'shelves' => !one.list,
          _ => true,
        })
          if (wordsFind(asked, [one.name])) one,
    ];
  }

  Future<List<NamedShelf>> _quietly(Future<List<NamedShelf>> asked) async {
    try {
      return await asked;
    } on Object catch (_) {
      _shelves = null;
      return const [];
    }
  }

  Future<List<VideoCard>> _films(String asked) async {
    try {
      return await session.films.find(asked);
    } on Object catch (_) {
      return const [];
    }
  }

  Future<List<CatalogBook>> _kept() async {
    final downloads = session.downloads;
    if (downloads == null || session.api.isDisplay) return const [];
    return [
      for (final one in await downloads.items())
        if (!one.automatic) one.book,
    ];
  }

  Future<LibraryFound> _fromDevice(String asked, {required bool away}) async =>
      _matching(asked, await _kept(), away: away);

  LibraryFound _matching(
    String asked,
    List<CatalogBook> kept, {
    required bool away,
  }) {
    final books = [
      for (final book in kept)
        if (within.holds(book))
          if (wordsFind(asked, [
            book.title,
            book.author,
            for (final writer in book.writers) writer.name,
            book.series,
          ]))
            book,
    ]..sort((a, b) => titlesInOrder(a.title, b.title));
    return LibraryFound(asked, books: books, count: books.length, kept: away);
  }

  Future<void> more() async {
    final known = _found, run = _run;
    if (_adding || known == null || known.cursor == null) return;
    _adding = true;
    try {
      final page = await _page(known.term, known.cursor);
      if (_late(run)) return;
      _found = known.and(page);
      notifyListeners();
    } on ApiFailure catch (_) {
    } finally {
      if (!_late(run)) _adding = false;
    }
  }

  @override
  void dispose() {
    _closed = true;
    _wait?.cancel();
    input.dispose();
    super.dispose();
  }
}
