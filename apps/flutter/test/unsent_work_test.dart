import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/chat_drafts.dart';
import 'package:wordperch_playground/data/note_drafts.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_store.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/unsent_words.dart';
import 'package:wordperch_playground/domain/chat_draft.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';

import 'support/fake_pages.dart';
import 'support/note_draft.dart';
import 'support/phone_store.dart';

void main() {
  final owner = ownerKey(
    Uri.parse('https://books.example'),
    'reader-1',
    display: false,
  );
  Future<void> settle() =>
      Future<void>.delayed(const Duration(milliseconds: 8));

  for (final MapEntry(key: name, value: phone) in PhoneStore.kinds.entries) {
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

    test(
      '$name keeps a half-written note and warns before erasing it',
      () async {
        final kept = phone();
        await NoteDrafts(kept, owner).keep(noteDraft('She lied about the key'));
        final back = await NoteDrafts(kept, owner).find('note-1');
        expect(back?.entry.front, 'She lied about the key');
        expect(back?.source, 'She lied');
        expect(kept.warned.notes, 1);
        await NoteDrafts(kept, owner).keep(noteDraft('She lied'));
        expect(kept.warned.isEmpty, isTrue);
      },
    );

    test('$name keeps an unsent answer and warns before erasing it', () async {
      final kept = phone(), words = UnsentWords(kept, owner);
      await words.keep('line/a', from: ['Mara'], now: ['Mara lied']);
      expect(await UnsentWords(kept, owner).find('line/a', from: ['Mara']), [
        'Mara lied',
      ]);
      expect(kept.warned.notes, 1);
      await words.drop('line/a');
      expect(kept.warned.isEmpty, isTrue);
    });

    test('$name erases what the lock says it erases', () async {
      final kept = phone();
      await rememberOwner(kept, owner);
      await ChatDrafts(kept, owner).keep('thread', const ChatDraft('Hm', []));
      await NoteDrafts(kept, owner).keep(noteDraft('Hm'));
      await UnsentWords(kept, owner).keep('line/a', from: [''], now: ['Hm']);
      await PageStore(kept, owner).keep('p', base: null, steps: const {});
      expect(kept.left, isEmpty);
    });
  }
}
