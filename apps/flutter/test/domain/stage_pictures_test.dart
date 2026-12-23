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

  test('pages close together share one mark', () {
    final edge = EdgeLayout(chapters, lines: 40);
    final presence = List<double>.filled(40, 0);
    for (final i in [4, 6, 11, 30]) {
      presence[i] = .8;
    }
    final runs = edge.runs(presence);
    expect(
      [for (final run in runs) (run.first, run.last)],
      [(1, 1), (2, 2), (2, 2)],
    );
    expect(runs.first.at, 5);
    expect(edge.runs(List.filled(40, 0)), isEmpty);
  });

  test('a chapter opens at the pages with the person on them', () {
    final edge = EdgeLayout(chapters, lines: 40);
    final presence = List<double>.filled(40, 0)..[32] = 1;
    expect(edge.middle(2, presence), 32);
    expect(edge.middle(1, presence), 4.5);
    expect(edge.middle(9, presence), 0);
  });

  test('the fan keeps every page in order and inside the covers', () {
    for (final (count, left) in [(1, 0.0), (40, .5), (400, 1.0), (0, 1.0)]) {
      for (final open in [0.0, 1.0]) {
        final fan = EdgeFan(count, left: left, at: count / 3, open: open);
        expect(fan.angles, hasLength(count + fan.unread));
        for (var i = 1; i < fan.angles.length; i++) {
          expect(fan.angles[i], lessThan(fan.angles[i - 1]));
        }
        if (fan.angles.isEmpty) continue;
        expect(fan.angles.first, lessThanOrEqualTo(171));
        expect(fan.angles.last, greaterThanOrEqualTo(9));
      }
    }
  });

  test('a finished book has no unread pages', () {
    expect(EdgeFan(40, left: 0).unread, 0);
    expect(EdgeFan(40, left: .01).unread, greaterThan(0));
  });

  test('the spoken chapter has the most room', () {
    double gap(EdgeFan fan, int i) => fan.angles[i] - fan.angles[i + 1];
    final fan = EdgeFan(40, left: .5, at: 10, open: 1);
    expect(gap(fan, 10), greaterThan(gap(fan, 30) * 3));
    expect(fan.nearest(fan.angles[12]), 12);
  });

  test('growth follows the reader’s number', () {
    const six = Growth(start: 2, each: 6, every: 51.3);
    expect(six.after(750) / 1e6, closeTo(19, .4));
    expect(const Growth(start: 2, each: 2, every: 51.3).after(750), 2);
  });

  test('a crowd fills the space only when it no longer fits', () {
    expect(crowdReach(2, 2600), lessThan(.12));
    expect(crowdReach(1000, 2600), inInclusiveRange(.6, .8));
    expect(crowdReach(2600, 2600), 1);
    expect(crowdReach(19e6, 2600), 1);
  });

  test('each band ends where a step of growth ended', () {
    const six = Growth(start: 2, each: 6, every: 51.3);
    expect(six.bands(50), [2, 6, 18, 50]);
    expect(const Growth(start: 2, each: 2, every: 51.3).bands(2), [2]);
    expect(const Growth(start: 2, each: 1, every: 51.3).bands(.5), [.5]);
  });

  test('numbers are written as they are said', () {
    expect(spoken(2), '2');
    expect(spoken(1234), '1,234');
    expect(spoken(18900000), '19 million');
    expect(spoken(1500000), '1.5 million');
  });

  test('the focus rises to the top and the rest keep their order', () {
    TieNode node(String id) => (id: id, name: id, detail: '', line: '');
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
