import 'dart:async';
import 'dart:io';

import '../native_settings.dart' as host;
import 'storage.dart';

bool get available => Platform.isIOS || Platform.isAndroid;

class _Serial {
  Future<void> tail = Future.value();
  Future<void> run(Future<void> Function() next) {
    final result = tail.then((_) => next());
    tail = result.catchError((Object _) {});
    return result;
  }
}

class PlatformStore implements QueueStore {
  static final _local = _Serial();
  static final _network = <String, _Serial>{};
  @override
  Future<void> access(List<String> keys, Mutation change) => _local.run(
    () async {
      final saved = await host.read(keys);
      final bucket = <String, String?>{...saved};
      change(bucket);
      final delta = {
        for (final key in keys)
          if (saved[key] != bucket[key]) key: bucket[key],
      };
      if (delta.isEmpty) return;
      await host.write(delta);
      final check = await host.read(keys);
      if (keys.any((k) => check[k] != bucket[k])) throw const StorageFailure();
    },
  );
  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) =>
      (_network[kind] ??= _Serial()).run(work);
  @override
  void Function() listen(void Function(String key) changed) => () {};
}
