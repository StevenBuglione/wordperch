import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/data/edition.dart';
import 'package:wordperch_playground/data/notebook.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/study.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/voice.dart';

void main() {
  Api open({bool tv = false, String state = 'standard'}) {
    final api = StudioLibrary(state).open(tv: tv);
    addTearDown(api.close);
    return api;
  }

  test(
    'A sample admin route still requires owner access and rejects TV',
    () async {
      for (final tv in [true, false]) {
        for (final owner in [true, false]) {
          final api = open(tv: tv, state: owner ? 'owner' : 'standard');
          final access = Access(api, browser: true);
          expect((await access.restore())?.role, tv ? 'display' : 'reader');
          expect(await access.owner(), owner && !tv ? isNotNull : isNull);
        }
      }
    },
  );
  test('Reader sign out stays within the disposable client', () async {
    final api = open();
    final access = Access(api, browser: true);
    await api.signOut();
    expect(await access.restore(), isNull);
    expect((await access.entrance()).admin, isFalse);
  });
  test(
    'Notebook uses edition offsets, revision history and reset isolation',
    () async {
      final api = open(), notes = Annotations(api, 'u');
      final source = Editions(api);
      final text = await source.chapter(await source.prepare('test'), 'a');
      final original = (await notes.all('test')).single;
      expect(original.matches(text), isTrue);
      final updated = await notes.edit(original, 'River crossing');
      final version = updated.revision;
      expect(version, original.revision + 1);
      expect((await notes.revisions(updated)).first['body'], 'River crossing');
      final restored = await Notebook(
        notes,
      ).restore(updated, original.revision);
      expect(restored.body, original.body);
      final created = await notes.create(
        'test',
        href: 'a',
        start: 14,
        end: 19,
        text: text,
        body: 'A draft',
        chapter: 1,
      );
      expect(created.matches(text), isTrue);
      expect(
        (await Notebook(
          notes,
        ).page()).entries.any((n) => n['id'] == created.id),
        isTrue,
      );
      expect(
        (await Annotations(open(), 'u').all('test')).single.body,
        original.body,
      );
      await notes.remove(created);
      expect(await notes.all('test'), hasLength(1));
    },
  );
  for (final tv in [false, true]) {
    test('Cited conversations keep their model and history, TV $tv', () async {
      final service = Conversations(open(tv: tv), 'u');
      final model = (await service.models()).forThread(null)!;
      final record = await service.load('crossing');
      expect(
        ((record['messages'] as List).last as Json)['parts'],
        hasLength(2),
      );
      final thread = await service.create('test', model);
      final id = thread['id'] as String;
      await service.send(id, 'Why the bridge?', 'demo', model, []);
      expect((await service.load(id))['messages'], hasLength(2));
      final history = await service.history();
      expect(
        history.map((e) => e['id']),
        unorderedEquals(['maps', 'journal', 'perspective', 'crossing', id]),
      );
      final pinned = history.singleWhere((e) => e['pinned'] == true);
      expect(pinned['id'], 'maps');
      expect((await service.load('maps'))['messages'], hasLength(2));
    });
    test(
      'Sample study uses source-only preparation and checked results, TV $tv',
      () async {
        final study = Study(open(tv: tv), 'u', 'test');
        for (final mode in ['explain', 'recap', 'quiz']) {
          final result = await study.start().read({
            'mode': mode,
            'choice': 'source',
            'noteId': 'n',
          });
          expect(result.mode, mode);
          expect(result.sources.single['quote'], contains('Mara'));
          if (mode == 'quiz') {
            expect((await study.grade(result.session!, 0, [0])).results, [
              true,
            ]);
          } else {
            expect(result.blocks, isNotEmpty);
          }
        }
      },
    );
  }
  testWidgets(
    'Synthetic conversation supplies both halves without audio permission',
    (t) async {
      final talk = sampleConversation(voiceNamed('Sample'), null);
      await talk.start((bookId: 'test', href: 'a', offset: 0));
      await t.pump(const Duration(milliseconds: 300));
      expect(talk.phase, TalkPhase.ready);
      await talk.speak();
      await t.pump(const Duration(milliseconds: 1150));
      expect(talk.lines.single.reader, isTrue);
      await t.pump(const Duration(milliseconds: 1000));
      expect(talk.lines.last.reader, isFalse);
      talk.dispose();
    },
  );
}
