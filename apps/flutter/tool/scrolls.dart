import 'dart:io';

const table = 'lib/ui/motion.dart';
const skipped = ['lib/experiments/'];

final _moves = RegExp(
  r'(\w+)?[!?]*(?:\(\))?\s*\.\s*(animateTo|animateToPage|nextPage|previousPage)\(\s*(\))?',
);

bool _animation(String text, String name) => RegExp(
  'AnimationController\\??\\s+(?:get\\s+)?$name\\b'
  '|\\b$name\\s*=\\s*AnimationController\\b'
  '|\\b$name[!?]*\\.(?:animateBack|isAnimating|addStatusListener)\\b',
).hasMatch(text);

String _found(String path, String text, RegExpMatch move) {
  final line = '\n'.allMatches(text.substring(0, move.start)).length + 1;
  return '$path:$line ${move[0]!.replaceAll(RegExp(r'\s+'), '')}';
}

List<String> violations(String path, String text) => [
  if (path != table && !skipped.any(path.startsWith))
    for (final move in _moves.allMatches(text))
      if (move[3] == null &&
          !(move[2] == 'animateTo' &&
              move[1] != null &&
              _animation(text, move[1]!)))
        _found(path, text, move),
];

void main() {
  final found = [
    for (final file in Directory(
      'lib',
    ).listSync(recursive: true).whereType<File>())
      if (file.path.endsWith('.dart'))
        ...violations(file.path, file.readAsStringSync()),
  ];
  if (found.isEmpty) return;
  stderr.writeln(
    'A list can’t scroll for no time at all, which is what a person who turned '
    'motion off asks for. Use glide or glideToPage from $table, which jump '
    'then.\n${found.join('\n')}',
  );
  exitCode = 1;
}
