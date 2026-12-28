import 'filing.dart';

class PersonName {
  const PersonName._(this.shown, this.filed);

  factory PersonName.of(String given, {String? sort}) {
    final name = given.trim().replaceAll(RegExp(r'\s+'), ' ');
    final order = sort?.trim() ?? '';
    final turned = _turned(name);
    if (order.isNotEmpty) return PersonName._(turned ?? name, order);
    return turned == null
        ? PersonName._(name, _guess(name))
        : PersonName._(turned, name);
  }

  final String shown, filed;

  String get letter => letterOf(filed);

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

  static const _titles = {
    'mr',
    'mister',
    'mrs',
    'ms',
    'miss',
    'master',
    'sir',
    'lord',
    'lady',
    'dr',
    'doctor',
    'st',
    'professor',
    'captain',
    'colonel',
    'father',
    'aunt',
    'uncle',
    'monsieur',
    'madame',
    'mademoiselle',
    'don',
    'doña',
    'señor',
    'señora',
    'señorita',
    'sr',
    'sra',
    'srta',
  };

  static String initial(String name) {
    final words = name.trim().split(RegExp(r'\s+'));
    final own = words.skipWhile(
      (word) => _titles.contains(word.toLowerCase().replaceAll('.', '')),
    );
    final word = own.firstOrNull ?? words.first;
    return word.isEmpty
        ? ''
        : String.fromCharCode(word.runes.first).toUpperCase();
  }

  static String? _turned(String name) {
    final parts = name.split(',').map((part) => part.trim()).toList();
    if (parts.length != 2 || parts.any((part) => part.isEmpty)) return null;
    final [family, first] = parts;
    final twoPeople = family.contains(' ') && first.contains(' ');
    if (twoPeople ||
        _joined.hasMatch(name) ||
        _suffixes.contains(first.toLowerCase())) {
      return null;
    }
    return '$first $family';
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

int peopleInOrder(String a, String b) => filedInOrder(
  plainName(PersonName.of(a).filed),
  plainName(PersonName.of(b).filed),
  a,
  b,
);
