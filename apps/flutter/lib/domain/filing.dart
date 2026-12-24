String filedTitle(String title) {
  final plain = title.trim().replaceFirst(
    RegExp(r'^(the|an|a)\s+(?=\S)', caseSensitive: false),
    '',
  );
  return plain.toLowerCase();
}

String letterOf(String filed) {
  final first = filed.isEmpty ? '' : filed[0].toUpperCase();
  final plain = _plain[first] ?? first;
  return RegExp('^[A-Z]').hasMatch(plain) ? plain[0] : '#';
}

int lettersInOrder(String a, String b) => a == b
    ? 0
    : a == '#'
    ? 1
    : b == '#'
    ? -1
    : a.compareTo(b);

const _plain = {
  'À': 'A',
  'Á': 'A',
  'Â': 'A',
  'Ã': 'A',
  'Ä': 'A',
  'Å': 'A',
  'Æ': 'A',
  'Ç': 'C',
  'Č': 'C',
  'Ć': 'C',
  'É': 'E',
  'È': 'E',
  'Ê': 'E',
  'Ë': 'E',
  'Í': 'I',
  'Î': 'I',
  'Ï': 'I',
  'Ł': 'L',
  'Ñ': 'N',
  'Ó': 'O',
  'Ô': 'O',
  'Ö': 'O',
  'Ø': 'O',
  'Œ': 'O',
  'Š': 'S',
  'Ś': 'S',
  'Ú': 'U',
  'Ü': 'U',
  'Ý': 'Y',
  'Ž': 'Z',
  'Ż': 'Z',
};
