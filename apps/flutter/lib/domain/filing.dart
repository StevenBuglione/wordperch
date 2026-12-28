String plainName(String name) => name
    .toLowerCase()
    .replaceAll(_silent, '')
    .replaceAllMapped(_accented, (one) => _plain[one[0]]!)
    .replaceAll(_between, ' ')
    .trim();

String filedTitle(String title) {
  final plain = plainName(title);
  return (plain.isEmpty ? title.trim() : plain).replaceFirst(_article, '');
}

String letterOf(String filed) {
  final plain = plainName(filed);
  return plain.startsWith(_letter) ? plain[0].toUpperCase() : '#';
}

int lettersInOrder(String a, String b) => a == b
    ? 0
    : a == '#'
    ? 1
    : b == '#'
    ? -1
    : a.compareTo(b);

int titlesInOrder(String a, String b) =>
    filedInOrder(filedTitle(a), filedTitle(b), a, b);

int filedInOrder(String filedA, String filedB, String a, String b) {
  final letter = lettersInOrder(letterOf(filedA), letterOf(filedB));
  if (letter != 0) return letter;
  final name = filedA.compareTo(filedB);
  return name != 0 ? name : a.toLowerCase().compareTo(b.toLowerCase());
}

final _silent = RegExp(r"[\p{M}'’`]", unicode: true);
final _between = RegExp(r'[^\p{L}\p{N}]+', unicode: true);
final _article = RegExp(r'^(the|an|a) (?=.)');
final _letter = RegExp('[a-z]');
final _accented = RegExp('[${_plain.keys.join()}]');

const _spellings = {
  'a': 'àáâãäåāăą',
  'ae': 'æ',
  'c': 'çćĉċč',
  'd': 'ðďđ',
  'e': 'èéêëēĕėęě',
  'g': 'ĝğġģ',
  'h': 'ĥħ',
  'i': 'ìíîïĩīĭįı',
  'j': 'ĵ',
  'k': 'ķ',
  'l': 'ĺļľł',
  'n': 'ñńņň',
  'o': 'òóôõöøōŏő',
  'oe': 'œ',
  'r': 'ŕŗř',
  's': 'śŝşš',
  'ss': 'ß',
  't': 'ţť',
  'th': 'þ',
  'u': 'ùúûüũūŭůűų',
  'w': 'ŵ',
  'y': 'ýÿŷ',
  'z': 'źżž',
};

final _plain = {
  for (final MapEntry(key: plain, value: spelled) in _spellings.entries)
    for (final letter in spelled.split('')) letter: plain,
};
