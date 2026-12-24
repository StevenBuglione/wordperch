import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/editing.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook/steps.dart';

NotePage pageOf(List<PageBlock> blocks) =>
    NotePage(card: const PageCard({'id': 'p'}), blocks: blocks);
List<String> shown(NotePage page) => [
  for (final b in page.blocks) '${b.wire}:${b.text}',
];

void main() {
  final page = pageOf(const [
    PageBlock(id: 'a', text: 'Mara trusts the map'),
    PageBlock(id: 'b', wire: 'list', text: 'Tides'),
    PageBlock(
      id: 'c',
      wire: 'passage',
      text: 'The bridge had gone.',
      sources: [
        {'kind': 'passage', 'href': 'x', 'start': 1, 'end': 9},
      ],
    ),
    PageBlock(id: 'd', text: 'After'),
  ]);

  test('return splits a line at the caret and a list goes on', () {
    final split = breakLine(page, 'a', 4, 'n');
    expect(shown(replay(page, split.steps)).take(2), [
      'paragraph:Mara',
      'paragraph: trusts the map',
    ]);
    expect(split.caret, (block: 'n', offset: 0));
    final item = breakLine(page, 'b', 5, 'n');
    expect(shown(replay(page, item.steps))[2], 'list:');
    final after = replay(page, item.steps);
    expect(
      shown(replay(after, breakLine(after, 'n', 0, 'm').steps))[2],
      'paragraph:',
    );
  });

  test('deleting back joins lines, and never eats the book’s words', () {
    final plain = joinBack(page, 'b');
    expect(shown(replay(page, plain.steps))[1], 'paragraph:Tides');
    final two = pageOf(const [
      PageBlock(id: 'a', text: 'One '),
      PageBlock(id: 'b', text: 'two'),
    ]);
    final joined = joinBack(two, 'b');
    expect(shown(replay(two, joined.steps)), ['paragraph:One two']);
    expect(joined.caret, (block: 'a', offset: 4));
    expect(joinBack(two, 'a').steps, isEmpty);
    expect(page.blocks[2].typed, isFalse);
  });

  test('pasted lines become lines', () {
    var n = 0;
    final pasted = pasteLines(page, 'a', 'One\n\nTwo\nThree', () => 'n${n++}');
    expect(shown(replay(page, pasted.steps)).take(3), [
      'paragraph:One',
      'paragraph:Two',
      'paragraph:Three',
    ]);
    expect(pasted.caret, (block: 'n1', offset: 5));
  });

  test('a line moves one place, or to either end, without dragging', () {
    List<String> ids(List<PageStep> steps) => [
      for (final b in replay(page, steps).blocks) b.id,
    ];
    expect(ids(movedBy(page, 'b', 1)), ['a', 'c', 'b', 'd']);
    expect(ids(movedBy(page, 'b', -1)), ['b', 'a', 'c', 'd']);
    expect(movedBy(page, 'a', -1), isEmpty);
    expect(movedBy(page, 'd', 1), isEmpty);
    expect(ids(movedTo(page, 'a', 3)), ['b', 'c', 'd', 'a']);
    expect(ids(movedTo(page, 'd', 0)), ['d', 'a', 'b', 'c']);
    expect(movedTo(page, 'b', 1), isEmpty);
  });

  test('numbers follow their own run', () {
    final numbered = pageOf(const [
      PageBlock(id: 'a', wire: 'ordered'),
      PageBlock(id: 'b', wire: 'ordered'),
      PageBlock(id: 'c'),
      PageBlock(id: 'd', wire: 'ordered'),
    ]);
    expect([0, 1, 3].map((i) => numberOf(numbered, i)), [1, 2, 1]);
  });

  test('bold words and links stay with their words', () {
    const look = {'bold': true};
    const block = PageBlock(
      id: 'a',
      text: 'The tide turns twice',
      marks: [(end: 4, look: {}), (end: 8, look: look)],
    );
    List<Object?> spans(PageBlock b) => b.toInput()['spans'] as List? ?? [];
    expect(spans(block.written('Now the tide turns twice')), [
      {'end': 8},
      {'end': 12, 'marks': look},
    ]);
    expect(spans(block.written('The high tide turns twice')), [
      {'end': 4},
      {'end': 13, 'marks': look},
    ]);
    expect(spans(block.written('The')), isEmpty);
    final split = pageOf(const [block]);
    final broken = replay(split, breakLine(split, 'a', 6, 'n').steps);
    expect(spans(broken.blocks[1]), [
      {'end': 2, 'marks': look},
    ]);
    final whole = replay(broken, joinBack(broken, 'n').steps).blocks.single;
    expect(whole.text, block.text);
    expect(spans(whole).last, {'end': 8, 'marks': look});
  });

  test('a kind this app doesn’t know keeps its text and is left alone', () {
    final odd = PageBlock.fromJson(const {
      'id': 'z',
      'kind': 'hologram',
      'text': 'A bridge in light',
      'fields': {'depth': 3},
      'author': 'agent',
    });
    expect(odd.kind, isNull);
    expect(odd.typed, isFalse);
    expect(odd.toJson()['kind'], 'hologram');
    expect(odd.toJson()['fields'], {'depth': 3});
  });
}
