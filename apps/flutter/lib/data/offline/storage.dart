import 'dart:async';
import 'dart:convert';
import 'package:collection/collection.dart';
import '../api.dart';

typedef Bucket = Map<String, String?>;
typedef Mutation = void Function(Bucket bucket);

class StorageFailure implements Exception {
  const StorageFailure();
}

abstract interface class QueueStore {
  Future<void> access(List<String> keys, Mutation change);
  Future<void> sendInTurn(String kind, Future<void> Function() work);
  void Function() listen(void Function(String key) changed);
}

String ownerKey(Uri server, String id, {required bool display}) {
  final url = server.toString().replaceFirst(RegExp(r'/+$'), '');
  return '$url.${display ? 'display' : 'reader'}.$id';
}

const same = DeepCollectionEquality();

/// A corrupt record cannot safely be replaced with an empty list. Reload
/// while holding the cross-tab lock and remove only the exact operation.
class StoredQueue {
  StoredQueue(this.store, this.key, this.valid, {this.removed});
  final QueueStore store;
  final String key;
  final bool Function(Json) valid;
  final void Function(Json)? removed;
  List<Json> _items = const [];
  List<Json> get items => _items;
  List<Json> decode(String? raw) {
    if (raw == null) return [];
    final next = (jsonDecode(raw) as List).cast<Json>();
    if (!next.every(valid)) throw const StorageFailure();
    return next;
  }

  Future<T> update<T>(T Function(List<Json> values) action) async {
    late T result;
    late List<Json> before, after;
    try {
      await store.access([key], (bucket) {
        before = decode(bucket[key]);
        after = List.of(before);
        result = action(after);
        if (!same.equals(before, after)) {
          if (!after.every(valid)) throw const StorageFailure();
          bucket[key] = after.isEmpty ? null : jsonEncode(after);
        }
      });
    } catch (_) {
      throw const StorageFailure();
    }
    if (removed != null) {
      for (final item in _items) {
        if (!after.any((v) => same.equals(v, item))) removed!(item);
      }
    }
    _items = List.unmodifiable(after);
    return result;
  }

  Future<void> refresh() => update<void>((_) {});
  Future<void> drain(Future<void> Function() send) =>
      store.sendInTurn(key.split('.').first, send);
}

Future<void> rememberOwner(QueueStore store, String? owner) async {
  try {
    await store.access(['search.recent', 'notes.lastReader'], (bucket) {
      if (owner == null || bucket['notes.lastReader'] != owner) {
        bucket['search.recent'] = null;
      }
      bucket['notes.lastReader'] = owner;
    });
  } catch (_) {
    // Do not claim or move pending notes if a preference cannot be written.
  }
}
