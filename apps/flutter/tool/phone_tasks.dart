import 'dart:io';

import 'layers.dart' show directive, pathText, resolve;

const entry = 'lib/native_main.dart';
const operations = 'lib/data/api/operations.g.dart';
const adminSources = [
  'lib/reader/admin/',
  'lib/reader/setup/',
  'lib/reader/owner_page.dart',
];
const withoutScreen = {
  'adminPasskeyChallenge': _passkey,
  'openAdminWithPasskey': _passkey,
  'adminIntelligence': _oldBuilds,
  'listProviderGrants': _oldBuilds,
  'changeProviderGrant': _oldBuilds,
  'listAdminAiTasks': _automatic,
  'cancelAdminAiTask': _automatic,
  'getAdminCuratorGrants': _curators,
  'putAdminCuratorGrantsId': _curators,
  'getAdminMusic': _music,
  'addAdminMusicFolder': _music,
  'removeAdminMusicFolder': _music,
  'scanAdminMusic': _music,
  'setAdminMusicReaders': _music,
  'serverDiagnostics': _diagnostics,
  'deleteServerDiagnostics': _diagnostics,
  'serverDiagnosticsFile': _diagnostics,
  'setTelemetryCollector': _diagnostics,
  'removeTelemetryCollector': _diagnostics,
};
const _passkey =
    'no app asks for it: phones open Your server with Face ID or a fingerprint, browsers with the password';
const _oldBuilds =
    'always answers with nothing, or a refusal, for builds from before local models went; no build now asks';
const _automatic =
    'the only AI work without a reader is chapter summaries, which Automatic tasks shows and stops';
const _music =
    'music has no screens yet; the owner sees pictures of them first (#113)';
const _diagnostics =
    'the server half of #325 came first; the owner sees pictures of its page first';
const _curators =
    'lets a reader share summaries with everyone, which no app offers yet';
const notOnPhones = {
  'watchBooks': 'dropping files on a window needs a mouse; Choose books works',
};
const webChecks = {
  'lib/reader/admin/owner_sign_in.dart: widget.access.browser':
      'only sets whether Stay signed in starts switched on',
  'lib/reader/setup/people_step.dart: kIsWeb':
      'browsers copy the link where phones open the share sheet',
};

final _operation = RegExp(r"^ +(\w+)\(\s*'\w+',\s*'([^']+)'", multiLine: true);
final _twin = RegExp(
  r'''['"]([^'"]+)['"]\s*if \(dart\.library\.js_interop\)''',
);
final _emptyFunction = RegExp(
  r'^[\w<>?, ()]*?\b(\w+)(?:<\w+>)?\((?:[^()]|\([^()]*\))*\)\s*(?:async\s*)?'
  r'(?:=>\s*(?:null|false|\{\}|Future(?:<[^>]*>)?\.value\((?:null|false)?\))\s*;'
  r'|\{\s*(?:return(?:\s+(?:null|false))?;)?\s*\})',
  multiLine: true,
);
final _switchedOff = RegExp(
  r'^(?:const|final)\s+(?:bool\s+)?(\w+)\s*=\s*false\s*;',
  multiLine: true,
);
final _webCheck = RegExp(r'kIsWeb|kIsWasm|(?:\w+\.)+browser\b');
final _deadButton = RegExp(
  r'\b(on(?:Tap|Pressed|Changed|Submitted))\s*:\s*\([\w, ]*\)\s*'
  r'(?:async\s*)?(?:\{\s*\}|=>\s*(?:null|\{\})\s*[,)])',
);

Map<String, String> readSources([String folder = 'lib']) => {
  for (final file in Directory(
    folder,
  ).listSync(recursive: true).whereType<File>())
    if (file.path.endsWith('.dart')) file.path: file.readAsStringSync(),
};

Iterable<String> _phoneImports(String path, String code) sync* {
  for (final match in directive.allMatches(code)) {
    final uri = pathText.firstMatch(match[1]!)?[1];
    if (uri != null) yield resolve(path, uri);
  }
}

Set<String> phoneSources(Map<String, String> sources) {
  final seen = <String>{};
  final pending = [entry];
  while (pending.isNotEmpty) {
    final path = pending.removeLast();
    final code = sources[path];
    if (code == null || !seen.add(path)) continue;
    pending.addAll(_phoneImports(path, code));
  }
  return seen;
}

Map<String, String> adminTasks(Map<String, String> sources) => {
  for (final match in _operation.allMatches(sources[operations] ?? ''))
    if (match[2]!.contains('/admin/')) match[1]!: match[2]!,
};

List<String> phoneTaskProblems(Map<String, String> sources) {
  final problems = <String>{};
  final reached = phoneSources(sources);
  final callers = [
    for (final path in reached)
      if (!path.startsWith('lib/data/api/')) sources[path]!,
  ].join('\n');
  final tasks = adminTasks(sources);
  if (tasks.isEmpty) problems.add('no admin tasks were found in $operations');
  for (final MapEntry(key: task, value: path) in tasks.entries) {
    final used = RegExp('\\.$task\\b').hasMatch(callers);
    if (!used && !withoutScreen.containsKey(task)) {
      problems.add('$task ($path) has no way to do it on a phone');
    }
    if (used && withoutScreen.containsKey(task)) {
      problems.add('$task has a screen now, so remove it from withoutScreen');
    }
  }
  for (final task in withoutScreen.keys) {
    if (!tasks.containsKey(task)) problems.add('$task is no longer a task');
  }
  final admin = reached.where((path) => adminSources.any(path.startsWith));
  if (admin.isEmpty) problems.add('phones never reach the admin screens');
  final supporting = <String>{...admin};
  final pending = [...admin];
  while (pending.isNotEmpty) {
    final path = pending.removeLast();
    for (final next in _phoneImports(path, sources[path]!)) {
      if (next.startsWith('lib/data/') &&
          sources.containsKey(next) &&
          supporting.add(next)) {
        pending.add(next);
      }
    }
  }
  for (final path in supporting) {
    for (final match in _twin.allMatches(sources[path]!)) {
      final native = resolve(path, match[1]!);
      final code = sources[native];
      if (code == null || !native.startsWith('lib/data/')) continue;
      final direct =
          admin.contains(path) || path == 'lib/data/setup_books.dart';
      if (!direct) continue;
      for (final stub in [
        ..._emptyFunction.allMatches(code),
        ..._switchedOff.allMatches(code),
      ]) {
        if (!notOnPhones.containsKey(stub[1])) {
          problems.add('${stub[1]} in $native does nothing on a phone');
        }
      }
    }
  }
  for (final path in admin) {
    final code = sources[path]!.replaceAll(directive, '');
    for (final match in _webCheck.allMatches(code)) {
      if (!webChecks.containsKey('$path: ${match[0]}')) {
        problems.add('$path checks ${match[0]}, which can hide it on phones');
      }
    }
    for (final match in _deadButton.allMatches(code)) {
      problems.add('$path has an ${match[1]} that does nothing');
    }
  }
  return problems.toList();
}

void main() {
  final sources = readSources();
  final problems = phoneTaskProblems(sources);
  problems.forEach(stderr.writeln);
  if (problems.isNotEmpty) exitCode = 1;
  adminTasks(sources).keys.forEach(stdout.writeln);
}
