import 'offline/storage.dart';

/// Kotlin stores one newline-separated history on the device. Read the owner
/// in the same transaction so a stale tab cannot update another reader's list.
class RecentSearches {
  RecentSearches(this.store, this.owner);
  final QueueStore? store;
  final String owner;
  static const _key = 'search.recent';
  List<String> _items = const [];
  List<String> get items => _items;
  Future<void> load() => _change();
  Future<void> clear() => _change(reset: true);
  Future<void> add(String term) => _change(term: term.trim());

  Future<void> _change({bool reset = false, String? term}) async {
    if (term != null && (term.length < 2 || term.contains(RegExp(r'[\r\n]')))) {
      return;
    }
    List<String> update(List<String> old) {
      if (reset) return const [];
      if (term == null) return old;
      return [
        term,
        ...old.where((q) => !term.toLowerCase().startsWith(q.toLowerCase())),
      ].take(8).toList();
    }

    final storage = store;
    if (storage == null) {
      _items = update(_items);
      return;
    }
    try {
      await storage.access(['notes.lastReader', _key], (bucket) {
        if (bucket['notes.lastReader'] != owner) {
          _items = const [];
          return;
        }
        final raw = bucket[_key] ?? '';
        _items = update(
          raw.split('\n').where((q) => q.trim().isNotEmpty).take(8).toList(),
        );
        if (reset || term != null) {
          bucket[_key] = _items.isEmpty ? null : _items.join('\n');
        }
      });
    } catch (_) {
      // Device preferences can be denied. Search itself is still usable.
      _items = update(_items);
    }
  }
}
