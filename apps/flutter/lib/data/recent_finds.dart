import 'dart:convert';

import 'package:flutter/foundation.dart';

import 'browse.dart';
import 'catalog.dart';
import 'offline/storage.dart';

enum FindKind { book, author, series }

@immutable
class RecentFind {
  const RecentFind(this.kind, this.id, this.name, this.covers);

  RecentFind.book(CatalogBook book)
    : kind = FindKind.book,
      id = book.id,
      name = book.title,
      covers = [CoverRef.of(book)];

  RecentFind.group(CollectionRef group)
    : kind = group.type == GroupType.author ? FindKind.author : FindKind.series,
      id = group.id,
      name = group.name,
      covers = group.covers.take(3).toList();

  static RecentFind? read(String line) {
    try {
      final row = jsonDecode(line) as Map<String, dynamic>;
      return RecentFind(
        FindKind.values.byName(row['kind'] as String),
        row['id'] as String,
        row['name'] as String,
        [
          for (final cover in row['covers'] as List<dynamic>)
            if (cover case {'id': final String id, 'title': final String title})
              CoverRef(
                id: id,
                title: title,
                author: cover['author'] as String?,
                named: cover['named'] != false,
                drawn: cover['drawn'] == true,
              ),
        ],
      );
    } on Object catch (_) {
      return null;
    }
  }

  final FindKind kind;
  final String id, name;
  final List<CoverRef> covers;

  bool same(RecentFind other) => kind == other.kind && id == other.id;

  String write() => jsonEncode({
    'kind': kind.name,
    'id': id,
    'name': name,
    'covers': [
      for (final cover in covers)
        {
          'id': cover.id,
          'title': cover.title,
          'author': ?cover.author,
          if (!cover.named) 'named': false,
          if (cover.drawn) 'drawn': true,
        },
    ],
  });
}

class RecentFinds extends ChangeNotifier {
  RecentFinds(this.store, this.owner);
  final QueueStore? store;
  final String owner;
  static const _key = 'search.found', most = 8;
  List<RecentFind> _items = const [];
  bool _closed = false;
  List<RecentFind> get items => _items;

  Future<void> load() => _change((old) => old);
  Future<void> clear() => _change((_) => const []);
  Future<void> add(RecentFind find) => _change(
    (old) => [find, ...old.where((one) => !one.same(find))].take(most).toList(),
  );

  Future<void> _change(
    List<RecentFind> Function(List<RecentFind> old) update,
  ) async {
    final storage = store;
    if (storage == null) {
      _items = update(_items);
    } else {
      try {
        await storage.access(['notes.lastReader', _key], (bucket) {
          if (bucket['notes.lastReader'] != owner) {
            _items = const [];
            return;
          }
          final old = [
            for (final line in (bucket[_key] ?? '').split('\n'))
              ?RecentFind.read(line),
          ];
          _items = update(old);
          bucket[_key] = _items.isEmpty
              ? null
              : _items.map((find) => find.write()).join('\n');
        });
      } on Object catch (_) {
        _items = update(_items);
      }
    }
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
