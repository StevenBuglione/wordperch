class PersonName {
  const PersonName._(this.before, this.key, this.after, this.filed);

  factory PersonName.of(String given, {String? sort}) {
    final name = given.trim().replaceAll(RegExp(r'\s+'), ' ');
    final order = sort?.trim() ?? '';
    if (order.isNotEmpty) return _supplied(name, order);
    return _turned(name) ?? PersonName._('', name, '', _guess(name));
  }

  final String before, key, after, filed;

  bool get sure => before.isNotEmpty || after.isNotEmpty;
  String get shown => '$before$key$after';
  String get letter {
    final first = filed.isEmpty ? '' : filed[0].toUpperCase();
    final plain = _plain[first] ?? first;
    return RegExp('[A-Z]').hasMatch(plain) ? plain : '#';
  }

  static final _joined = RegExp(r'\s(and|with|writing as)\s|[&;/]');
  static const _suffixes = {'jr', 'jr.', 'sr', 'sr.', 'ii', 'iii', 'iv', 'phd'};
  static const _particles = {
    'da',
    'de',
    'del',
    'della',
    'der',
    'di',
    'du',
    'la',
    'le',
    'van',
    'von',
  };
  static const _plain = {
    'À': 'A',
    'Á': 'A',
    'Â': 'A',
    'Ä': 'A',
    'Å': 'A',
    'Ç': 'C',
    'Č': 'C',
    'É': 'E',
    'È': 'E',
    'Ê': 'E',
    'Í': 'I',
    'Ł': 'L',
    'Ñ': 'N',
    'Ó': 'O',
    'Ö': 'O',
    'Ø': 'O',
    'Š': 'S',
    'Ú': 'U',
    'Ü': 'U',
    'Ž': 'Z',
  };

  static PersonName _supplied(String name, String order) {
    final family = order.split(',').first.trim();
    final at = name.lastIndexOf(family);
    final end = at + family.length;
    final whole =
        order.contains(',') &&
        !_joined.hasMatch(name) &&
        at >= 0 &&
        (at == 0 || name[at - 1] == ' ') &&
        (end == name.length || name[end] == ' ' || name[end] == ',');
    return whole
        ? PersonName._(
            name.substring(0, at),
            family,
            name.substring(end),
            order,
          )
        : PersonName._('', name, '', order);
  }

  static PersonName? _turned(String name) {
    final parts = name.split(',').map((part) => part.trim()).toList();
    if (parts.length != 2 || parts.any((part) => part.isEmpty)) return null;
    final [family, first] = parts;
    final twoPeople = family.contains(' ') && first.contains(' ');
    if (twoPeople ||
        _joined.hasMatch(name) ||
        _suffixes.contains(first.toLowerCase())) {
      return null;
    }
    return PersonName._('$first ', family, '', name);
  }

  static String _guess(String name) {
    final words = name.split(' ');
    if (words.length == 1 || name.contains(',') || _joined.hasMatch(name)) {
      return name;
    }
    var from = words.length - 1;
    while (from > 1 && _particles.contains(words[from - 1].toLowerCase())) {
      from--;
    }
    return '${words.skip(from).join(' ')}, ${words.take(from).join(' ')}';
  }
}
