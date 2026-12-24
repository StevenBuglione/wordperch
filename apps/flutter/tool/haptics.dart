import 'dart:io';

const table = 'lib/ui/haptics.dart';
const skipped = ['lib/experiments/'];
const direct = ['HapticFeedback.', 'Feedback.forLongPress', 'Feedback.forTap'];

List<String> violations(String path, String text) => [
  if (path != table && !skipped.any(path.startsWith))
    for (final (row, line) in text.split('\n').indexed)
      if (direct.any(line.contains)) '$path:${row + 1} ${line.trim()}',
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
    'A screen says what a touch means and never how strong it feels. Use '
    'Haptics from $table.\n${found.join('\n')}',
  );
  exitCode = 1;
}
