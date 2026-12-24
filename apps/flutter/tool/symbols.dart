import 'dart:convert';
import 'dart:io';

const names = 'lib/ui/symbol_names.dart';
const allowed = 'tool/symbols.allow.json';
const skipped = ['lib/experiments/', 'lib/studio/', 'lib/ui/wp_glyph.dart'];

final _drawn = RegExp(r'(?<![\w.])(?:ImageIcon|AnimatedIcon|Icon)\(');
final _named = RegExp(r'\bIcons\.(\w+)');
final _tile = RegExp(r'(?<![\w.])ExpansionTile\(');

const twins = {'bookmark_outline': 'bookmark_border'};

Set<String> known(String text) => {
  for (final name in RegExp(r'Icons\.(\w+): WpSymbol\.').allMatches(text))
    name[1]!,
};

List<String> drawn(String path, String text) => [
  for (final (row, line) in text.split('\n').indexed)
    if (_drawn.hasMatch(line)) '$path:${row + 1} ${line.trim()}',
  if (_tile.allMatches(text).length > 'ExpandMark('.allMatches(text).length)
    '$path uses ExpansionTile without ExpandMark',
];

List<String> unknown(String path, String text, Set<String> names) => [
  for (final (row, line) in text.split('\n').indexed)
    for (final match in _named.allMatches(line))
      if (!names.contains(twins[match[1]] ?? match[1]))
        '$path:${row + 1} Icons.${match[1]} has no drawing',
];

List<String> weigh(Map<String, int> found, Map<String, int> allow) => [
  for (final path in {...found.keys, ...allow.keys})
    if ((found[path] ?? 0) > (allow[path] ?? 0))
      '$path draws ${found[path]} Material icons, ${allow[path] ?? 0} allowed'
    else if ((found[path] ?? 0) < (allow[path] ?? 0))
      '$path now draws ${found[path] ?? 0}: lower its number in $allowed',
];

void main() {
  final symbols = known(File(names).readAsStringSync());
  final found = <String, int>{};
  final problems = <String>[], places = <String>[];
  for (final file in Directory(
    'lib',
  ).listSync(recursive: true).whereType<File>()) {
    final path = file.path;
    if (!path.endsWith('.dart') || skipped.any(path.startsWith)) continue;
    final text = file.readAsStringSync();
    problems.addAll(unknown(path, text, symbols));
    final here = drawn(path, text);
    if (here.isEmpty) continue;
    found[path] = here.length;
    places.addAll(here);
  }
  final allow = (jsonDecode(File(allowed).readAsStringSync()) as Map)
      .cast<String, int>();
  problems.addAll(weigh(found, allow));
  if (problems.isNotEmpty) {
    stderr.writeln(
      'Phone screens show only WordPerch icons. Use WpGlyph or SymbolView, '
      'and give a new icon a drawing in lib/ui/wp_symbol.dart and a line in '
      '$names.\n${problems.join('\n')}\n\nDrawn now:\n${places.join('\n')}',
    );
    exitCode = 1;
    return;
  }
  final left = allow.values.fold(0, (sum, count) => sum + count);
  stdout.writeln('${symbols.length} icon names drawn by us, $left still not.');
}
