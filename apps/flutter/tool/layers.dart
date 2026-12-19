import 'dart:convert';
import 'dart:io';

const package = 'package:wordperch_playground/';

const forbidden = <String, List<String>>{
  'lib/domain/': [
    'package:flutter/',
    'lib/reader/',
    'lib/features/',
    'lib/ui/',
    'lib/app/',
  ],
  'lib/data/': ['lib/reader/', 'lib/features/', 'lib/ui/', 'lib/app/'],
  'lib/ui/': ['lib/reader/', 'lib/features/', 'lib/app/'],
};

final directive = RegExp(r'''^(?:import|export)\s+'([^']+)'(?:\s|;)''');

String? resolve(String from, String target) {
  if (target.startsWith(package)) {
    return 'lib/${target.substring(package.length)}';
  }
  if (target.startsWith('package:') || target.startsWith('dart:')) {
    return target;
  }
  final base = File(from).parent.uri;
  return Directory.current.uri
      .resolveUri(base.resolve(target))
      .toFilePath()
      .replaceFirst('${Directory.current.path}/', '');
}

Iterable<String> crossings(File file) sync* {
  final path = file.path.replaceFirst('./', '');
  for (final MapEntry(key: layer, value: banned) in forbidden.entries) {
    if (!path.startsWith(layer)) {
      continue;
    }
    for (final line in file.readAsLinesSync()) {
      final target = directive.firstMatch(line)?.group(1);
      final resolved = target == null ? null : resolve(path, target);
      if (resolved != null && banned.any(resolved.startsWith)) {
        yield '$path -> $resolved';
      }
    }
  }
}

void main(List<String> arguments) {
  final allowlist = File('tool/layers.allow.json');
  final found = Directory('lib')
      .listSync(recursive: true)
      .whereType<File>()
      .where((f) => f.path.endsWith('.dart'))
      .expand(crossings)
      .toSet();
  if (arguments.contains('--record')) {
    final sorted = found.toList()..sort();
    allowlist.writeAsStringSync(
      '${const JsonEncoder.withIndent('  ').convert(sorted)}\n',
    );
    stdout.writeln('layers: recorded ${sorted.length} crossings');
    return;
  }
  final allowed = (jsonDecode(allowlist.readAsStringSync()) as List<dynamic>)
      .cast<String>()
      .toSet();
  final added = found.difference(allowed);
  final fixed = allowed.difference(found);
  if (added.isNotEmpty || fixed.isNotEmpty) {
    for (final crossing in added) {
      stderr.writeln('layers: new crossing $crossing');
    }
    for (final crossing in fixed) {
      stderr.writeln(
        'layers: remove fixed $crossing from tool/layers.allow.json',
      );
    }
    exitCode = 1;
    return;
  }
  stdout.writeln('layers: ${found.length} known crossings, none new');
}
