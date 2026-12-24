import 'dart:math' as math;

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook_visuals/book_map.dart';
import 'package:wordperch_playground/domain/notebook_visuals/map_layout.dart';
import 'package:wordperch_playground/domain/notebook_visuals/map_seats.dart';
import 'package:wordperch_playground/domain/notebook_visuals/map_space.dart';

const _names = [
  'Ada',
  'The Honourable Bartholomew Featherstonehaugh',
  'Compound interest',
  'Her mother',
  'Attention',
  'The lighthouse keeper’s second daughter',
  'Rey',
  'Donaudampfschifffahrtsgesellschaft',
];
const _words = [
  'fears',
  'is secretly the brother of',
  'depends on',
  'won’t forgive',
  'owes everything to',
];

BookMap randomMap(int seed) {
  final random = math.Random(seed);
  final count = 2 + random.nextInt(23);
  final things = [
    for (var i = 0; i < count; i++)
      MapThing(
        id: 't$i',
        name: _names[random.nextInt(_names.length)],
        kind: ThingKind.values[random.nextInt(4)],
        moments: [ThingMoment(1 + random.nextInt(20), 'Something happens.')],
      ),
  ];
  final ties = [
    for (var i = 0; i < random.nextInt(count * 2); i++)
      MapTie('t${random.nextInt(count)}', 't${random.nextInt(count)}', [
        TieMoment(
          1 + random.nextInt(20),
          _words[random.nextInt(_words.length)],
        ),
      ]),
  ];
  return BookMap(things, ties);
}

MapLayout lay(BookMap map, {double width = 374, double scale = 1}) {
  Extent box(String words, double size, double widest, int most) {
    final long = words.length * size * .54;
    final lines = (long / widest).ceil().clamp(1, most);
    return (width: math.min(long, widest), height: lines * size * 1.2);
  }

  return MapLayout.of(
    map,
    width: width,
    scale: scale,
    name: (thing, widest) => box(thing.name, 14 * scale, widest, 2),
    label: (tie, widest) {
      final words = tie.moments.fold(
        '',
        (most, moment) =>
            moment.words.length > most.length ? moment.words : most,
      );
      final size = box(words, 14 * scale, widest - 18, 1);
      return (width: size.width + 18, height: 24 * scale);
    },
  );
}

Area round(PlacedThing thing) => Area.around(thing.center, (
  width: thing.radius * 2,
  height: thing.radius * 2,
));

void main() {
  const sizes = [(374.0, 1.0), (344.0, 1.0), (374.0, 1.4), (304.0, 1.4)];

  test('no name covers another name or thing in 300 made-up maps', () {
    for (var seed = 0; seed < 300; seed++) {
      final (width, scale) = sizes[seed % sizes.length];
      final layout = lay(randomMap(seed), width: width, scale: scale);
      final page = Area(0, 0, layout.width, layout.height);
      for (final (i, one) in layout.things.indexed) {
        expect(one.name.within(page), isTrue, reason: 'name off page, $seed');
        expect(round(one).within(page), isTrue, reason: 'off page, $seed');
        for (final other in layout.things.skip(i + 1)) {
          expect(one.name.meets(other.name), isFalse, reason: 'map $seed');
          expect(one.name.meets(round(other)), isFalse, reason: 'map $seed');
          expect(round(one).meets(other.name), isFalse, reason: 'map $seed');
          expect(
            apart(one.center, other.center),
            greaterThan(one.radius + other.radius),
          );
        }
      }
    }
  });

  test('every relation has a line, and none runs through a name or thing', () {
    for (var seed = 0; seed < 300; seed++) {
      final (width, scale) = sizes[seed % sizes.length];
      final layout = lay(randomMap(seed), width: width, scale: scale);
      for (final tie in layout.ties) {
        expect(tie.path.length, greaterThan(2), reason: 'no line, map $seed');
        for (final spot in tie.path) {
          for (final thing in layout.things) {
            expect(
              thing.name.holds(spot),
              isFalse,
              reason: 'map $seed, ${tie.tie.from}-${tie.tie.to}',
            );
            expect(
              apart(spot, thing.center) >= thing.radius,
              isTrue,
              reason: 'map $seed, ${tie.tie.from}-${tie.tie.to}',
            );
          }
        }
      }
    }
  });

  test('labels shown together never touch each other, a name or a thing', () {
    for (var seed = 0; seed < 300; seed++) {
      final (width, scale) = sizes[seed % sizes.length];
      final map = randomMap(seed);
      final layout = lay(map, width: width, scale: scale);
      final alive = map.ties.toSet();
      for (final chosen in [null, ...map.things.map((thing) => thing.id)]) {
        final shown = layout.labelled(chosen, alive, alive);
        final areas = [
          for (final tie in layout.ties)
            if (shown.contains(tie.tie)) tie.label!,
        ];
        for (final (i, area) in areas.indexed) {
          for (final other in areas.skip(i + 1)) {
            expect(area.meets(other), isFalse, reason: 'map $seed, $chosen');
          }
          for (final thing in layout.things) {
            expect(area.meets(thing.name), isFalse, reason: 'map $seed');
          }
        }
      }
    }
  });

  test('choosing a thing shows nearly all of its relations on small maps', () {
    var wanted = 0, shown = 0;
    for (var seed = 0; seed < 300; seed++) {
      final map = randomMap(seed);
      if (map.things.length > 10) continue;
      final layout = lay(map);
      final alive = map.ties.toSet();
      for (final thing in map.things) {
        final own = map.ties.where((tie) => tie.touches(thing.id)).toSet();
        wanted += own.length;
        shown += layout
            .labelled(thing.id, alive, const {})
            .where(own.contains)
            .length;
      }
    }
    expect(shown / wanted, greaterThan(.9));
  });

  test('the same map always gives the same picture', () {
    for (var seed = 0; seed < 40; seed++) {
      final one = lay(randomMap(seed)), two = lay(randomMap(seed));
      expect(one.height, two.height);
      for (final (i, thing) in one.things.indexed) {
        expect(thing.center, two.things[i].center);
      }
      for (final (i, tie) in one.ties.indexed) {
        expect(tie.path, two.ties[i].path);
        expect(tie.label?.center, two.ties[i].label?.center);
      }
    }
  });

  test('the thing with the most relations sits near the middle', () {
    final map = BookMap(
      [
        for (var i = 0; i < 9; i++)
          MapThing(
            id: 't$i',
            name: 'Thing $i',
            kind: ThingKind.idea,
            moments: const [ThingMoment(1, 'Here.')],
          ),
      ],
      [
        for (var i = 0; i < 9; i++)
          if (i != 4) MapTie('t4', 't$i', const [TieMoment(1, 'leads to')]),
      ],
    );
    final layout = lay(map);
    final hub = layout.things[4].center;
    expect((hub.x - layout.width / 2).abs(), lessThan(layout.width * .3));
    expect((hub.y - layout.height / 2).abs(), lessThan(layout.height * .25));
  });

  test('rows hold every thing and stay within the columns', () {
    for (var count = 1; count <= 24; count++) {
      for (var columns = 1; columns <= 4; columns++) {
        final rows = SeatPlan.rowsFor(count, columns);
        expect(rows.fold(0, (sum, held) => sum + held), count);
        expect(rows.every((held) => held <= columns && held > 0), isTrue);
      }
    }
  });

  test('a map with one thing or none is laid out without ties', () {
    expect(lay(BookMap(const [], const [])).height, 0);
    final one = lay(
      BookMap(const [
        MapThing(
          id: 'a',
          name: 'Alone',
          kind: ThingKind.person,
          moments: [ThingMoment(1, 'Alone.')],
        ),
      ], const []),
    );
    expect(one.things.single.center.x, 187);
  });
}
