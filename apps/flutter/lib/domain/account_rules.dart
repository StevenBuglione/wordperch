final _username = RegExp(r'^[A-Za-z0-9._-]{3,64}$');

bool validUsername(String name) => _username.hasMatch(name);

const _plain = {
  'a': 'àáâãäåāăą',
  'ae': 'æ',
  'c': 'çćč',
  'd': 'ďđð',
  'e': 'èéêëēėęě',
  'g': 'ğ',
  'i': 'ìíîïīįı',
  'l': 'ł',
  'n': 'ñńň',
  'o': 'òóôõöøō',
  'oe': 'œ',
  'r': 'ř',
  's': 'śšş',
  'ss': 'ß',
  't': 'ťţ',
  'u': 'ùúûüūůű',
  'y': 'ýÿ',
  'z': 'źżž',
};

String withoutAccents(String lowerCase) {
  var plain = lowerCase;
  for (final MapEntry(key: letter, value: accented) in _plain.entries) {
    plain = plain.replaceAll(RegExp('[$accented]'), letter);
  }
  return plain;
}

String suggestedUsername(String name) {
  final plain = withoutAccents(name.trim().toLowerCase());
  final words = plain
      .replaceAll(RegExp(r"['’]"), '')
      .replaceAll(RegExp('[^a-z0-9._-]+'), '.')
      .replaceAll(RegExp(r'\.{2,}'), '.');
  final short = words.length > 64 ? words.substring(0, 64) : words;
  final made = short.replaceAll(RegExp(r'^[._-]+|[._-]+$'), '');
  if (made.length >= 3) return made;
  return made.isEmpty ? 'reader' : '$made.reader';
}

bool longEnoughPassword(String password) => password.trim().runes.length >= 15;
