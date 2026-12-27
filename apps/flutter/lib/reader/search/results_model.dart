import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/films.dart' show VideoCard;
import '../../data/recent_searches.dart';
import '../notebook_index.dart';
import 'library_find.dart' show LibraryFound;

enum Scope { top, books, people, series, authors, notes, films }

class SearchResults {
  SearchResults(Matches hits, this.notes, bool canAsk, {this.films = const []})
    : suggestion = hits.suggestion,
      books = hits.books,
      best = hits.top ?? hits.books.firstOrNull,
      people = canAsk ? hits.people : const [],
      series = hits.groups.where((g) => g.type == GroupType.series).toList(),
      authors = hits.groups.where((g) => g.type == GroupType.author).toList();
  SearchResults.library(LibraryFound found)
    : notes = const [],
      films = const [],
      people = const [],
      suggestion = found.suggestion,
      books = found.books,
      best = found.books.firstOrNull,
      series = found.series,
      authors = found.authors;
  final CatalogBook? best;
  final String? suggestion;
  final List<CatalogBook> books;
  final List<Json> people, notes;
  final List<CollectionRef> series, authors;
  final List<VideoCard> films;
  CollectionRef? collectionFor(String term) {
    final q = term.trim().toLowerCase();
    if (q.isEmpty ||
        books.any((b) => b.title.toLowerCase() == q) ||
        best?.title.toLowerCase() == q) {
      return null;
    }
    final choices = [...authors, ...series];
    final exact = choices.where((g) => g.name.toLowerCase() == q);
    if (exact.isNotEmpty) return exact.length == 1 ? exact.first : null;
    if (q.length < 2 || best?.title.toLowerCase().contains(q) == true) {
      return null;
    }
    final prefix = choices.where(
      (g) => g.name
          .toLowerCase()
          .split(RegExp(r'\s+'))
          .any((word) => word.startsWith(q)),
    );
    return prefix.length == 1 ? prefix.first : null;
  }

  static bool belongs(CatalogBook book, CollectionRef group) =>
      group.type == GroupType.series
      ? book.seriesId == group.id
      : book.author == group.name ||
            book.writers.any((writer) => writer.name == group.name);

  List<CatalogBook> jacketsFor(CollectionRef group) {
    final seen = <String>{};
    return [?best, ...books]
        .where((book) {
          return seen.add(book.id) && belongs(book, group);
        })
        .take(3)
        .toList();
  }

  late final counts = {
    Scope.top: -1,
    Scope.books: books.length,
    Scope.people: people.length,
    Scope.series: series.length,
    Scope.authors: authors.length,
    Scope.notes: notes.length,
    Scope.films: films.length,
  }..removeWhere((_, n) => n == 0);
  bool get empty => best == null && counts.length == 1;
}

class ResultsModel extends ChangeNotifier {
  ResultsModel(
    this.browse,
    this.index,
    this.canAsk,
    this.recent, {
    this.keeps = false,
    this.films,
  }) {
    index.addListener(_project);
    unawaited(index.load(all: true));
    if (recent != null) unawaited(_history(recent!.load()));
  }
  final Browse browse;
  final NotebookIndex index;
  final bool canAsk, keeps;
  final RecentSearches? recent;
  final Future<List<VideoCard>> Function(String asked)? films;
  String query = '', shown = '';
  SearchResults? result;
  Object? error;
  Matches? _hits;
  List<VideoCard> _films = const [];
  bool _saved = false, _closed = false;
  int _version = 0;
  bool get waiting => query.isNotEmpty && result == null && error == null;

  Future<void> _history(Future<void> task) async {
    await task;
    if (!_closed) notifyListeners();
  }

  Future<void> clear() => _history(recent!.clear());
  void _project() {
    final hits = _hits;
    if (hits == null || _closed) return;
    final found = SearchResults(hits, index.visible, canAsk, films: _films);
    result = found;
    shown = query;
    if (!_saved && !found.empty && recent != null && query.length >= 2) {
      _saved = true;
      unawaited(_history(recent!.add(query)));
    }
    notifyListeners();
  }

  Future<List<VideoCard>> _filmed(String asked) async {
    try {
      return await films?.call(asked) ?? const [];
    } on Object catch (_) {
      return const [];
    }
  }

  Future<void> find(String term, {bool refresh = false}) async {
    if (_closed || (!refresh && term == query)) return;
    final run = ++_version;
    final same = query == term;
    query = term;
    _saved = false;
    _hits = null;
    error = null;
    if (!same && (!keeps || term.isEmpty)) result = null;
    index.query(query);
    if (refresh) index.reset();
    notifyListeners();
    if (term.isEmpty) return;
    final filmed = _filmed(term);
    try {
      final hits = await browse.search(
        query,
        covers: browse.api.isDisplay ? null : 3,
      );
      final watched = await filmed;
      if (_closed || run != _version) return;
      _films = watched;
      _hits = hits;
      _project();
    } on Object catch (e) {
      if (_closed || run != _version) return;
      error = e;
      if (keeps) result = null;
      notifyListeners();
    }
  }

  @override
  void dispose() {
    _closed = true;
    index.removeListener(_project);
    index.dispose();
    super.dispose();
  }
}
