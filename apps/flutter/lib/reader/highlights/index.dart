import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/highlights.dart';

enum HighlightWhen {
  any(null),
  week(7),
  month(30),
  year(365);

  const HighlightWhen(this.days);
  final int? days;
}

class HighlightIndex extends ChangeNotifier {
  HighlightIndex(this.repo, {int? epoch})
    : now = epoch ?? DateTime.now().millisecondsSinceEpoch ~/ 1000;
  final Highlights repo;
  final int now;
  String query = '';
  String? book, tag;
  HighlightWhen period = HighlightWhen.any;
  HighlightFilter get filter => HighlightFilter(
    words: query,
    book: book,
    tag: tag,
    from: period.days == null ? null : now - period.days! * 86400,
  );
  bool get filtered => filter.query.isNotEmpty;
  final rows = <Json>[];
  final _seen = <String>{};
  List<Json> books = [];
  List<String> tags = [];
  int? total;
  Object? error;
  bool loading = false;
  String? next;
  Timer? _timer;
  int _version = 0;
  bool _closed = false;

  void clear() {
    book = tag = null;
    period = HighlightWhen.any;
    query = '';
    reset();
  }

  void search(String text) {
    if (text.trim() == query) return;
    query = text.trim();
    reset(delay: true);
  }

  void reset({bool delay = false}) {
    if (_closed) return;
    _timer?.cancel();
    _version++;
    loading = true;
    next = null;
    total = null;
    error = null;
    rows.clear();
    _seen.clear();
    notifyListeners();
    if (delay) {
      _timer = Timer(const Duration(milliseconds: 250), () => _fetch(null));
    } else {
      unawaited(_fetch(null));
    }
  }

  Future<void> renew() async {
    if (_closed || rows.isEmpty) return reset();
    if (loading) return;
    final current = _version, wanted = rows.length;
    final fresh = <String, Json>{};
    String? token;
    try {
      do {
        final page = await repo.page(filter, token);
        if (_closed || current != _version || loading) return;
        if (token == null) {
          books = page.books;
          tags = page.tags;
          total = page.total;
        }
        for (final row in page.rows) {
          fresh[row['id'] as String] = row;
        }
        token = token == page.cursor ? null : page.cursor;
      } while (token != null && fresh.length < wanted);
    } on Object catch (_) {
      return;
    }
    rows
      ..clear()
      ..addAll(fresh.values);
    _seen
      ..clear()
      ..addAll(fresh.keys);
    next = token;
    error = null;
    notifyListeners();
  }

  Future<void> more() async {
    if (loading || _closed || next == null) return;
    loading = true;
    error = null;
    notifyListeners();
    await _fetch(next);
  }

  Future<void> _fetch(String? token) async {
    final current = _version;
    try {
      final page = await repo.page(filter, token);
      if (_closed || current != _version) return;
      if (token == null &&
          (page.books.isNotEmpty || books.isEmpty || !filtered)) {
        books = page.books;
        tags = page.tags;
      }
      for (final row in page.rows) {
        if (_seen.add(row['id'] as String)) rows.add(row);
      }
      total = page.total;
      next = token == page.cursor ? null : page.cursor;
    } on Object catch (e) {
      if (!_closed && current == _version) error = e;
    } finally {
      if (!_closed && current == _version) {
        loading = false;
        notifyListeners();
      }
    }
  }

  @override
  void dispose() {
    _closed = true;
    _timer?.cancel();
    super.dispose();
  }
}
