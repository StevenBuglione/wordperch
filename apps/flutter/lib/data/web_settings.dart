import 'package:web/web.dart' as web;

Future<Map<String, String>> read(List<String> keys) async => {
  for (final k in keys)
    if (web.window.localStorage.getItem('wordperch.$k') case final String v)
      k: v,
};
Future<void> write(Map<String, String?> changes) async {
  final storage = web.window.localStorage;
  for (final entry in changes.entries) {
    final k = 'wordperch.${entry.key}', v = entry.value;
    if (v == null) {
      storage.removeItem(k);
    } else {
      storage.setItem(k, v);
    }
  }
}
