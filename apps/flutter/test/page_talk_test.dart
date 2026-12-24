import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_store.dart';
import 'package:wordperch_playground/data/voice_agents.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/clear_view.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook/spoken_tail.dart';
import 'package:wordperch_playground/domain/notebook/steps.dart';
import 'package:wordperch_playground/reader/voice/conversation.dart';
import 'package:wordperch_playground/reader/voice/open_note.dart';

import 'queue_fixture.dart';
import 'support/fake_pages.dart';
import 'support/voice.dart';

const agent = VoiceAgentInfo(
  id: 'server',
  name_: 'Home voice',
  destination: 'voice.home',
  paidBy: PluginPayer.owner,
  languages: [],
  voices: [],
  typed: true,
  interrupts: true,
  actions: [],
);

Future<void> settle() => Future<void>.delayed(const Duration(milliseconds: 8));

void main() {
  late FakePages remote;
  late PageDesk desk;

  setUp(() {
    remote = FakePages();
    remote.pages['p'] = const NotePage(
      card: PageCard({'id': 'p', 'title': 'Tides', 'revision': 1}),
      blocks: [
        PageBlock(id: 'a', text: 'One'),
        PageBlock(id: 'b', text: 'Two'),
      ],
    );
    desk = PageDesk(
      remote,
      PageStore(MemoryStore(), 'me'),
      calm: Duration.zero,
    );
  });
  tearDown(() => desk.dispose());

  void agentWrites(String text) => remote.elsewhere('p', [
    ...remote.pages['p']!.blocks,
    PageBlock(id: text, text: text, byAgent: true),
  ]);

  testWidgets('what the agent writes is answered for once it is on the page', (
    t,
  ) async {
    final writer = desk.open('p');
    await t.pumpAndSettle();
    final note = OpenNote(desk.reach)..turn((page: 'p', block: 'a'));
    final socket = Socket();
    final talk = Conversation(() async => socket, Device(), agent)..note = note;
    await talk.start((bookId: 'book', href: 'one', offset: 4));
    expect(socket.sent.single, containsPair('pages', true));
    expect(socket.sent.single, containsPair('page', 'p'));
    expect(socket.sent.single, containsPair('block', 'a'));
    socket.say({
      'type': 'connected',
      'numbered': true,
      'live': true,
      'pages': true,
    });
    await t.pump();
    agentWrites('Three');
    socket.say({
      'type': 'wrote',
      'number': 1,
      'page': 'p',
      'change': 'c1',
      'revision': 2,
    });
    await t.pumpAndSettle();
    expect(writer.page!.blocks.last.text, 'Three');
    expect(socket.sent.last, {'type': 'painted', 'number': 1});

    note.turn((page: 'p', block: 'b'));
    expect(socket.sent.last, {'type': 'page', 'page': 'p', 'block': 'b'});
    note.leave('p');
    expect(socket.sent.last, {'type': 'page'});
    socket.say({
      'type': 'wrote',
      'number': 2,
      'page': 'elsewhere',
      'change': 'c2',
      'revision': 9,
    });
    await t.pumpAndSettle();
    expect(socket.sent.last, {'type': 'page'}, reason: 'not on this screen');
    talk.dispose();
    note.dispose();
    desk.close(writer);
    await t.pump(const Duration(seconds: 1));
  });

  testWidgets('the server hears when a note landed out of sight', (t) async {
    final writer = desk.open('p');
    await t.pumpAndSettle();
    final note = OpenNote(desk.reach)
      ..turn((page: 'p', block: null))
      ..settled = () async => Sight.below;
    final socket = Socket();
    final talk = Conversation(() async => socket, Device(), agent)..note = note;
    await talk.start((bookId: 'book', href: 'one', offset: 4));
    socket.say({
      'type': 'connected',
      'numbered': true,
      'live': true,
      'pages': true,
    });
    await t.pump();
    agentWrites('Three');
    socket.say({
      'type': 'wrote',
      'number': 1,
      'page': 'p',
      'change': 'c1',
      'revision': 2,
    });
    await t.pumpAndSettle();
    expect(socket.sent.last, {
      'type': 'painted',
      'number': 1,
      'outOfSight': 'below',
    });
    talk.dispose();
    note.dispose();
    desk.close(writer);
    await t.pump(const Duration(seconds: 1));
  });

  test('the first hint is given once to a reader', () async {
    final kept = MemoryStore();
    PageDesk start(String reader) =>
        PageDesk(FakePages(), PageStore(kept, reader), calm: Duration.zero);
    final first = start('me');
    expect(await first.greet(), isTrue);
    expect(await first.greet(), isFalse);
    first.dispose();
    final again = start('me'), other = start('them');
    expect(await again.greet(), isFalse, reason: 'after a restart');
    expect(await other.greet(), isTrue, reason: 'another reader');
    again.dispose();
    other.dispose();
  });

  test('typing while the agent writes loses neither', () async {
    final writer = desk.open('p');
    await settle();
    writer
      ..hold('a')
      ..write(writer.page!.block('a')!.written('One, as I type'));
    agentWrites('Three');
    expect(await writer.reach(2, 'c1'), isTrue);
    await settle();
    writer.write(writer.page!.block('a')!.written('One, as I typed'));
    await settle();
    for (final page in [writer.page!, remote.pages['p']!]) {
      expect(page.blocks.map((block) => block.text), [
        'One, as I typed',
        'Two',
        'Three',
      ]);
    }
  });

  test('undo takes back the agent’s changes, the newest first', () async {
    final writer = desk.open('p');
    await settle();
    agentWrites('Three');
    await writer.reach(2, 'c1');
    agentWrites('Four');
    await writer.reach(3, 'c2');
    expect(writer.canUndo, isTrue);
    await writer.undo();
    await writer.undo();
    expect(remote.undone, ['c2', 'c1']);
    expect(writer.canUndo, isFalse);
  });

  test('undo goes back through both hands in turn', () async {
    final writer = desk.open('p');
    await settle();
    agentWrites('Three');
    await writer.reach(2, 'c1');
    writer.act(const [RemoveBlock('b')]);
    await settle();
    await writer.undo();
    expect(writer.page!.block('b'), isNotNull);
    expect(remote.undone, isEmpty);
    await writer.undo();
    expect(remote.undone, ['c1']);
  });

  test('a page made only to talk on goes when nothing was written', () async {
    final empty = desk.fresh(book: 'b');
    expect(await empty.bear(), isTrue);
    expect(remote.pages, contains(empty.id));
    desk.close(empty);
    await settle();
    expect(remote.pages.keys, ['p']);

    final kept = desk.fresh(book: 'b');
    await kept.bear();
    remote.elsewhere(kept.id, const [
      PageBlock(id: 'x', text: 'Said aloud', byAgent: true),
    ]);
    desk.close(kept);
    await settle();
    expect(remote.pages[kept.id]!.blocks.single.text, 'Said aloud');
  });

  test('no page is promised without a connection', () async {
    remote.offline = true;
    final writer = desk.fresh();
    expect(await writer.bear(), isFalse);
    remote.offline = false;
    expect(await writer.bear(), isTrue);
  });

  test('a page can still be left after the talk is gone', () {
    final note = OpenNote(desk.reach)..turn((page: 'p', block: null));
    note.dispose();
    expect(() => note.leave('p'), returnsNormally);
  });

  test('a long line shows its end, from a whole sentence or word', () {
    expect(spokenTail(' Short. '), 'Short.');
    final long = '${'word ' * 30}ends here. She waited by the gate.';
    expect(spokenTail(long), 'She waited by the gate.');
    final run = spokenTail('word ' * 60);
    expect(run, startsWith('…word'));
    expect(run.length, lessThanOrEqualTo(111));
  });
}
