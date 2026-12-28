import 'dart:convert';
import 'dart:io';

class CatalogWords {
  CatalogWords._(this.english, this.spanish);

  factory CatalogWords.read() {
    final sides = {'values': <String>{}, 'values-es': <String>{}};
    for (final MapEntry(key: folder, value: words) in sides.entries) {
      for (final file in Directory(
        'i18n/screens/$folder',
      ).listSync().whereType<File>()) {
        for (final one in _entry.allMatches(file.readAsStringSync())) {
          words.add(_plain(one[1] ?? one[2]!));
        }
      }
    }
    final older =
        jsonDecode(File('l10n/reader.json').readAsStringSync()) as Map;
    for (final one in older.values.cast<Map<String, Object?>>()) {
      sides['values']!.add('${one['en']}');
      sides['values-es']!.add('${one['es']}');
    }
    return CatalogWords._(sides['values']!, sides['values-es']!);
  }

  static final _entry = RegExp(
    '<string name="[^"]*">([^<]*)</string>|<item quantity="[^"]*">([^<]*)</item>',
  );
  static final _slot = RegExp(r'%(?:\d+\$)?[sd]');

  final Set<String> english, spanish;
  late final _onlyEnglish = english.difference(spanish);
  late final _filledEnglish = _filled(_onlyEnglish);
  late final _filledSpanish = _filled(spanish);

  bool leftInEnglish(String said) =>
      _onlyEnglish.contains(said) ||
      !spanish.contains(said) &&
          _filledEnglish.any((one) => one.hasMatch(said)) &&
          !_filledSpanish.any((one) => one.hasMatch(said));

  bool inSpanish(String said) =>
      spanish.contains(said) || _filledSpanish.any((one) => one.hasMatch(said));

  static List<RegExp> _filled(Set<String> all) => [
    for (final one in all)
      if (_slot.hasMatch(one) &&
          RegExp(
            r'\p{L}{3}',
            unicode: true,
          ).hasMatch(one.replaceAll(_slot, '')))
        RegExp('^${one.split(_slot).map(RegExp.escape).join('.+')}\$'),
  ];

  static String _plain(String written) => written
      .replaceAll(r"\'", "'")
      .replaceAll(r'\"', '"')
      .replaceAll(r'\n', '\n')
      .replaceAll('&lt;', '<')
      .replaceAll('&gt;', '>')
      .replaceAll('&amp;', '&');
}
