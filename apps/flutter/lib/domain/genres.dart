String? genreOf(Iterable<String> raw) {
  for (final one in raw) {
    for (final part in one.split(_between).reversed) {
      if (_named(part) case final name?) return name;
    }
  }
  return null;
}

final _between = RegExp(r'\s*(?:/|>|;|\||--|—)\s*');
final _spaces = RegExp(r'\s+');
final _digit = RegExp(r'\d');
final _letter = RegExp(r'\p{L}', unicode: true);
final _odd = RegExp(r'[:=_#@<()\[\]\\]');

const _longest = 28;
const _empty = {
  'fiction',
  'nonfiction',
  'non-fiction',
  'general',
  'genre',
  'genres',
  'tag',
  'tags',
  'unknown',
  'other',
  'book',
  'books',
  'ebook',
  'ebooks',
  'epub',
  'novel',
  'novels',
  'literature',
  'adult',
  'english',
};

String? _named(String raw) {
  final name = raw
      .trim()
      .replaceAll(_spaces, ' ')
      .replaceAll(RegExp(r'[.,]+$'), '');
  if (name.length < 3 || name.length > _longest) return null;
  if (_digit.hasMatch(name) || _odd.hasMatch(name)) return null;
  if (!_letter.hasMatch(name) || name.contains(', ')) return null;
  if (_empty.contains(name.toLowerCase())) return null;
  final plain = name == name.toUpperCase() ? name.toLowerCase() : name;
  return plain[0].toUpperCase() + plain.substring(1);
}
