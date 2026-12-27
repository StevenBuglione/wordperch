import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook/page_draft.dart';
import 'package:wordperch_playground/domain/notebook/steps.dart';

PageBlock line(String id, String text, {bool agent = false}) =>
    PageBlock(id: id, text: text, byAgent: agent);

NotePage pageOf(List<PageBlock> blocks, {int revision = 1}) => NotePage(
  card: PageCard({'id': 'p', 'title': 'Tides', 'revision': revision}),
  blocks: blocks,
);

List<String> texts(NotePage page) => [for (final b in page.blocks) b.text];

void main() {
  final start = DateTime(2026);
  var made = 0;
  String fresh() => 'fresh${made++}';
  late PageDraft draft;
  setUp(() {
    made = 0;
    draft = PageDraft(
      pageOf([line('a', 'One'), line('b', 'Two'), line('c', 'Three')]),
      fresh,
    );
  });

  void type(String id, String text, [int ms = 0]) => draft.write(
    draft.page.block(id)!.written(text),
    start.add(Duration(milliseconds: ms)),
  );

  test('quick typing in one line is one step to send and one to undo', () {
    type('a', 'One m');
    type('a', 'One mo', 80);
    type('a', 'One more', 160);
    expect(draft.pending, hasLength(1));
    expect(draft.undo(), Undone.all);
    expect(texts(draft.page), ['One', 'Two', 'Three']);
    expect(draft.canUndo, isFalse);
    expect(draft.redo(), Undone.all);
    expect(texts(draft.page).first, 'One more');
  });

  test('what a page is about is one step, goes back and is sent last', () {
    draft
      ..act(const [KindPage(PageKind.idea)])
      ..rename('The ferryman', start)
      ..act(const [KindPage(PageKind.person)]);
    expect(draft.page.card.kind, PageKind.person);
    expect(operations(draft.base, draft.pending), [
      {'type': 'title', 'title': 'The ferryman'},
      {'type': 'kind', 'kind': 'person'},
    ]);
    final kept = draft.pending.last.toJson();
    expect((PageStep.fromJson(kept)! as KindPage).kind, PageKind.person);
    draft.undo();
    expect(draft.page.card.kind, PageKind.idea);
    draft
      ..undo()
      ..undo();
    expect(draft.page.card.kind, PageKind.page);
    expect(draft.redo(), Undone.all);
    expect(draft.page.card.kind, PageKind.idea);
  });

  test('a pause starts another thing to undo', () {
    type('a', 'One.');
    type('a', 'One. And', 5000);
    draft.undo();
    expect(texts(draft.page).first, 'One.');
    draft.undo();
    expect(texts(draft.page).first, 'One');
  });

  test('undo puts back a removed line, a move and a title', () {
    draft
      ..act(const [RemoveBlock('b')])
      ..act(const [MoveBlock('c', (after: null, near: 0))])
      ..rename('Moon', start);
    expect(texts(draft.page), ['Three', 'One']);
    draft
      ..undo()
      ..undo()
      ..undo();
    expect(texts(draft.page), ['One', 'Two', 'Three']);
    expect(draft.page.title, 'Tides');
  });

  test('a lost connection keeps the batch and what was typed after it', () {
    type('a', 'One more');
    final batch = draft.take('op1')!;
    type('b', 'Two more', 9000);
    expect(draft.take('op2'), same(batch));
    final saved = draft.toJson();
    final later = PageDraft.restore(draft.base, saved, fresh);
    expect(texts(later.page), ['One more', 'Two more', 'Three']);
    expect(later.flying!.id, 'op1');
    later.settled(
      pageOf([
        line('a', 'One more'),
        line('b', 'Two'),
        line('c', 'Three'),
      ], revision: 2),
    );
    expect(texts(later.page), ['One more', 'Two more', 'Three']);
    expect(later.take('op2')!.revision, 2);
  });

  test('text typed while the last batch lands is still there', () {
    type('a', 'One m');
    draft.take('op');
    type('a', 'One more', 5000);
    draft.settled(
      pageOf([
        line('a', 'One m'),
        line('b', 'Two'),
        line('c', 'Three'),
      ], revision: 2),
    );
    expect(texts(draft.page).first, 'One more');
    expect(draft.pending, hasLength(1));
  });

  test(
    'the agent can write around a line but not into the one being typed',
    () {
      draft.hold('b');
      draft.receive(
        pageOf([
          line('a', 'One, tidied', agent: true),
          line('new', 'From the agent', agent: true),
          line('b', 'Two, tidied', agent: true),
          line('c', 'Three'),
        ], revision: 2),
      );
      expect(texts(draft.page), [
        'One, tidied',
        'From the agent',
        'Two',
        'Three',
      ]);
      type('b', 'Two, mine');
      expect(draft.page.block('b')!.text, 'Two, mine');
      draft.hold(null);
      expect(draft.page.block('b')!.text, 'Two, mine');
      expect(texts(draft.page), hasLength(4));
    },
  );

  test('leaving a line untouched shows what the agent made of it', () {
    draft.hold('b');
    draft.receive(
      pageOf([line('a', 'One'), line('b', 'Better', agent: true)], revision: 2),
    );
    expect(draft.page.block('b')!.text, 'Two');
    draft.hold(null);
    expect(draft.page.block('b')!.text, 'Better');
    expect(draft.unsent, isFalse);
  });

  test('a line removed elsewhere stays while it is being typed in', () {
    draft.hold('b');
    draft.receive(pageOf([line('a', 'One'), line('c', 'Three')], revision: 2));
    expect(texts(draft.page), ['One', 'Two', 'Three']);
    type('b', 'Two, still here');
    expect(draft.pending.single, isA<InsertBlock>());
    expect(texts(draft.page), ['One', 'Two, still here', 'Three']);
  });

  test('a conflict with another device of the same reader keeps both', () {
    type('b', 'Two, here');
    draft.take('op');
    draft
      ..refused()
      ..receive(
        pageOf([
          line('a', 'One'),
          line('b', 'Two, on the iPad'),
          line('c', 'Three'),
        ], revision: 4),
      );
    expect(texts(draft.page), [
      'One',
      'Two, here',
      'Two, on the iPad',
      'Three',
    ]);
    expect(draft.take('op2')!.revision, 4);
  });

  test('a conflict with the agent keeps the reader and adds nothing', () {
    type('b', 'Two, here');
    draft.take('op');
    draft
      ..refused()
      ..receive(
        pageOf([
          line('a', 'One'),
          line('b', 'Two, tidied', agent: true),
          line('c', 'Three'),
        ], revision: 4),
      );
    expect(texts(draft.page), ['One', 'Two, here', 'Three']);
  });

  test('undo leaves a line that somebody changed since', () {
    type('b', 'Two, here');
    draft.take('op');
    draft.settled(
      pageOf([
        line('a', 'One'),
        line('b', 'Two, later', agent: true),
        line('c', 'Three'),
      ], revision: 5),
    );
    expect(draft.undo(), Undone.nothing);
    expect(draft.page.block('b')!.text, 'Two, later');
  });

  test('a line made and removed before it was sent is never sent', () {
    draft
      ..act([InsertBlock(line('n', 'New'), (after: 'a', near: 1))])
      ..act(const [RemoveBlock('n')]);
    expect(draft.unsent, isFalse);
  });

  test('a saved batch that nobody raced needs no second read', () {
    draft
      ..act(const [MoveBlock('c', (after: null, near: 0))])
      ..act([InsertBlock(line('n', 'New'), (after: 'b', near: 3))])
      ..rename('Moon', start);
    final batch = draft.take('op')!;
    expect(batch.body, {
      'operationId': 'op',
      'revision': 1,
      'operations': [
        {'type': 'move', 'block': 'c', 'before': 'a'},
        {
          'type': 'insert',
          'block': {'id': 'n', 'kind': 'paragraph', 'text': 'New'},
          'after': 'b',
        },
        {'type': 'title', 'title': 'Moon'},
      ],
    });
    type('n', 'New words', 9000);
    final card = const PageCard({'id': 'p', 'title': 'Moon', 'revision': 2});
    expect(draft.landed(card, [line('n', 'New')]), isTrue);
    expect(texts(draft.page), ['Three', 'One', 'Two', 'New words']);
    expect(draft.take('op2')!.body['operations'], [
      {'type': 'change', 'block': 'n', 'text': 'New words'},
    ]);
    final raced = const PageCard({'id': 'p', 'title': 'Moon', 'revision': 9});
    expect(draft.landed(raced, const []), isFalse);
    expect(draft.unsent, isTrue);
  });

  test('an empty line that tidied itself away leaves nothing to undo', () {
    type('a', 'One more');
    draft
      ..act([InsertBlock(line('n', ''), (after: 'a', near: 1))])
      ..act(const [RemoveBlock('n')], quiet: true);
    expect(draft.undo(), Undone.all);
    expect(texts(draft.page), ['One', 'Two', 'Three']);
  });

  test('an older page from the server changes nothing', () {
    draft.receive(pageOf([line('a', 'Now')], revision: 7));
    draft.receive(pageOf([line('a', 'Before')], revision: 3));
    expect(texts(draft.page), ['Now']);
  });
}
