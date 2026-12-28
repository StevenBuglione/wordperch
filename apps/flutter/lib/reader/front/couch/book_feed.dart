import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../domain/letter_steps.dart';
import '../../../domain/placed_pages.dart';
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
  final String sort;
  var _pages = _fresh();
  Object? problem;
  LetterSteps? letters;
  int _run = 0, _wanted = 0;
  bool _busy = false, _closed = false;
  late bool _lettered = sort == 'title';

  static const _ahead = 140, _behind = 48, _sight = 30;
  static const _unknown = {400, 422};
  static PlacedPages<CatalogBook> _fresh() => PlacedPages((book) => book.id);

  int get count => _pages.count;
  bool get empty => _pages.isEmpty;
  bool get waiting => empty && !_pages.ended && problem == null;
  Iterable<CatalogBook> first(int most) =>
      Iterable.generate(count < most ? count : most, at).nonNulls;
  CatalogBook? at(int index) => _pages.at(index);
  CatalogBook? Function(int index) get shown => _pages.at;

  void reached(int index) {
    _wanted = index;
    if (!empty) problem = null;
    unawaited(_fill());
  }

  bool Function()? hidden;
  bool _late = false;
  void refresh() {
    _late = session.quietly && (hidden?.call() ?? false);
    if (!_late) unawaited(_again());
  }

  void seen() {
    if (_late) refresh();
  }

  void retry() {
    problem = null;
    unawaited(_fill());
  }

  Future<ShelfPage> _page(PageAsk ask) async {
    final jumps = ask.cursor == null && ask.at != null;
    final asks = _lettered && !jumps && ask.cursor == null;
    try {
      return await session.catalog.page(
        cursor: ask.cursor,
        status: status,
        sort: sort,
        genre: genre,
        letters: asks,
        at: jumps ? ask.at : null,
      );
    } on ApiFailure catch (failure) {
      if (!asks || !_unknown.contains(failure.status)) rethrow;
      _lettered = false;
      return _page(ask);
    }
  }

  void _tell() {
    if (!_closed) notifyListeners();
  }

  Future<void> _fill() async {
    if (_busy || _closed || problem != null) return;
    _busy = true;
    final run = _run;
    try {
      while (true) {
        final ask = _pages.wants(_wanted, ahead: _ahead, behind: _behind);
        if (ask == null) return;
        final page = await _page(ask);
        if (_closed || run != _run) return;
        letters = _take(_pages, ask, page) ?? letters;
        _tell();
      }
    } on Object catch (error) {
      if (run == _run) problem = error;
      _tell();
    } finally {
      if (run == _run) _busy = false;
    }
  }

  LetterSteps? _take(
    PlacedPages<CatalogBook> pages,
    PageAsk ask,
    ShelfPage page,
  ) {
    if (ask.at == null && ask.cursor == null) {
      pages
        ..total = page.total
        ..placed = page.letters != null && page.total != null;
    }
    pages.put(ask, page.books, page.cursor);
    return pages.placed ? page.letters : null;
  }

  Future<void> _again() async {
    final run = ++_run;
    final fresh = _fresh();
    LetterSteps? marks;
    _busy = true;
    try {
      while (true) {
        final ask = fresh.placed
            ? fresh.wants(_wanted, ahead: _sight, behind: _sight)
            : fresh.wants(0, ahead: _pages.held);
        if (ask == null) break;
        final page = await _page(ask);
        if (_closed || run != _run) return;
        marks = _take(fresh, ask, page) ?? marks;
      }
      _pages = fresh;
      letters = marks;
      problem = null;
    } on Object catch (error) {
      if (run == _run && empty) problem = error;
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
