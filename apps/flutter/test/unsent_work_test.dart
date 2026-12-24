import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/chat_drafts.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_store.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/domain/app_lock.dart';
import 'package:wordperch_playground/domain/chat_draft.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';

import 'queue_fixture.dart';
import 'support/fake_pages.dart';

RegExp _rule(String path, String line) => RegExp(
  RegExp(line)
      .firstMatch(File(path).readAsStringSync())![1]!
      .replaceAll(r'\\', r'\')
      .replaceFirst('^wordperch[.]', '^'),
);

class _Phone extends MemoryStore {
  _Phone(this.keeps, this.warns, this.erases);
  final RegExp keeps, warns, erases;

  @override
  Future<void> access(List<String> wanted, Mutation change) {
    if (!wanted.every(keeps.hasMatch)) throw const StorageFailure();
    return super.access(wanted, change);
  }

  UnsentWork get warned => UnsentWork.count({
    for (final MapEntry(:key, :value) in data.entries)
      if (value != null && warns.stringMatch(key) == key) key: value,
  });

  Iterable<String> get left => data.entries
      .where((kept) => kept.value != null && !erases.hasMatch(kept.key))
      .map((kept) => kept.key);
}

void main() {
  const swift = 'ios/Runner', kotlin = 'android/app/src/main';
  final phones = {
    'iPhone': () => _Phone(
      _rule('$swift/AppDelegate.swift', r'func displayKey[^"]*"([^"]+)"'),
      _rule('$swift/LockBridge.swift', r'let unsent = "([^"]+)"'),
      _rule('$swift/LockBridge.swift', r'let personal = "([^"]+)"'),
    ),
    'Android': () => _Phone(
      _rule(
        '$kotlin/java/com/wordperch/app/MainActivity.java',
        r'boolean displayKey[^"]*"([^"]+)"',
      ),
      _rule(
        '$kotlin/kotlin/com/wordperch/app/LockBridge.kt',
        r'val UNSENT = Regex\("([^"]+)"',
      ),
      _rule(
        '$kotlin/kotlin/com/wordperch/app/LockBridge.kt',
        r'val PERSONAL = Regex\("([^"]+)"',
      ),
    ),
  };
  final owner = ownerKey(
    Uri.parse('https://books.example'),
    'reader-1',
    display: false,
  );
  Future<void> settle() =>
      Future<void>.delayed(const Duration(milliseconds: 8));

  for (final MapEntry(key: name, value: phone) in phones.entries) {
    test(
      '$name keeps a page typed offline and warns before erasing it',
      () async {
        final kept = phone();
        final remote = FakePages()
          ..pages['p'] = const NotePage(
            card: PageCard({'id': 'p', 'title': 'Tides', 'revision': 1}),
            blocks: [PageBlock(id: 'a', text: 'One')],
          );
        PageDesk open() =>
            PageDesk(remote, PageStore(kept, owner), calm: Duration.zero);

        final first = open();
        final writer = first.open('p');
        await settle();
        expect(kept.warned.isEmpty, isTrue);
        remote.offline = true;
        writer.write(writer.page!.block('a')!.written('Typed on the train'));
        await settle();
        first.dispose();

        expect(kept.warned.pages, 1);
        final again = open();
        final back = again.open('p');
        await settle();
        expect(back.page!.blocks.single.text, 'Typed on the train');
        expect(kept.warned.pages, 1);

        remote.offline = false;
        back.again();
        await settle();
        expect(remote.pages['p']!.blocks.single.text, 'Typed on the train');
        expect(kept.warned.isEmpty, isTrue);
        again.dispose();
      },
    );

    test('$name keeps an unsent chat and warns before erasing it', () async {
      final kept = phone();
      await rememberOwner(kept, owner);
      await ChatDrafts(
        kept,
        owner,
      ).keep('thread', const ChatDraft('Why did she leave?', []));
      expect(
        (await ChatDrafts(kept, owner).read('thread'))?.text,
        'Why did she leave?',
      );
      expect(kept.warned.chats, 1);
      await ChatDrafts(kept, owner).keep('thread', const ChatDraft('', []));
      expect(kept.warned.isEmpty, isTrue);
    });

    test('$name erases what the lock says it erases', () async {
      final kept = phone();
      await rememberOwner(kept, owner);
      await ChatDrafts(kept, owner).keep('thread', const ChatDraft('Hm', []));
      await PageStore(kept, owner).keep('p', base: null, steps: const {});
      expect(kept.left, isEmpty);
    });
  }
}
