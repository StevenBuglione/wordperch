import 'dart:io';

const package = 'package:wordperch_playground/';
const forbidden = <String, List<String>>{
  'lib/domain/': [
    'package:flutter/',
    'lib/data/',
    'lib/reader/',
    'lib/features/',
    'lib/ui/',
    'lib/app/',
    'lib/catalog/',
  ],
  'lib/data/': [
    'lib/reader/',
    'lib/features/',
    'lib/ui/',
    'lib/app/',
    'lib/catalog/',
  ],
  'lib/ui/': [
    'lib/reader/',
    'lib/features/',
    'lib/app/',
    'lib/catalog/',
    'lib/data/',
    'lib/books.dart',
  ],
  'lib/reader/': ['lib/studio/', 'lib/playground.dart', 'lib/catalog/'],
  'lib/': ['review/', 'test/', 'tool/'],
};

final directive = RegExp(
  r'''^(?:import|export|part)\s+([^;]+);''',
  multiLine: true,
);
final pathText = RegExp(r"""['"]([^'"]+)['"]""");

String resolve(String from, String target) {
  if (target.startsWith(package)) {
    return 'lib/${target.substring(package.length)}';
  }
  if (target.contains(':')) return target;
  return Uri(path: from).resolve(target).path;
}

Iterable<String> dependencies(String path, String text) sync* {
  for (final match in directive.allMatches(text)) {
    for (final uri in pathText.allMatches(match[1]!)) {
      yield resolve(path, uri[1]!);
    }
  }
}

void main() {
  final errors = <String>[];
  for (final file in Directory(
    'lib',
  ).listSync(recursive: true).whereType<File>()) {
    final path = file.path;
    if (!path.endsWith('.dart')) continue;
    final code = file.readAsStringSync();
    for (final target in dependencies(path, code)) {
      if (target == 'lib/data/api/models.g.dart') continue;
      for (final layer in forbidden.entries) {
        if (path.startsWith(layer.key) && layer.value.any(target.startsWith)) {
          errors.add('$path -> $target');
        }
      }
    }
  }
  if (errors.isNotEmpty) {
    stderr.writeln('Flutter dependency violations:\n${errors.join('\n')}');
    exitCode = 1;
    return;
  }
  stdout.writeln('Flutter dependency boundaries passed.');
}
