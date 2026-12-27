import 'package:web/web.dart' as web;

import '../domain/kept_entries.dart';
import 'offline/storage_web.dart';

Future<Map<String, String>> read(List<String> keys) async {
  final found = {
    for (final k in keys)
      if (web.window.localStorage.getItem('wordperch.$k') case final String v)
        k: v,
  };
  final kept = keys.where(isKeptEntry).toList();
  if (kept.isEmpty) return found;
  await PlatformStore().access(kept, (bucket) {
    for (final key in kept) {
      if (bucket[key] case final String value) {
        found[key] = value;
      } else {
        found.remove(key);
      }
    }
  });
  return found;
}

Future<void> write(Map<String, String?> changes) async {
  final storage = web.window.localStorage;
  final kept = {
    for (final MapEntry(:key, :value) in changes.entries)
      if (isKeptEntry(key)) key: value,
  };
  for (final entry in changes.entries) {
    if (kept.containsKey(entry.key)) continue;
    final k = 'wordperch.${entry.key}', v = entry.value;
    if (v == null) {
      storage.removeItem(k);
    } else {
      storage.setItem(k, v);
    }
  }
  if (kept.isEmpty) return;
  await PlatformStore().access(
    kept.keys.toList(),
    (bucket) => bucket.addAll(kept),
  );
}
