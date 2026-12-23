import 'dart:io';

const package = 'package:wordperch_playground/';
const forbidden = <String, List<String>>{
  'lib/domain/': [
    'package:flutter/',
    'lib/data/',
    'lib/reader/',
    'lib/ui/',
    'lib/native/',
    'lib/speech/',
  ],
  'lib/data/': ['lib/reader/', 'lib/ui/', 'lib/native/'],
  'lib/ui/': ['lib/reader/', 'lib/data/', 'lib/native/'],
  'lib/': ['review/', 'test/', 'tool/'],
};
const drawnBy = <String, List<String>>{
  'package:a2ui_': ['lib/ui/a2ui/', 'lib/studio/a2ui/'],
  'package:json_schema_builder/': ['lib/ui/a2ui/'],
};
const shipping = ['lib/reader_main.dart', 'lib/native_main.dart'];

const replacedOnPhones = <String, List<String>>{
  'askFromReading': [
    'lib/reader/chat/reader_pane.dart',
    'lib/reader/composer/book_chat.dart',
    'lib/reader/reading_page.dart',
  ],
  'AskPage': [
    'lib/reader/ask.dart',
    'lib/reader/asking_page.dart',
    'lib/reader/chat/ask_workspace.dart',
    'lib/reader/chat/reader_pane.dart',
    'lib/reader/workspace.dart',
  ],
  'AskWorkspace': [
    'lib/reader/chat/ask_workspace.dart',
    'lib/reader/workspace.dart',
  ],
  'ReaderAskHost': [
    'lib/reader/chat/reader_pane.dart',
    'lib/reader/reading_page.dart',
  ],
  'talkHere': ['lib/reader/reading_page.dart', 'lib/reader/voice/talk.dart'],
  'TalkPanel': ['lib/reader/voice/panel.dart', 'lib/reader/voice/talk.dart'],
  'showPhoneTalk': [
    'lib/reader/voice/phone_talk.dart',
    'lib/reader/voice/talk.dart',
  ],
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

Set<String> closure(Map<String, Set<String>> graph, String entry) {
  final visited = <String>{};
  final pending = [entry];
  while (pending.isNotEmpty) {
    final source = pending.removeLast();
    if (visited.add(source)) pending.addAll(graph[source] ?? const <String>{});
  }
  return visited;
}

void main() {
  final graph = <String, Set<String>>{};
  final errors = <String>[];
  for (final file in Directory(
    'lib',
  ).listSync(recursive: true).whereType<File>()) {
    final path = file.path;
    if (!path.endsWith('.dart')) continue;
    final code = file.readAsStringSync();
    if (path.startsWith('lib/reader/')) {
      for (final screen in replacedOnPhones.entries) {
        if (!screen.value.contains(path) &&
            RegExp('\\b${screen.key}\\(').hasMatch(code)) {
          errors.add('$path opens ${screen.key}, which phones no longer use');
        }
      }
    }
    final links = graph[path] = dependencies(path, code).toSet();
    for (final target in links) {
      if (target == 'lib/data/api/models.g.dart') continue;
      for (final owner in drawnBy.entries) {
        if (target.startsWith(owner.key) && !owner.value.any(path.startsWith)) {
          errors.add('$path -> $target');
        }
      }
      for (final layer in forbidden.entries) {
        if (path.startsWith(layer.key) && layer.value.any(target.startsWith)) {
          errors.add('$path -> $target');
        }
      }
    }
  }
  for (final entry in [...shipping, 'lib/studio.dart']) {
    final links = closure(graph, entry);
    if (!links.contains('lib/reader/application.dart')) {
      errors.add('$entry must mount the reader');
    }
    for (final target in links) {
      if (target.startsWith('lib/experiments/') ||
          (shipping.contains(entry) &&
              (target.startsWith('lib/studio/') ||
                  target == 'lib/studio.dart' ||
                  target == 'package:http/testing.dart'))) {
        errors.add('$entry reaches $target');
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
