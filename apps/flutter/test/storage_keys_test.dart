import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/native_settings.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/domain/alert_policy.dart';
import 'package:wordperch_playground/speech/online.dart';

import 'support/phone_store.dart';

final _server = Uri.parse('https://books.example');
final _reader = ownerKey(_server, 'reader-1', display: false);
final _display = ownerKey(_server, 'reader-1', display: true);

const _onlyOnTv = 'reader.waiting.';
const _neverOnTv = ['adding.shown.', 'ask.', 'places.left.'];

const _keptElsewhere = {
  'admin.': 'the keychain, behind Face ID',
  'app.lock': 'the keychain',
  'offline.': 'the browser, beside its own copy',
  'wordperch.': 'the browser and the device reports',
};
const _notKept = {
  'ask.keepDays': 'a choice the server keeps',
  'book.added': 'an event of the server',
  'book.finished': 'an event of the server',
  'chapter.completed': 'an event of the server',
  'com.apple.': 'names of voices',
  'devices.unused': 'a choice the server keeps',
  'highlight.created': 'an event of the server',
  'library.missingVolumes': 'a choice the server keeps',
  'note.created': 'an event of the server',
  'notify.': 'choices the server keeps',
  'openrouter.ai': 'an address',
  'quiz.completed': 'an event of the server',
  'remote.': 'names of parts of a page',
  'voice.talk': 'a task of the server',
  'wordperchQueues.': 'locks of the browser',
};
const _startsOfKeys = {
  'cards.waiting',
  'notebook.unsent',
  'notes.drafts',
  'notes.words',
  'places.left',
  'reader.mode',
  'reader.offered',
};

final _file = RegExp(
  r'\.(com|css|dart|epub|frag|html|ico|jpe?g|js|json|m4b|mp3|otf|pdf|png|svg|ttf|txt|wasm|webp|woff2?)$',
);
final _dotted = RegExp(
  r"""['"]([a-z][A-Za-z0-9]*[.](?:[A-Za-z0-9.@:_-]|\$\{(?:[^{}]|\{[^{}]*\})*\}|\$\w+)+)['"]""",
);
final _single = RegExp(r"""_values\[['"](\w+)['"]\]""");
final _hole = RegExp(r'\$\{((?:[^{}]|\{[^{}]*\})*)\}|\$(\w+)');

Iterable<String>? _meanings(String key, String hole) {
  if (key.startsWith('a11y.')) return ReadingSettings.accessibility;
  if (key.startsWith('alerts.pref.notify.')) {
    return AlertPolicy.preferences.map((name) => name.split('.').last);
  }
  if (key.startsWith('alerts.pref.')) return AlertPolicy.preferences;
  if (hole.startsWith('ownerKey(')) return [_reader, _display];
  if (hole.startsWith('sha256.')) return ['0' * 64];
  return switch (hole) {
    'owner' => [_reader, _display],
    'k' when key.contains('@') => ReadingSettings.page,
    'k' => {...ReadingSettings.page, ...ReadingSettings.focus},
    'own' => ['reader-1.book-1'],
    'reader' => ['reader-1'],
    'use.name' => OnlineUse.values.map((use) => use.name),
    'series' || '_series' => ['series:one', 'book:one'],
    'book' || 'id' || 'thread' => ['one-1'],
    _ => null,
  };
}

List<String> _filled(String key) {
  final hole = _hole.firstMatch(key);
  if (hole == null) return [key];
  final meanings = _meanings(key, hole[1] ?? hole[2]!);
  if (meanings == null) {
    fail(
      'What does ${hole[0]} stand for in the stored key $key? '
      'Give _meanings an example of it.',
    );
  }
  return [
    for (final one in meanings)
      ..._filled(key.replaceRange(hole.start, hole.end, one)),
  ];
}

Map<String, String> _keys() {
  final found = <String, String>{};
  final sources = Directory('lib')
      .listSync(recursive: true)
      .whereType<File>()
      .where((file) => file.path.endsWith('.dart'))
      .where((file) => !file.path.endsWith('.g.dart'))
      .where(
        (file) => !file.path.startsWith(RegExp('lib/(studio|experiments)/')),
      );
  for (final source in sources) {
    final text = source.readAsStringSync();
    for (final match in [
      ..._dotted.allMatches(text),
      ..._single.allMatches(text),
    ]) {
      final key = match[1]!;
      if (key.endsWith('.') ||
          _file.hasMatch(key) ||
          _startsOfKeys.contains(key) ||
          [..._keptElsewhere.keys, ..._notKept.keys].any(key.startsWith)) {
        continue;
      }
      for (final filled in _filled(key)) {
        found[filled] = source.path;
      }
    }
  }
  return found;
}

void main() {
  final keys = _keys();

  test('the keys are found in the source', () {
    expect(
      keys.keys,
      containsAll([
        'serverName',
        'alerts.pref.notify.helpers',
        'films.aside',
        'menu.beside',
        'notes.waiting.$_reader',
        'places.left.$_reader',
        'reader.waiting.$_display',
        'reader.theme@one-1',
        'saved.books',
      ]),
    );
    expect(keys.length, greaterThan(100));
  });

  for (final MapEntry(key: host, value: open) in PhoneStore.kinds.entries) {
    final phone = open();
    bool onTv(String key) => key.contains(_display);
    bool used(String key) => host == 'Android'
        ? !(onTv(key) && _neverOnTv.any(key.startsWith)) &&
              !(!onTv(key) && key.startsWith(_onlyOnTv))
        : !onTv(key) && !key.startsWith(_onlyOnTv);

    test('$host accepts every key the app keeps something under', () {
      final refused = {
        for (final MapEntry(:key, :value) in keys.entries)
          if (used(key) && !phone.keeps.hasMatch(key)) key: value,
      };
      expect(
        refused,
        isEmpty,
        reason:
            'Add these to displayKey in AppDelegate.swift and '
            'MainActivity.java. A name that is not a stored key belongs in '
            '_notKept.',
      );
    });

    test('$host clears away everything kept for one reader', () {
      expect(
        [
          for (final key in keys.keys)
            if (used(key) &&
                key.contains(_reader) &&
                !phone.erases.hasMatch(key))
              key,
        ],
        isEmpty,
        reason: 'Add these to personal in LockBridge.',
      );
    });
  }

  test('one key a phone refuses leaves the others readable', () async {
    final asked = <List<String>>[];
    Future<Map<String, String>> phone(List<String> keys) async {
      asked.add(keys);
      if (keys.contains('new.key')) {
        throw PlatformException(code: 'invalid_key');
      }
      return {for (final key in keys) key: 'kept'};
    }

    expect(await readKnown(['mode', 'new.key', 'saved.books'], phone), {
      'mode': 'kept',
      'saved.books': 'kept',
    });
    asked.clear();
    await readKnown(['mode', 'saved.books'], phone);
    expect(asked, hasLength(1));
    await expectLater(
      readKnown(['new.key'], phone),
      throwsA(isA<PlatformException>()),
    );
  });
}
