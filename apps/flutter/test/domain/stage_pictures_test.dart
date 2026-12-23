import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/edge_layout.dart';
import 'package:wordperch_playground/domain/growth.dart';
import 'package:wordperch_playground/domain/sentences.dart';
import 'package:wordperch_playground/domain/ties.dart';

const chapters = [
  (number: 1, title: '', size: 1.0),
  (number: 2, title: '', size: 3.0),
];

EdgePerson person(String id, List<EdgeHit> on) => (id: id, name: id, on: on);

void main() {
  test('longer chapters take more of the edge', () {
    final edge = EdgeLayout(chapters, lines: 40);
    expect(edge.starts, [0, 10]);
    expect(edge.slices, hasLength(40));
    expect(edge.sliceOf(2, 0), 10);
    expect(edge.sliceOf(2, 1), 39);
  });

  test('a name with only a chapter fills it, and one with none fills none', () {
    final edge = EdgeLayout(chapters, lines: 40);
    final whole = person('a', [(chapter: 1, at: null, much: .5)]);
    expect(edge.presence(whole).where((much) => much > 0), hasLength(10));
    expect(edge.chaptersOf(whole), [1]);
    expect(edge.chaptersOf(person('b', const [])), isEmpty);
  });

  test('two people are together only on the same pages', () {
    final edge = EdgeLayout(chapters, lines: 40);
    final one = person('a', [
      (chapter: 1, at: .2, much: 1),
      (chapter: 2, at: .5, much: 1),
    ]);
    final two = person('b', [
      (chapter: 1, at: .8, much: 1),
      (chapter: 2, at: .5, much: 1),
    ]);
    expect(edge.together(one, two), [2]);
  });

  test('growth follows the reader’s number', () {
    const six = Growth(start: 2, each: 6, every: 51.3);
    expect(six.after(750) / 1e6, closeTo(19, .4));
    expect(const Growth(start: 2, each: 2, every: 51.3).after(750), 2);
  });

  test('a thousand points become one', () {
    expect(tally(999), (level: 0, points: 999));
    expect(tally(19e6), (level: 2, points: 19));
  });

  test('numbers are written as they are said', () {
    expect(spoken(2), '2');
    expect(spoken(1234), '1,234');
    expect(spoken(18900000), '19 million');
    expect(spoken(1500000), '1.5 million');
  });

  test('the focus rises to the top and the rest keep their order', () {
    TieNode node(String id) => (id: id, name: id, detail: '');
    final nodes = [node('a'), node('b'), node('c')];
    final first = tieOrder(nodes, 'a', const [], ring: false);
    expect(first, ['a', 'b', 'c']);
    expect(tieOrder(nodes, 'c', first, ring: false), ['c', 'a', 'b']);
    expect(tieOrder(nodes, 'c', first, ring: true), ['a', 'b', 'c']);
  });

  test('short openings stay with the sentence they lead into', () {
    expect(sentencesOf('Tomas. He keeps the trees. And'), [
      'Tomas. He keeps the trees.',
      'And',
    ]);
    expect(sentencesOf(''), isEmpty);
  });
}
