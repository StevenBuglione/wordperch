import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/note_changes.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/domain/proposal/local.dart';
import 'package:wordperch_playground/domain/proposal/validation.dart';

Json source(String id, String body, int chapter, String passage) => {
  'id': id,
  'bookId': 'one',
  'bookTitle': 'The Keeper',
  'chapter': 'Chapter $chapter',
  'href': 'c$chapter.xhtml#7',
  'revision': 1,
  'quote': passage,
  'kind': 'note',
  'title': 'Chapter $chapter',
  'body': body,
};
final storm = source(
  'a',
  'Why does the lamp go dark?',
  2,
  'The lamp went dark when the storm came.',
);
final lamp = source(
  'b',
  'The keeper relights the lamp. #light',
  10,
  'She climbed the stairs and lit the lamp again.',
);
final saved = source(
  's',
  'The lamp is a promise.\n\n#explanation',
  10,
  lamp['quote'] as String,
);
final catalog = NoteCatalog([storm, lamp, saved]);
final selection = NoteSelection(catalog.entries, catalog);
const link = ProposalPart(
  'Link',
  'a',
  other: 'b',
  text: '#Lamp',
  sources: ['a', 'b'],
);
const tag = ProposalPart('Tag', 'a', text: 'storm');
const title = ProposalPart('Title', 'a', text: 'The dark lamp');
const summary = ProposalPart(
  'Summary',
  'a',
  text: 'The lamp fails in the storm and is lit again later.',
  sources: ['a', 'b'],
);
const card = ProposalPart(
  'Flashcard',
  'a',
  text: 'When does the lamp go dark?',
  answer: 'when the storm came',
  sources: ['a'],
);

CheckedProposal check(List<ProposalPart> parts, {String? layout}) =>
    checkProposal((
      parts: parts,
      layout:
          layout ??
          'root = Stack([${parts.map((p) => "${p.kind}()").join(", ")}])',
    ), selection);

class Store implements NoteChanges {
  final live = <String, Annotation>{
    for (final v in [storm, lamp])
      v['id'] as String: Annotation.fromJson({
        ...v,
        'chapter': 1,
        'start': 7,
        'end': 24,
      }),
  };
  final steps = <String>[];
  final history = <String, Annotation>{};
  final ids = <String>[];
  String? interrupt;
  bool lostReply = false;
  @override
  Annotations get notes => throw UnsupportedError('No queue');
  @override
  void checkReader() {}
  @override
  Future<Annotation?> current(String book, String id) async => live[id];
  @override
  Future<Annotation> change(String id, String body, int expected) async {
    steps.add('change $id $expected');
    if (interrupt == id) {
      interrupt = null;
      throw const ApiFailure(503, 'offline');
    }
    final item = live[id];
    if (item == null || item.revision != expected) {
      throw const ApiFailure(409, 'note_changed');
    }
    history['$id-$expected'] = item;
    final result = live[id] = Annotation.fromJson({
      ...storm,
      'id': id,
      'body': body,
      'start': 7,
      'end': 24,
      'revision': expected + 1,
      'chapter': 1,
    });
    if (lostReply) {
      lostReply = false;
      throw const ApiFailure(0, 'offline');
    }
    return result;
  }

  @override
  Future<Annotation> create(String id, Annotation passage, String body) async {
    ids.add(id);
    final item = live[id] ??= Annotation.fromJson({
      ...storm,
      'id': id,
      'body': body,
      'chapter': 1,
      'start': 7,
      'end': 24,
    });
    if (lostReply) {
      lostReply = false;
      throw const ApiFailure(0, 'offline');
    }
    return item;
  }

  @override
  Future<void> restore(Annotation current, int before) async {
    final id = current.id;
    steps.add('restore $id $before');
    if (live[id]?.revision != current.revision) {
      throw const ApiFailure(409, 'note_changed');
    }
    live[id] = history['$id-$before']!;
  }

  @override
  Future<void> delete(String id) async {
    live.remove(id);
  }
}

void main() {
  test('Local proposer uses selected passages and preserves chapter order', () {
    final reverse = NoteSelection(catalog.entries.reversed, catalog);
    final checked = checkProposal(proposeLocally(reverse), reverse);
    expect(checked.rejected, isEmpty);
    expect(checked.changes.map((c) => c.block), [
      ProposalBlock.link,
      ProposalBlock.summary,
      ProposalBlock.flashcard,
    ]);
    expect(checked.changes[1].value, startsWith('Chapter 2:'));
    expect(checked.changes[2].answer, storm['quote']);
    expect(
      checked.changes.expand((c) => c.targets).map((n) => n.id),
      isNot(contains('s')),
    );
  });
  test('Layout permits at most six known zero-argument components', () {
    for (final layout in [
      'root = Stack([Tag(1)])',
      'root = Stack([Tag(), Tag()])',
      'Tag()',
      'root = Stack([Tag()]) extras',
      ' ' * 241,
    ]) {
      expect(
        check([tag], layout: layout).rejected.single.reason,
        InvalidPart.unreadable,
      );
    }
    expect(check(List.filled(7, tag)).changes, isEmpty);
    expect(check([link, title, tag, summary, card]).changes.length, 5);
    expect(
      check([title]).changes.single.edits.single.after,
      'The dark lamp\n\n${storm['body']}',
    );
    expect(check([card]).changes.single.body, endsWith('\n\n#flashcard'));
  });
  test('Reject unsupported blocks and unverified references independently', () {
    final result = check([
      tag,
      const ProposalPart('Unknown', 'a'),
      const ProposalPart('Title', 's', text: 'New'),
      const ProposalPart('Tag', 'z', text: 'sun'),
      const ProposalPart('Link', 'a', other: 'z', text: 'lamp'),
      const ProposalPart(
        'Flashcard',
        'a',
        text: 'How?',
        answer: 'winter',
        sources: ['a'],
      ),
    ]);
    expect(result.changes.single.block, ProposalBlock.tag);
    expect(result.rejected.map((r) => r.reason), [
      InvalidPart.unknown,
      InvalidPart.saved,
      InvalidPart.unselected,
      InvalidPart.linksUnselected,
      InvalidPart.answer,
    ]);
    expect(check([tag, tag]).rejected.single.reason, InvalidPart.repeat);
    expect(
      check([const ProposalPart('Tag', 'a', text: '#recap')])
          .rejected
          .single
          .reason,
      InvalidPart.tagShape,
    );
    expect(
      check([
        const ProposalPart('Tag', 'a', text: 'yes', sources: ['z']),
      ]).rejected.single.reason,
      InvalidPart.citesUnselected,
    );
  });
  test(
    'Only retry the interrupted half of a link and undo in reverse order',
    () async {
      final store = Store()..interrupt = 'b';
      final run = ChangeRun(check([link]).changes.single, store);
      expect(store.steps, isEmpty);
      await run.apply();
      expect(run.status, ChangeStatus.waiting);
      expect(run.done.single.saved.id, 'a');
      await run.apply();
      expect(store.steps, ['change a 1', 'change b 1', 'change b 1']);
      expect(run.canUndo, isTrue);
      await run.undo();
      expect(store.steps.skip(3), ['restore b 1', 'restore a 1']);
      expect(run.status, ChangeStatus.undone);
      expect(store.live['b']!.body, lamp['body']);
    },
  );
  for (final useNewer in [true, false]) {
    test(
      'On conflict preserve the newer text, apply choice $useNewer',
      () async {
        final store = Store();
        final run = ChangeRun(check([tag]).changes.single, store);
        await store.change('a', 'Other reader', 1);
        await run.apply();
        expect(run.status, ChangeStatus.conflict);
        expect(run.rebased, 'Other reader #storm');
        await run.resolve(useNewer);
        expect(
          store.live['a']!.body,
          useNewer ? 'Other reader #storm' : 'Other reader',
        );
        expect(run.status, useNewer ? ChangeStatus.applied : ChangeStatus.kept);
        if (useNewer) {
          await store.change('a', 'Later still', 3);
          await run.undo();
          expect(run.message, ChangeMessage.undoBlocked);
          expect(store.live['a']!.body, 'Later still');
        }
      },
    );
  }
  test(
    'Lost write replies preserve identity and a changed new note survives undo',
    () async {
      final store = Store()..lostReply = true;
      final run = ChangeRun(check([tag]).changes.single, store);
      await run.apply();
      await run.apply();
      expect(run.status, ChangeStatus.applied);
      expect(store.live['a']!.revision, 2);
      store.lostReply = true;
      final creation = ChangeRun(check([card]).changes.single, store);
      await creation.apply();
      await creation.apply();
      expect(store.ids.length, 2);
      expect(store.ids.toSet().length, 1);
      await store.change(store.ids.first, 'Later words', 1);
      await creation.undo();
      expect(creation.message, ChangeMessage.undoNewChanged);
      expect(store.live[store.ids.first]!.body, 'Later words');
    },
  );
}
