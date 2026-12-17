import 'package:wordperch_playground/data/offline/storage.dart';

class MemoryStore implements QueueStore {
  final data = <String, String?>{};
  bool denied = false;
  @override
  Future<void> access(List<String> keys, Mutation change) async {
    if (denied) throw const StorageFailure();
    final bucket = {for (final key in keys) key: data[key]};
    change(bucket);
    data.addAll(bucket);
  }

  @override
  Future<void> sendInTurn(String kind, Future<void> Function() work) => work();
  @override
  void Function() listen(void Function(String key) changed) => () {};
}
