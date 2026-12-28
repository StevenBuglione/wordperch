import 'dart:async';
import 'dart:convert';

import '../../domain/notebook/note_page.dart';
import '../../domain/wire_values.dart' show Json;
import '../offline/storage.dart';
import '../unsent_words.dart';

typedef KeptPage = ({NotePage base, Json steps, bool born});

class PageStore {
  PageStore(this.store, this.owner);
  final QueueStore? store;
  final String owner;
  late final unsentWords = switch (store) {
    final store? => UnsentWords(store, owner),
    null => null,
  };

  static String hintFor(String owner) => 'notebook.hint.$owner';
  static String indexFor(String owner) => 'notebook.unsent.$owner';
  late final _hint = hintFor(owner);
  late final _index = indexFor(owner);
  String _base(String id) => 'notebook.page.$owner.$id';
  String _steps(String id) => 'notebook.steps.$owner.$id';

  static List<String> _ids(String? raw) => switch (_decode(raw)) {
    final List<Object?> ids => ids.whereType<String>().toList(),
    _ => const [],
  };

  static Object? _decode(String? raw) {
    if (raw == null) return null;
    try {
      return jsonDecode(raw);
    } on FormatException {
      return null;
    }
  }

  Future<bool> firstTime() async {
    var first = store == null;
    try {
      await store?.access([_hint], (bucket) {
        first = bucket[_hint] == null;
        bucket[_hint] = 'seen';
      });
    } on Object catch (_) {
      return false;
    }
    return first;
  }

  Future<List<String>> unsent() async {
    var ids = const <String>[];
    try {
      await store?.access([_index], (bucket) => ids = _ids(bucket[_index]));
    } on Object catch (_) {}
    return ids;
  }

  Future<KeptPage?> read(String id) async {
    KeptPage? kept;
    try {
      await store?.access([_base(id), _steps(id)], (bucket) {
        final base = _decode(bucket[_base(id)]);
        final steps = _decode(bucket[_steps(id)]);
        if (base is Json && steps is Json) {
          kept = (
            base: NotePage.fromJson(base),
            steps: steps,
            born: steps['born'] != false,
          );
        }
      });
    } on Object catch (_) {}
    return kept;
  }

  Future<bool> keep(
    String id, {
    required NotePage? base,
    required Json steps,
  }) => _write(id, (bucket) {
    if (base != null) bucket[_base(id)] = jsonEncode(base.toJson());
    bucket[_steps(id)] = jsonEncode(steps);
    final ids = _ids(bucket[_index]);
    if (!ids.contains(id)) bucket[_index] = jsonEncode([...ids, id]);
  });

  Future<bool> clear(String id) => _write(id, (bucket) {
    bucket[_base(id)] = bucket[_steps(id)] = null;
    final ids = [
      for (final other in _ids(bucket[_index]))
        if (other != id) other,
    ];
    bucket[_index] = ids.isEmpty ? null : jsonEncode(ids);
  });

  Future<bool> _write(String id, Mutation change) async {
    final storage = store;
    if (storage == null) return true;
    try {
      await storage.access([_index, _base(id), _steps(id)], change);
      return true;
    } on Object catch (_) {
      return false;
    }
  }
}
