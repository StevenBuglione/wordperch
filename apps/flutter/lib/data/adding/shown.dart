import '../offline/storage.dart';

class ShownArrivals {
  ShownArrivals(this.store, String owner) : _key = 'adding.shown.$owner';
  static const most = 12;
  final QueueStore? store;
  final String _key;
  List<String> _groups = const [];

  bool has(String group) => _groups.contains(group);

  int older(String one, String other) =>
      _groups.indexOf(other) - _groups.indexOf(one);

  Future<void> load() => _change((groups) => groups);

  Future<void> show(String group) =>
      _change((groups) => [group, ...groups.where((g) => g != group)]);

  Future<void> hide(Iterable<String> gone) =>
      _change((groups) => [...groups.where((g) => !gone.contains(g))]);

  Future<void> _change(List<String> Function(List<String>) change) async {
    _groups = change(_groups).take(most).toList();
    final storage = store;
    if (storage == null) return;
    try {
      await storage.access([_key], (bucket) {
        final kept = (bucket[_key] ?? '').split('\n').where((g) => g != '');
        _groups = change(kept.toList()).take(most).toList();
        bucket[_key] = _groups.isEmpty ? null : _groups.join('\n');
      });
    } on Object catch (_) {}
  }
}
