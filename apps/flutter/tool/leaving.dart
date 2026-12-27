import 'dart:io';

const shared = 'lib/ui/leave_page.dart';
const skipped = ['lib/experiments/'];

final _pop = RegExp(r'Navigator(\.of\(\w+\)\.pop\(|\.pop\()');
final _ends = RegExp(r'[;{}]');

List<int> latePops(String text) {
  final found = <int>[];
  final bodies = <({bool waits, int start})>[];
  final pops = {for (final pop in _pop.allMatches(text)) pop.start};
  for (int at = 0; at < text.length; at++) {
    if (text[at] == '{') {
      final before = text.substring(0, at).trimRight();
      final own = before.endsWith('async');
      final function = own || before.endsWith(')') && _closure(before);
      bodies.add(
        function || bodies.isEmpty ? (waits: own, start: at) : bodies.last,
      );
    } else if (text[at] == '}' && bodies.isNotEmpty) {
      bodies.removeLast();
    } else if (pops.contains(at) && bodies.isNotEmpty) {
      final body = bodies.last;
      if (!body.waits) continue;
      final passed = text.substring(body.start, at);
      final statement = passed.substring(passed.lastIndexOf(_ends) + 1);
      if (!statement.contains('=>') && passed.contains(RegExp(r'\bawait\b'))) {
        found.add(at);
      }
    }
  }
  return found;
}

bool _closure(String before) {
  int depth = 0;
  for (int at = before.length - 1; at >= 0; at--) {
    if (before[at] == ')') depth++;
    if (before[at] == '(' && --depth == 0) {
      final word = before.substring(0, at).trimRight();
      return word.endsWith('(') || word.endsWith(',') || word.endsWith(':');
    }
  }
  return false;
}

List<String> violations(String path, String text) => [
  if (path != shared && !skipped.any(path.startsWith))
    for (final at in latePops(text))
      '$path:${'\n'.allMatches(text.substring(0, at)).length + 1}',
];

void main() {
  final found = [
    for (final file in Directory(
      'lib',
    ).listSync(recursive: true).whereType<File>())
      if (file.path.endsWith('.dart'))
        ...violations(file.path, file.readAsStringSync()),
  ]..sort();
  if (found.isEmpty) return;
  stderr.writeln(
    'A page that waited may already be closed, and Navigator.pop would close '
    'the page under it. Use leavePage from $shared.\n'
    '${found.join('\n')}',
  );
  exitCode = 1;
}
