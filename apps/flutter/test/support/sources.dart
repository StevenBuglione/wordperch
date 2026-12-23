import 'dart:io';

final _link = RegExp(
  r'''^(?:import|export|part)\s+([^;]+);''',
  multiLine: true,
);
final _path = RegExp(r"""['"]([^'":]+\.dart)['"]""");
final _literal = RegExp(r"'((?:[^'\\\n]|\\.)*)'");
final _words = RegExp(r'\b(?:words|w)\s*\.\s*(\w+)');

String source(String path) => File(path).readAsStringSync();

Set<String> reach(String entry, {required bool Function(String) into}) {
  final seen = <String>{};
  final waiting = [entry];
  while (waiting.isNotEmpty) {
    final path = waiting.removeLast();
    if (!seen.add(path)) continue;
    for (final link in _link.allMatches(source(path))) {
      for (final target in _path.allMatches(link[1]!)) {
        final next = Uri(path: path).resolve(target[1]!).path;
        if (into(next)) waiting.add(next);
      }
    }
  }
  return seen;
}

final Map<String, String> _messages = {
  for (final line in File('lib/reader/i18n/messages.g.dart').readAsLinesSync())
    if (RegExp(r'^  String (?:get )?(\w+)').firstMatch(line) case final name?)
      name[1]!: line.substring(name.end),
};

Map<String, String> shownText(String path) {
  final code = source(path).replaceAll(_link, '');
  return {
    for (final literal in _literal.allMatches(code))
      if (literal[1]!.contains(' ')) literal[1]!: literal[1]!,
    for (final word in _words.allMatches(code))
      if (_messages[word[1]!] case final text?) word[1]!: text,
  };
}
