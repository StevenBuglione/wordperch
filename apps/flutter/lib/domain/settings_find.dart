import 'account_rules.dart';

String searchable(String words) => withoutAccents(words.trim().toLowerCase());

List<String> _parts(String words) => searchable(words)
    .split(RegExp(r'[^\p{L}\p{N}]+', unicode: true))
    .where((w) => w != '')
    .toList();

int? settingRank(String asked, String name, String others) {
  final wanted = _parts(asked);
  if (wanted.isEmpty) return null;
  final own = _parts(name), more = _parts(others);
  bool among(List<String> words, String part) =>
      words.any((word) => word.startsWith(part));
  if (!wanted.every((part) => among(own, part) || among(more, part))) {
    return null;
  }
  if (searchable(name).startsWith(searchable(asked))) return 0;
  return wanted.every((part) => among(own, part)) ? 1 : 2;
}

List<T> rankedSettings<T>(
  String asked,
  Iterable<T> all,
  ({String name, String others}) Function(T one) words,
) {
  final ranks = <(int, int, T)>[];
  for (final (i, one) in all.indexed) {
    final (:name, :others) = words(one);
    if (settingRank(asked, name, others) case final rank?) {
      ranks.add((rank, i, one));
    }
  }
  ranks.sort((a, b) => a.$1 != b.$1 ? a.$1 - b.$1 : a.$2 - b.$2);
  return [for (final (_, _, one) in ranks) one];
}
