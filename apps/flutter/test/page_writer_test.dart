import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/notebook/page_desk.dart';
import 'package:wordperch_playground/data/notebook/page_store.dart';
import 'package:wordperch_playground/data/notebook/page_writer.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook/steps.dart';

import 'queue_fixture.dart';
import 'support/fake_pages.dart';

Future<void> settle() => Future<void>.delayed(const Duration(milliseconds: 8));

void main() {
  late FakePages remote;
  late MemoryStore phone;
  late PageDesk desk;
  PageDesk restarted() =>
      PageDesk(remote, PageStore(phone, 'me'), calm: Duration.zero);

  setUp(() {
    remote = FakePages();
    remote.pages['p'] = const NotePage(
      card: PageCard({'id': 'p', 'title': 'Tides', 'revision': 1}),
      blocks: [
        PageBlock(id: 'a', text: 'One'),
        PageBlock(id: 'b', text: 'Two'),
      ],
    );
    phone = MemoryStore();
    desk = restarted();
  });
  tearDown(() => desk.dispose());

  List<String> server(String id) => [
    for (final block in remote.pages[id]!.blocks) block.text,
  ];
  void type(PageWriter writer, String id, String text) =>
      writer.write(writer.page!.block(id)!.written(text));

  test(
    'words reach the server and leave nothing behind on the phone',
    () async {
      final writer = desk.open('p');
      await settle();
      type(writer, 'a', 'One more');
      await settle();
      expect(server('p'), ['One more', 'Two']);
      expect(writer.unsent, isFalse);
      expect(phone.data.values.nonNulls, isEmpty);
    },
  );

  test('words typed without a connection survive closing the app', () async {
    final writer = desk.open('p');
    await settle();
    remote.offline = true;
    type(writer, 'a', 'Kept');
    desk.close(writer);
    await settle();
    expect(writer.trouble, PageTrouble.waiting);
    desk.dispose();
    remote.offline = false;
    desk = restarted();
    await desk.resume();
    await settle();
    expect(server('p'), ['Kept', 'Two']);
    expect(phone.data.values.nonNulls, isEmpty);
  });

  test('a lost answer doesn’t write the same words twice', () async {
    final writer = desk.open('p');
    await settle();
    remote.dropReply = true;
    writer.act(const [
      InsertBlock(PageBlock(id: 'n', text: 'New'), (after: 'a', near: 1)),
    ]);
    await settle();
    expect(writer.trouble, PageTrouble.waiting);
    writer.again();
    await settle();
    expect(server('p'), ['One', 'New', 'Two']);
    expect(writer.unsent, isFalse);
  });

  test('a page changed elsewhere takes both changes', () async {
    final writer = desk.open('p');
    await settle();
    remote.elsewhere('p', const [
      PageBlock(id: 'a', text: 'One, tidied', byAgent: true),
      PageBlock(id: 'b', text: 'Two, tidied', byAgent: true),
    ]);
    type(writer, 'b', 'Two, mine');
    await settle();
    expect(server('p'), ['One, tidied', 'Two, mine']);
    expect(writer.page!.blocks.first.text, 'One, tidied');
  });

  test('a page deleted elsewhere comes back with the words on it', () async {
    final writer = desk.open('p');
    await settle();
    remote.pages.clear();
    type(writer, 'b', 'Don’t lose me');
    await settle();
    expect(writer.id, isNot('p'));
    expect(server(writer.id), ['One', 'Don’t lose me']);
    expect(remote.pages[writer.id]!.title, 'Tides');
  });

  test('a server that can’t change what a page is about still keeps the '
      'writing', () async {
    remote.knowsKind = false;
    final writer = desk.open('p');
    await settle();
    writer.act(const [KindPage(PageKind.idea)]);
    type(writer, 'a', 'One more');
    await settle();
    expect(server('p'), ['One more', 'Two']);
    expect(writer.trouble, isNull);
    expect(writer.unsent, isFalse);
    expect(writer.page!.card.kind, PageKind.page);
    type(writer, 'b', 'Two more');
    await settle();
    expect(server('p'), ['One more', 'Two more']);
    writer.act(const [KindPage(PageKind.person)]);
    await settle();
    expect(writer.unsent, isFalse);
    expect(phone.data.values.nonNulls, isEmpty);
  });

  test('a choice left on the phone doesn’t hold back later words', () async {
    var writer = desk.open('p');
    await settle();
    remote.offline = true;
    writer.act(const [KindPage(PageKind.idea)]);
    type(writer, 'a', 'Typed away');
    await settle();
    desk.dispose();
    remote
      ..offline = false
      ..knowsKind = false;
    desk = restarted();
    await desk.resume();
    await settle();
    expect(server('p'), ['Typed away', 'Two']);
    expect(phone.data.values.nonNulls, isEmpty);
    writer = desk.open('p');
    await settle();
    type(writer, 'b', 'And on');
    await settle();
    expect(server('p'), ['Typed away', 'And on']);
  });

  test('a page an older server made comes back as what it was about', () async {
    remote
      ..knowsKind = false
      ..pages['p'] = remote.pages['p']!.copy(
        card: remote.pages['p']!.card.having({'kind': 'person'}),
      );
    var writer = desk.open('p');
    await settle();
    remote.pages.clear();
    type(writer, 'b', 'Still here');
    await settle();
    expect(remote.pages[writer.id]!.card.kind, PageKind.person);
    expect(server(writer.id), ['One', 'Still here']);

    remote.pages['q'] = const NotePage(
      card: PageCard({
        'id': 'q',
        'title': 'All of it',
        'kind': 'book',
        'revision': 1,
      }),
      blocks: [PageBlock(id: 'c', text: 'Three')],
    );
    writer = desk.open('q');
    await settle();
    remote.pages.clear();
    type(writer, 'c', 'Three more');
    await settle();
    expect(remote.pages[writer.id]!.card.kind, PageKind.page);
    expect(server(writer.id), ['Three more']);
  });

  test('words the server won’t take stay on the phone and say so', () async {
    final writer = desk.open('p');
    await settle();
    remote.refuse = 422;
    type(writer, 'a', 'Odd');
    await settle();
    expect(writer.trouble, PageTrouble.refused);
    expect(writer.page!.blocks.first.text, 'Odd');
    expect(await desk.store.unsent(), ['p']);
    remote.refuse = null;
    writer.again();
    await settle();
    expect(server('p').first, 'Odd');
    expect(writer.trouble, isNull);
  });

  test(
    'a new page on a book that can’t be opened waits for the book',
    () async {
      remote.closedBooks.add('b');
      final writer = desk.fresh(book: 'b')
        ..act(const [
          InsertBlock(PageBlock(id: 'x', text: 'Mine'), (after: null, near: 0)),
        ]);
      await settle();
      final id = writer.id;
      expect(writer.trouble, PageTrouble.waiting);
      expect(remote.tried, 1);
      expect(await desk.store.unsent(), [id]);

      remote.closedBooks.clear();
      desk.dispose();
      desk = restarted();
      await desk.resume();
      await settle();
      expect(remote.pages.keys, ['p', id]);
      expect(server(id), ['Mine']);
      expect(phone.data.values.nonNulls, isEmpty);
    },
  );

  test('a new page nobody wrote on leaves nothing', () async {
    final empty = desk.fresh(book: 'b');
    desk.close(empty);
    await settle();
    expect(remote.pages.keys, ['p']);
    final written = desk.fresh(book: 'b')
      ..act(const [
        InsertBlock(PageBlock(id: 'x', text: 'Hello'), (after: null, near: 0)),
      ]);
    desk.close(written);
    await settle();
    expect(server(written.id), ['Hello']);
    expect(remote.pages[written.id]!.card.book, 'b');
  });

  test('undo takes back what the agent just did before older typing', () async {
    remote.past.add((
      id: 'before',
      byReader: true,
      summary: null,
      made: 1,
      undone: false,
      madePage: false,
    ));
    final writer = desk.open('p');
    await settle();
    type(writer, 'a', 'Typed');
    await settle();
    remote.elsewhere('p', const [
      PageBlock(id: 'a', text: 'Typed'),
      PageBlock(id: 'b', text: 'Agent', byAgent: true),
    ]);
    await writer.arrived(9, 'agents');
    expect(writer.page!.blocks.last.text, 'Agent');
    expect(await writer.undo(), UndoResult.all);
    expect(remote.undone, ['agents']);
    expect(await writer.undo(), UndoResult.all);
    expect(writer.page!.blocks.first.text, 'One');
    expect(await writer.undo(), UndoResult.all);
    expect(remote.undone, ['agents', 'before']);
    expect(writer.canUndo, isFalse);
  });

  test('a phone that can’t keep words says so instead of pretending', () async {
    final writer = desk.open('p');
    await settle();
    remote.offline = phone.denied = true;
    type(writer, 'a', 'Risky');
    await settle();
    expect(writer.trouble, PageTrouble.unkept);
  });

  test('words typed just before a delete come back with the page', () async {
    final writer = desk.open('p');
    await settle();
    type(writer, 'a', 'Last thought');
    expect(await desk.delete(writer), 'deleted');
    expect(remote.removed['p']!.blocks.first.text, 'Last thought');
  });

  test('a delete without a connection keeps the page and the words', () async {
    final writer = desk.open('p');
    await settle();
    remote.offline = true;
    type(writer, 'a', 'Still here');
    await expectLater(desk.delete(writer), throwsA(isA<ApiFailure>()));
    expect(writer.unsent, isTrue);
    expect(writer.page!.block('a')!.text, 'Still here');
  });

  test('a full page and a full notebook are told apart', () async {
    for (final (code, trouble) in [
      ('notebook_page_full', PageTrouble.full),
      ('notebook_full', PageTrouble.crowded),
    ]) {
      final writer = desk.open('p');
      await settle();
      remote
        ..refuse = 409
        ..refusal = code;
      type(writer, 'a', code);
      await settle();
      expect(writer.trouble, trouble);
      expect(writer.unsent, isTrue);
      remote.refuse = null;
      writer.again();
      await settle();
      expect(server('p').first, code);
      desk.close(writer);
    }
  });

  test('an undo that came too late says so', () async {
    remote.expired = true;
    expect(await desk.undo('old'), UndoResult.expired);
    remote
      ..expired = false
      ..offline = true;
    expect(await desk.undo('old'), UndoResult.unreachable);
  });
}
