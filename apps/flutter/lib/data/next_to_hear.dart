import 'api.dart';
import 'catalog.dart';

Future<CatalogBook?> nextToHear(Api api, String book) async {
  final found = await api.get(Operation.readerNextIssue, path: {'id': book});
  final next = found['book'] as Json?;
  if (next == null || (found['skipped'] as List? ?? const []).isNotEmpty) {
    return null;
  }
  final shown = CatalogBook.fromJson(next), copy = shown.recording;
  return copy == null || !copy.playable || (copy.percent ?? 0) >= 100
      ? null
      : shown;
}
