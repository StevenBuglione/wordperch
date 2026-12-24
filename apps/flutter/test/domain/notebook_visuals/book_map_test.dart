import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook_visuals/book_map.dart';

MapThing thing(String id, List<int> chapters) => MapThing(
  id: id,
  name: id,
  kind: ThingKind.person,
  moments: [for (final n in chapters) ThingMoment(n, '$id at $n')],
);

void main() {
  test('a thing and its relations appear, change and end with the chapter', () {
    final map = BookMap(
      [
        thing('a', [1, 5]),
        thing('b', [3]),
      ],
      const [
        MapTie('a', 'b', [
          TieMoment(6, 'forgives'),
          TieMoment(2, 'avoids'),
          TieMoment.ends(9),
        ]),
      ],
    );
    final tie = map.ties.single;
    expect(map.thing('a')!.at(4)!.words, 'a at 1');
    expect(map.thing('a')!.at(5)!.words, 'a at 5');
    expect(map.thing('b')!.at(2), isNull);
    expect(map.tieAt(tie, 2), isNull, reason: 'b is not in the story yet');
    expect(map.tieAt(tie, 3)!.words, 'avoids');
    expect(map.tieAt(tie, 6)!.words, 'forgives');
    expect(map.tieAt(tie, 9), isNull);
    expect((map.first, map.last), (1, 9));
  });

  test('relations with nobody, with oneself or twice over are cleaned up', () {
    final map = BookMap(
      [
        thing('a', [1]),
        thing('b', [1]),
        thing('a', [2]),
        thing('nothing', []),
      ],
      const [
        MapTie('a', 'a', [TieMoment(1, 'x')]),
        MapTie('a', 'zed', [TieMoment(1, 'x')]),
        MapTie('a', 'nothing', [TieMoment(1, 'x')]),
        MapTie('a', 'b', [TieMoment(1, 'meets')]),
        MapTie('b', 'a', [TieMoment(4, 'leaves')]),
      ],
    );
    expect(map.things.map((thing) => thing.id), ['a', 'b']);
    expect(map.ties, hasLength(1));
    expect(map.tieAt(map.ties.single, 4)!.words, 'leaves');
  });

  test('a crowded book keeps the things with the most to say', () {
    final map = BookMap(
      [
        for (var i = 0; i < 40; i++) thing('t$i', [1]),
      ],
      const [
        MapTie('t38', 't39', [TieMoment(1, 'knows')]),
      ],
    );
    expect(map.things, hasLength(24));
    expect(map.things.map((thing) => thing.id), containsAll(['t38', 't39']));
    expect(map.ties, hasLength(1));
  });

  test('the slider covers the whole book when its length is known', () {
    final things = [
      thing('a', [4]),
    ];
    expect(BookMap(things, const [], chapters: 30).last, 30);
    expect(BookMap(things, const [], chapters: 30).first, 1);
    expect(BookMap(things, const []).changes, isFalse);
  });

  test('steps count outward from the thing with the most relations', () {
    final map = BookMap(
      [
        for (final id in ['a', 'b', 'c', 'd', 'e']) thing(id, [1]),
      ],
      const [
        MapTie('b', 'a', [TieMoment(1, 'x')]),
        MapTie('b', 'c', [TieMoment(1, 'x')]),
        MapTie('c', 'd', [TieMoment(1, 'x')]),
      ],
    );
    expect(map.main!.id, 'b');
    expect(map.steps, {'b': 0, 'a': 1, 'c': 1, 'd': 2, 'e': 0});
  });
}
