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

final _accented = {
  for (final MapEntry(key: letter, value: accented) in _plain.entries)
    for (final one in accented.split('')) one: letter,
};

String plainLetters(String text) => text
    .toLowerCase()
    .replaceAllMapped(
      RegExp('[^\\x00-\\x7f]'),
      (one) => _accented[one[0]] ?? one[0]!,
    )
    .replaceAll(RegExp('[\u0300-\u036f]'), '');
