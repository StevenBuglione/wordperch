import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/chat_drafts.dart';
import 'package:wordperch_playground/data/note_drafts.dart';
import 'package:wordperch_playground/data/notebook/page_store.dart';
import 'package:wordperch_playground/data/offline/saved_books.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/data/recent_finds.dart';
import 'package:wordperch_playground/data/recent_searches.dart';
import 'package:wordperch_playground/data/unread_chats.dart';
import 'package:wordperch_playground/data/unsent_words.dart';
import 'package:wordperch_playground/native/installation.dart';

import 'queue_fixture.dart';

class _Asked extends MemoryStore {
  final keys = <String>{};
  @override
  Future<void> access(List<String> wanted, Mutation change) {
    keys.addAll(wanted);
    return super.access(wanted, change);
  }
}

String _rule(String path, RegExp line) {
  final found = line.firstMatch(File(path).readAsStringSync());
  return found![1]!.replaceAll(r'\\', r'\');
}

void main() {
  final hosts = {
    'iPhone': _rule(
      'ios/Runner/AppDelegate.swift',
      RegExp(r'func displayKey[^"]*"([^"]+)"'),
    ),
    'Android': _rule(
      'android/app/src/main/java/com/wordperch/app/MainActivity.java',
      RegExp(r'boolean displayKey[^"]*"([^"]+)"'),
    ),
  };
  for (final MapEntry(key: host, value: rule) in hosts.entries) {
    test('$host accepts every setting a book is opened with', () async {
      final asked = <String>[];
      await ReadingSettings.open(
        'book',
        reader: 'reader',
        series: 'series:one',
        read: (keys) async {
          asked.addAll(keys);
          return {};
        },
      );
      await ReadingSettings.open(
        null,
        read: (keys) async {
          asked.addAll(keys);
          return {};
        },
      );
      expect(asked, contains('reader.turn@book'));
      final allowed = RegExp('^(?:$rule)\$');
      expect(asked.where((key) => !allowed.hasMatch(key)), isEmpty);
      expect(allowed.hasMatch('session.cookies'), isFalse);
    });

    test('$host accepts everything kept for the reader', () async {
      final store = _Asked();
      final owner = ownerKey(
        Uri.parse('https://books.example'),
        'reader-1',
        display: false,
      );
      await rememberOwner(store, owner);
      await RecentSearches(store, owner).load();
      await RecentFinds(store, owner).load();
      await ChatDrafts(store, owner).read('thread');
      await NoteDrafts(store, owner).find('note');
      await UnsentWords(store, owner).find('line/a', from: const ['']);
      await UnreadChats(store, owner).read();
      await lastReader(store, Uri.parse('https://books.example'));
      final pages = PageStore(store, owner);
      await pages.firstTime();
      await pages.unsent();
      await pages.read('page-1');
      expect(store.data['notes.lastReader'], owner);
      expect(
        store.keys,
        containsAll([
          'search.found',
          'chat.drafts.$owner',
          'notes.drafts.$owner',
          'notes.words.$owner',
          'chat.unread.$owner',
          'notebook.page.$owner.page-1',
        ]),
      );
      final allowed = RegExp('^(?:$rule)\$');
      expect(store.keys.where((key) => !allowed.hasMatch(key)), isEmpty);
    });
  }

  test('Android has a change on the disk before it says so', () {
    final host = File(
      'android/app/src/main/java/com/wordperch/app/MainActivity.java',
    ).readAsStringSync();
    for (final call in ['writeDisplay', 'keepServer', 'settleSecrets']) {
      final from = host.indexOf('case "$call":');
      final handled = host.substring(from, host.indexOf('break;', from));
      expect(handled, contains('SettledWrites.settle(result, '));
      expect(handled, isNot(contains('result.success')));
    }
  });

  test('only work that is off the main thread waits for the disk', () {
    final waits = {
      for (final file
          in Directory('android/app/src/main')
              .listSync(recursive: true)
              .whereType<File>()
              .where((it) => RegExp(r'\.(java|kt)$').hasMatch(it.path)))
        file.uri.pathSegments.last: '.commit()'
            .allMatches(file.readAsStringSync())
            .length,
    }..removeWhere((_, times) => times == 0);
    const allowed = {
      'SettledWrites.kt': 1,
      'BiometricsBridge.kt': 2,
      'DiagnosticsBridge.kt': 1,
      'MainActivity.java': 1,
      'TvVaultBridge.kt': 4,
    };
    for (final MapEntry(key: file, value: times) in waits.entries) {
      expect(
        times,
        lessThanOrEqualTo(allowed[file] ?? 0),
        reason: '$file waits for the disk; use SettledWrites',
      );
    }
  });

  testWidgets(
    'a sign-in is on the disk of an Android phone before it counts as kept',
    (tester) async {
      final asked = <String>[];
      final settled = <Object?>[];
      final messenger = tester.binding.defaultBinaryMessenger;
      for (final name in [
        'plugins.it_nomads.com/flutter_secure_storage',
        'wordperch/installation',
      ]) {
        final channel = MethodChannel(name);
        messenger.setMockMethodCallHandler(channel, (call) async {
          asked.add(call.method);
          if (call.method == 'settleSecrets') settled.add(call.arguments);
          return call.method == 'readAll' ? <String, String>{} : null;
        });
        addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
      }
      await Vault().write('https://books.example', '[]');
      await Vault().write('https://books.example', null);
      await Vault().clear();
      expect(asked, [
        for (final change in ['write', 'delete', 'deleteAll']) ...[
          change,
          'settleSecrets',
        ],
      ]);
      settled.clear();
      final renewed = Vault(name: 'wordperch.vault.1');
      await renewed.write('https://books.example', '[]');
      await renewed.add('https://books.example', {'other': '1'});
      expect(settled, ['wordperch.vault.1', 'wordperch.vault.1']);
    },
    variant: TargetPlatformVariant.only(TargetPlatform.android),
  );
}
