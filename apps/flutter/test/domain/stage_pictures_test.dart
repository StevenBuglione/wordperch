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

  test('two people are only said to be apart when it is certain', () {
    final edge = EdgeLayout(chapters, lines: 40);
    EdgePerson at(String id, List<(int, double)> on) => person(id, [
      for (final (chapter, at) in on) (chapter: chapter, at: at, much: 1.0),
    ]);
    final one = at('a', [(1, .2)]);
    expect(edge.meeting(one, at('b', [(1, .2)])), (Meeting.pages, 1));
    expect(edge.meeting(one, at('b', [(1, .8)])), (Meeting.chapters, 1));
    expect(edge.meeting(one, at('b', [(2, .2)])), (Meeting.never, 0));
    expect(edge.meeting(one, at('b', [])), (Meeting.unknown, 0));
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
    const six = Growth(start: 2, each: 6, every: 51.3, per: 2);
    expect(six.after(750) / 1e6, closeTo(19, .4));
    expect(const Growth(start: 2, each: 2, every: 51.3, per: 2).after(750), 2);
  });

  test('a count doubles, or grows as many times as the control says', () {
    expect(const Growth(start: 1, each: 2, every: 1).after(6), 64);
    expect(const Growth(start: 1, each: 3, every: 1).after(4), 81);
    expect(const Growth(start: 1, each: 1, every: 1).after(6), 1);
  });

  test('a crowd fills the space only when it is a crowd', () {
    expect(crowdReach(2), inInclusiveRange(.2, .3));
    expect(crowdReach(100), inInclusiveRange(.5, .7));
    expect(crowdReach(1200), 1);
    expect(crowdReach(19e6), 1);
  });

  test('a point stands for more only when the points no longer fit', () {
    expect(crowdUnit(2), 1);
    expect(crowdUnit(2000), 1);
    expect(crowdUnit(3200), 10);
    expect(crowdUnit(19e6), 10000);
    for (final count in [1.0, 900.0, 2999.0, 3000.0, 5e7, 3e12]) {
      final (:unit, :next) = crowdScale(count);
      expect(count / unit, lessThanOrEqualTo(crowdMost));
      expect(next, inInclusiveRange(0, 1));
    }
    expect(crowdScale(2999.99).next, closeTo(1, .001));
    expect(crowdScale(3000).next, 0);
  });

  test('each band ends where a step of growth ended', () {
    const six = Growth(start: 2, each: 6, every: 51.3, per: 2);
    expect(six.bands(50), [2, 6, 18, 50]);
    expect(const Growth(start: 2, each: 2, every: 51.3, per: 2).bands(2), [2]);
    expect(const Growth(start: 2, each: 1, every: 51.3, per: 2).bands(.5), [
      .5,
    ]);
  });

  test('numbers are written as they are said', () {
    expect(spoken(2), '2');
    expect(spoken(1234), '1,234');
    expect(spoken(18900000), '19 million');
    expect(spoken(1500000), '1.5 million');
  });

  group('ties', () {
    TieNode node(String id) => (id: id, name: id, detail: '', line: '');
    TieLink link(String from, String to, {bool cause = false}) =>
        (from: from, to: to, label: '', cause: cause, imagined: false);
    final nodes = [node('a'), node('b'), node('c'), node('d')];
    final links = [link('a', 'b'), link('a', 'c'), link('a', 'd')];

    test('the two being talked about stand out and the rest wait', () {
      final scene = tieScene(nodes, links, 'a', lit: {'c', 'a'});
      expect(scene.head, 'a');
      expect(scene.beside, ['c']);
      expect(scene.resting, ['b', 'd']);
    });

    test('one lit name brings the tie to the focus, or its own ties', () {
      final toFocus = tieScene(nodes, links, 'a', lit: {'c'});
      expect(toFocus.head, 'a');
      expect(toFocus.beside, ['c']);
      final its = tieScene(nodes, links, 'c', lit: {'c'});
      expect(its.head, 'c');
      expect(its.beside, ['a']);
      final round = [
        link('a', 'b', cause: true),
        link('b', 'c', cause: true),
        link('c', 'a', cause: true),
      ];
      final next = tieScene(nodes, round, null, lit: {'b'}, ring: true);
      expect(next.head, 'b');
      expect(next.beside, ['c']);
    });

    test('with nobody singled out, the focus leads everyone', () {
      final scene = tieScene(nodes, links, 'b');
      expect(scene.head, 'b');
      expect(scene.beside, ['a', 'c', 'd']);
      expect(scene.resting, isEmpty);
    });

    test('a tie without the focus is led by whoever joins it most', () {
      final more = [...links, link('b', 'c'), link('c', 'd')];
      final scene = tieScene(nodes, more, 'a', lit: {'b', 'c', 'd'});
      expect(scene.head, 'c');
      expect(scene.beside, ['b', 'd']);
    });

    test('ties already told stay beside the one being told', () {
      final scene = tieScene(
        nodes,
        links,
        'a',
        lit: {'a', 'd'},
        seen: [('a', 'c'), ('a', 'b')],
      );
      expect(scene.beside, ['c', 'b', 'd']);
      expect(scene.past, {'c', 'b'});
      expect(scene.resting, isEmpty);
    });

    test('a told tie follows whoever leads next, and only theirs', () {
      final scene = tieScene(
        nodes,
        links,
        'd',
        lit: {'d', 'c'},
        seen: [('a', 'b'), ('a', 'd')],
      );
      expect(scene.beside, ['a', 'c']);
      expect(scene.past, {'a'});
      expect(scene.resting, ['b']);
    });

    test('an opened person stands alone', () {
      final scene = tieScene(nodes, links, 'a', lit: {'a', 'b'}, open: 'd');
      expect(scene.head, 'd');
      expect(scene.beside, isEmpty);
      expect(scene.resting, ['a', 'b', 'c']);
    });

    test('a cause comes before what it leads to', () {
      final round = [
        link('a', 'b', cause: true),
        link('b', 'c', cause: true),
        link('c', 'a', cause: true),
      ];
      final scene = tieScene(nodes, round, null, lit: {'a', 'c'}, ring: true);
      expect(scene.head, 'c');
      expect(scene.beside, ['a']);
    });

    test('a large cast never crowds the screen, and nobody is lost', () {
      final many = [for (var i = 0; i < 12; i++) node('$i')];
      final scene = tieScene(many, const [], '3');
      expect(scene.beside, hasLength(4));
      expect(
        {scene.head, ...scene.beside, ...scene.resting},
        {for (final each in many) each.id},
      );
    });

    test('unknown ids and an empty cast are harmless', () {
      expect(tieScene(const [], links, 'a').head, isNull);
      expect(tieScene(nodes, links, 'z', lit: {'y'}, open: 'x').head, 'a');
    });
  });

  test('short openings stay with the sentence they lead into', () {
    expect(sentencesOf('Tomas. He keeps the trees. And'), [
      'Tomas. He keeps the trees.',
      'And',
    ]);
    expect(sentencesOf(''), isEmpty);
  });

  test('a title before a name does not end a sentence', () {
    expect(
      sentencesOf('Charlotte will marry Mr. Collins. Mrs. Bennet is furious.'),
      ['Charlotte will marry Mr. Collins.', 'Mrs. Bennet is furious.'],
    );
  });
}
