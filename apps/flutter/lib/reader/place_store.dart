import 'dart:async';

import 'package:flutter/foundation.dart';

import '../data/bookmarks.dart';
import '../domain/print_layout.dart';
import 'reading_session.dart';

class Places extends ChangeNotifier {
  Places(this.store) {
    unawaited(refresh());
  }
  final Bookmarks store;
  List<Bookmark> items = [];
  Object? error;
  bool busy = false, _closed = false;
  Bookmark? here(ReadingSession r) =>
      items.where((b) => b.href == r.href && b.offset == r.offset).firstOrNull;
  List<(int, Bookmark)> ordered(List<String> chapters) {
    final index = {for (final (i, href) in chapters.indexed) href: i};
    return [for (final mark in items) (index[mark.href] ?? -1, mark)]..sort(
      (a, b) => a.$1 == b.$1
          ? a.$2.offset.compareTo(b.$2.offset)
          : a.$1.compareTo(b.$1),
    );
  }

  Future<void> refresh() => _run(() async {
    items = await store.list();
  });
  Future<void> togglePage(List<Bookmark> existing, PageMark location) =>
      _run(() async {
        if (existing.isNotEmpty) {
          for (final item in existing) {
            await store.remove(item);
            items.remove(item);
          }
        } else {
          final saved = await store.addExcerpt(
            location.href,
            location.offset,
            location.excerpt,
          );
          items = [...items, saved];
        }
      });
  Future<void> toggle(ReadingSession r) async {
    if (busy) return;
    final mark = here(r);
    final href = r.href, at = r.offset, text = r.text;
    await _run(() async {
      if (mark == null) {
        final saved = await store.add(href, at, text);
        items = [...items, saved];
      } else {
        await store.remove(mark);
        items.remove(mark);
      }
    });
  }

  Future<void> remove(Bookmark mark) => _run(() async {
    await store.remove(mark);
    items = [
      for (final item in items)
        if (item.id != mark.id) item,
    ];
  });

  Future<bool> keep(String href, int offset, String text) async {
    bool kept() => items.any((b) => b.href == href && b.offset == offset);
    if (kept()) return true;
    await _run(() async {
      items = [...items, await store.add(href, offset, text)];
    });
    return kept();
  }

  Future<void> _run(Future<void> Function() fn) async {
    if (busy || _closed) return;
    error = null;
    busy = true;
    notifyListeners();
    try {
      await fn();
    } on Object catch (e) {
      error = e;
    } finally {
      busy = false;
      if (!_closed) notifyListeners();
    }
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
