import 'dart:math' as math;

class LoadedPages<T> {
  LoadedPages(this.id);

  final String Function(T) id;
  final items = <T>[];
  final _places = <String, int>{};
  final _pages = <_LoadedPage>[];

  int get length => _pages.length;

  String? cursorOf(int page) => _pages[page].cursor;

  LoadedPages<T> copy() {
    final other = LoadedPages<T>(id);
    for (final page in _pages) {
      other._pages.add(_LoadedPage(page.cursor, [...page.ids], page.start));
    }
    other.items.addAll(items);
    other._places.addAll(_places);
    return other;
  }

  void clear() {
    items.clear();
    _places.clear();
    _pages.clear();
  }

  void add(String? cursor, List<T> more) {
    final start = items.length;
    for (final item in more) {
      if (_places.containsKey(id(item))) continue;
      _places[id(item)] = items.length;
      items.add(item);
    }
    _pages.add(_LoadedPage(cursor, more.map(id).toList(), start));
  }

  void age() {
    for (final page in _pages) {
      page.aged = true;
    }
  }

  int? agedBetween(double top, double bottom) {
    final first = (top.clamp(0, 1) * items.length).floor();
    final last = (bottom.clamp(0, 1) * items.length).ceil();
    for (var i = 0; i < _pages.length; i++) {
      final end = i + 1 < _pages.length ? _pages[i + 1].start : items.length;
      if (_pages[i].aged &&
          math.max(first, _pages[i].start) < math.min(last, end)) {
        return i;
      }
    }
    return null;
  }

  bool renew(int page, List<T> fresh) {
    final held = _pages[page];
    if (fresh.length != held.ids.length) return false;
    for (final (i, item) in fresh.indexed) {
      if (id(item) != held.ids[i]) return false;
    }
    for (final item in fresh) {
      items[_places[id(item)]!] = item;
    }
    held.aged = false;
    return true;
  }
}

class _LoadedPage {
  _LoadedPage(this.cursor, this.ids, this.start);
  final String? cursor;
  final List<String> ids;
  final int start;
  bool aged = false;
}
