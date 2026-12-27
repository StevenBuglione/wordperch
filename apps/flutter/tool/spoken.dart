import 'dart:convert';
import 'dart:io';

import 'layers.dart' show closure, dependencies, shipping;

const allowed = 'tool/spoken.allow.json';
const skipped = [
  'lib/experiments/',
  'lib/studio/',
  'lib/studio.dart',
  'lib/reader/i18n/messages.g.dart',
];

const unseen = {
  'FocusNode',
  'FocusScopeNode',
  'RegExp',
  'Key',
  'ValueKey',
  'GlobalKey',
  'PageStorageKey',
  'StateError',
  'ArgumentError',
  'UnsupportedError',
  'UnimplementedError',
  'FormatException',
  'HttpException',
  'SocketException',
  'PlatformException',
  'assert',
  'debugPrint',
  'MethodChannel',
  'EventChannel',
  'DateFormat',
  'Expando',
  'matchMedia',
};

class Words {
  const Words(this.line, this.text, this.within);
  final int line;
  final String text;
  final String within;
}

class _Reading {
  _Reading(this.code);
  final String code;
  final found = <Words>[];
  final calls = <String>[];
  int at = 0;
  int line = 1;
  String before = '';

  bool get done => at >= code.length;

  void step([int count = 1]) {
    for (var i = 0; i < count && !done; i++) {
      if (code.codeUnitAt(at) == 10) line++;
      at++;
    }
  }

  static final _name = RegExp(r'[A-Za-z_$][\w$]*');
  static final _quote = RegExp(r'''r?(?:\'\'\'|"""|'|")''');
  static final _sign = RegExp(r'==|!=|=>|[^\s]');

  void read({bool nested = false}) {
    var open = 0;
    while (!done) {
      if (_quote.matchAsPrefix(code, at) case final quote?) {
        _sentence(quote[0]!);
        continue;
      }
      if (_name.matchAsPrefix(code, at) case final name?) {
        before = name[0]!;
        step(before.length);
        continue;
      }
      final sign = _sign.matchAsPrefix(code, at)?[0];
      if (sign == null) {
        step();
        continue;
      }
      if ('([{'.contains(sign)) {
        calls.add(sign == '(' ? before : sign);
        open++;
      } else if (')]}'.contains(sign)) {
        if (nested && open == 0) return;
        open--;
        if (calls.isNotEmpty) calls.removeLast();
      }
      before = sign;
      step(sign.length);
    }
  }

  void _sentence(String quote) {
    final start = line, asked = before;
    final text = StringBuffer();
    var next = quote;
    while (true) {
      _literal(next, text);
      final gap = RegExp(r'\s*').matchAsPrefix(code, at)!;
      final more = _quote.matchAsPrefix(code, gap.end);
      if (more == null) break;
      step(gap.end - at);
      next = more[0]!;
    }
    final after = RegExp(r'\s*(=>|==|!=|:|\])').matchAsPrefix(code, at)?[1];
    before = 'text';
    final words = text.toString();
    final matched = {'==', '!=', 'case'}.contains(asked);
    if (matched || {'=>', '==', '!='}.contains(after)) return;
    if (after == ':' && asked != '?' && calls.isNotEmpty) {
      if (calls.last == '{') return;
    }
    if (after == ']' && asked == '[' && calls.length > 1) {
      if (!words.contains(' ')) return;
    }
    if (calls.any(unseen.contains) || !spoken(words)) return;
    found.add(Words(start, words, calls.isEmpty ? '' : calls.last));
  }

  void _literal(String quote, StringBuffer text) {
    final raw = quote.startsWith('r'), end = raw ? quote.substring(1) : quote;
    step(quote.length);
    while (!done && !code.startsWith(end, at)) {
      final sign = code[at];
      if (!raw && sign == r'\') {
        text.write(switch (code[at + 1]) {
          'n' => ' ',
          final other => other,
        });
        step(2);
      } else if (!raw && sign == r'$') {
        text.write('{}');
        step();
        if (!done && code[at] == '{') {
          step();
          final outer = before;
          calls.add('{');
          read(nested: true);
          calls.removeLast();
          before = outer;
          step();
        } else {
          step(_name.matchAsPrefix(code, at)?[0]!.length ?? 0);
        }
      } else {
        text.write(sign);
        step();
      }
    }
    step(end.length);
  }
}

final _several = RegExp(r"[A-Za-z][’'a-z]*[,;:.!?…”)]*\s+[“(]?[A-Za-z]");
final _beside = RegExp(
  r'\{\}[^{}]*\s[A-Za-z]{2,}|[A-Za-z]{2,}[^{}]*\s[^{}]*\{\}',
);
final _single = RegExp(r'^[A-Z][a-z’]+[.!?…:]?$');

bool spoken(String text) {
  if (text.contains('://') || text.contains('_')) return false;
  return _several.hasMatch(text) ||
      _beside.hasMatch(text) ||
      _single.hasMatch(text.trim());
}

final _plural = RegExp(r"== 1\s*\?\s*'[a-z ]*'\s*:\s*'([a-z ]+)'");

List<Words> wordsIn(String code) => [
  ...(_Reading(code)..read()).found,
  for (final plural in _plural.allMatches(code))
    Words(
      '\n'.allMatches(code.substring(0, plural.start)).length + 1,
      plural[1]!,
      '== 1',
    ),
];

typedef Rules = ({
  Map<String, String> words,
  Map<String, Map<String, String>> places,
  Map<String, int> left,
});

Rules rules(String json) {
  final read = jsonDecode(json) as Map;
  return (
    words: (read['words'] as Map).cast<String, String>(),
    places: {
      for (final MapEntry(:key, :value) in (read['places'] as Map).entries)
        key as String: (value as Map).cast<String, String>(),
    },
    left: (read['left'] as Map).cast<String, int>(),
  );
}

Map<String, List<Words>> english(Map<String, String> files, Rules rules) {
  final found = <String, List<Words>>{};
  for (final MapEntry(key: path, value: code) in files.entries) {
    final here = rules.places[path] ?? const {};
    final words = [
      for (final one in wordsIn(code))
        if (!rules.words.containsKey(one.text) && !here.containsKey(one.text))
          one,
    ];
    if (words.isNotEmpty) found[path] = words;
  }
  return found;
}

List<String> weigh(Map<String, List<Words>> found, Map<String, int> left) => [
  for (final MapEntry(key: path, value: words) in found.entries)
    if (words.length > (left[path] ?? 0))
      for (final one in words) '$path:${one.line} ${one.text}',
  for (final MapEntry(key: path, value: count) in left.entries)
    if ((found[path]?.length ?? 0) < count)
      '$path has ${found[path]?.length ?? 0} left: lower its number in the list',
];

List<String> stale(Map<String, String> files, Rules rules) {
  final texts = {
    for (final MapEntry(key: path, value: code) in files.entries)
      path: {for (final one in wordsIn(code)) one.text},
  };
  final everywhere = texts.values.expand((all) => all).toSet();
  return [
    for (final MapEntry(key: text, value: why) in rules.words.entries)
      if (why.trim().isEmpty)
        '$text is allowed without a reason'
      else if (!everywhere.contains(text))
        '$text is allowed but nothing says it',
    for (final MapEntry(key: path, value: words) in rules.places.entries)
      for (final MapEntry(key: text, value: why) in words.entries)
        if (why.trim().isEmpty)
          '$path: $text is allowed without a reason'
        else if (!(texts[path]?.contains(text) ?? false))
          '$path: $text is allowed but no longer there',
  ];
}

Map<String, String> loaded() {
  final code = <String, String>{
    for (final file in Directory(
      'lib',
    ).listSync(recursive: true).whereType<File>())
      if (file.path.endsWith('.dart')) file.path: file.readAsStringSync(),
  };
  final graph = {
    for (final MapEntry(:key, :value) in code.entries)
      key: dependencies(key, value).toSet(),
  };
  final reached = {
    for (final entry in [...shipping, 'lib/main.dart'])
      if (code.containsKey(entry)) ...closure(graph, entry),
  };
  return {
    for (final MapEntry(:key, :value) in code.entries)
      if (reached.contains(key) && !skipped.any(key.startsWith)) key: value,
  };
}

void main(List<String> args) {
  final rule = rules(File(allowed).readAsStringSync());
  final files = loaded();
  final found = english(files, rule);
  if (args.contains('--list')) {
    for (final MapEntry(key: path, value: words) in found.entries) {
      for (final one in words) {
        stdout.writeln('$path:${one.line}|${one.within}|${one.text}');
      }
    }
    return;
  }
  final problems = [...weigh(found, rule.left), ...stale(files, rule)];
  if (problems.isNotEmpty) {
    stderr.writeln(
      'Words people read belong in apps/flutter/i18n, in every language. '
      'See docs/contributing/translations.md.\n${problems.join('\n')}',
    );
    exitCode = 1;
    return;
  }
  final left = found.values.fold(0, (sum, words) => sum + words.length);
  stdout.writeln(
    left == 0
        ? 'Every word people read is in the catalogs.'
        : '$left texts are still only in English.',
  );
}
