import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../domain/letter_steps.dart';
import '../../../domain/loaded_pages.dart';
import '../../library_session.dart';

class BookFeed extends ChangeNotifier {
  BookFeed(
    this.session, {
    this.status = 'all',
    this.sort = 'added',
    this.genre,
  }) {
    session.addListener(refresh);
    unawaited(_fill());
  }
  final LibrarySession session;
  final String status;
  final String? genre;
  String sort;
  final _pages = LoadedPages<CatalogBook>((book) => book.id);
  Object? problem;
  int? total;
  Json? syncing;
  String? _cursor;
  int _run = 0, _wanted = 0;
  bool _busy = false, _ended = false, _closed = false;

  static const _ahead = 140;

  List<CatalogBook> get books => _pages.items;
  int get count => _ended ? books.length : total ?? books.length;
  LetterSteps? get letters => null;
  bool get waiting => books.isEmpty && !_ended && problem == null;
  CatalogBook? at(int index) => index < books.length ? books[index] : null;

  void reached(int index) {
    _wanted = index;
    unawaited(_fill());
  }

  void arrange(String next) {
    if (next == sort) return;
    sort = next;
    _wanted = 0;
    unawaited(_again(clears: true));
  }

  void refresh() => unawaited(_again());
  void retry() {
    problem = null;
    unawaited(_fill());
  }

  Future<ShelfPage> _page(String? cursor) => session.catalog.page(
    cursor: cursor,
    status: status,
    sort: sort,
    genre: genre,
  );

  void _tell() {
    if (!_closed) notifyListeners();
  }

  Future<void> _fill() async {
    if (_busy || _ended || _closed || problem != null) return;
    _busy = true;
    final run = _run;
    try {
      while (!_ended && books.length < _wanted + _ahead) {
        final from = _cursor;
        final page = await _page(from);
        if (_closed || run != _run) return;
        _take(from, page);
        _tell();
      }
    } on Object catch (error) {
      if (run == _run) problem = error;
      _tell();
    } finally {
      if (run == _run) _busy = false;
    }
  }

  void _take(String? from, ShelfPage page) {
    _pages.add(from, page.books);
    if (from == null) {
      total = page.total;
      syncing = page.syncing;
    }
    _cursor = page.cursor;
    _ended = page.books.isEmpty || page.cursor == null || page.cursor == from;
  }

  Future<void> _again({bool clears = false}) async {
    final run = ++_run;
    final held = books.length;
    _busy = true;
    if (clears) {
      _pages.clear();
      _ended = false;
      total = null;
      _tell();
    }
    try {
      final fresh = <(String?, ShelfPage)>[];
      String? next;
      var read = 0;
      do {
        final page = await _page(next);
        if (_closed || run != _run) return;
        fresh.add((next, page));
        read += page.books.length;
        if (page.books.isEmpty || page.cursor == next) break;
        next = page.cursor;
      } while (next != null && !clears && read < held);
      _pages.clear();
      _ended = false;
      for (final (from, page) in fresh) {
        _take(from, page);
      }
      problem = null;
    } on Object catch (error) {
      if (run == _run && books.isEmpty) problem = error;
    } finally {
      if (run == _run) {
        _busy = false;
        _tell();
        unawaited(_fill());
      }
    }
  }

  @override
  void dispose() {
    _closed = true;
    session.removeListener(refresh);
    super.dispose();
  }
}
