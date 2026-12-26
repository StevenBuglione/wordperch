import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/recent_searches.dart';
import 'package:wordperch_playground/data/tv_people.dart';

import 'queue_fixture.dart';
import 'support/tv_household.dart';

void main() {
  final alex = Member('a', 'Alex'), sam = Member('s', 'Sam');
  late Shelf vault;
  late TvHousehold house;
  late List<String> cleared;

  setUp(() {
    for (final one in [alex, sam]) {
      one
        ..there = true
        ..asks = one.resting = one.said = one.refused = false;
    }
    vault = Shelf()..values['https://test.example'] = TvHousehold.cookie(alex);
    house = TvHousehold([alex]);
    cleared = [];
  });

  Future<TvPeople> start({Future<void> Function()? clear}) async {
    final people = TvPeople(
      vault,
      TvHousehold.server,
      open: (cookies) => Api(
        TvHousehold.server,
        client: house.client,
        isDisplay: true,
        cookies: cookies,
      ),
      clear: clear ?? () async => cleared.add('screen'),
      covers: ({owner}) async => cleared.add('$owner'),
      again: const Duration(milliseconds: 20),
    );
    addTearDown(people.dispose);
    await people.restore();
    return people;
  }

  Future<void> pair(TvPeople people, Member next) async {
    await people.add();
    final api = Api(
      TvHousehold.server,
      client: house.client,
      isDisplay: true,
      cookies: people.cookies(people.place),
    );
    house.pairs = next;
    await api.call(
      Operation.exchangeDisplayPairing,
      path: {'id': 'p'},
      body: {'proof': 'q'},
    );
    await people.met();
    await people.take(people.now!);
  }

  test('a TV that knew one person keeps them when another one joins', () async {
    final people = await start();
    await people.met();
    expect([for (final one in people.all) one.name], ['Alex']);
    await pair(people, sam);
    expect([for (final one in people.all) one.name], ['Alex', 'Sam']);
    expect(people.now?.name, 'Sam');
    expect(house.log, contains('Alex left'));

    final next = await start();
    expect(next.now?.name, 'Sam');
    expect([for (final one in next.all) one.name], ['Alex', 'Sam']);
  });

  test('what Alex searched for is gone from the TV once Sam reads', () async {
    final store = MemoryStore();
    final people = await start(clear: () => rememberOwner(store, null));
    await people.met();
    await rememberOwner(store, 'alex');
    await RecentSearches(store, 'alex').add('a secret');
    expect(store.data.values, contains('a secret'));
    await pair(people, sam);
    for (final owner in ['alex', 'sam']) {
      await rememberOwner(store, owner);
      final found = RecentSearches(store, owner);
      await found.load();
      expect(found.items, isEmpty);
    }
    expect(store.data.values, isNot(contains('a secret')));
  });

  test('somebody who changes their mind goes back to who was here', () async {
    final people = await start();
    await people.met();
    await people.add();
    expect((people.adding, people.before?.name), (true, 'Alex'));
    people.back();
    expect((people.adding, people.now?.name), (false, 'Alex'));
    expect(house.log, isNot(contains('Alex left')));
  });

  test('the one who leaves is told to the server even after trouble', () async {
    final people = await start();
    await people.met();
    await pair(people, sam);
    final alexThere = people.all.first;
    expect(await people.take(alexThere), TurnReply.open);
    house.reachable = false;
    await people.show(alexThere);
    expect(people.now?.name, 'Alex');
    expect(cleared, contains('screen'));
    house.log.clear();
    await Future<void>.delayed(const Duration(milliseconds: 30));
    house.reachable = true;
    await Future<void>.delayed(const Duration(milliseconds: 80));
    expect(house.log, ['Sam left']);
  });

  test(
    'a lock holds although its reader left while the server was away',
    () async {
      final people = await start();
      await people.met();
      await pair(people, sam);
      alex.asks = true;
      await people.take(people.all.first);
      await people.show(people.all.first);
      await people.take(people.all.last);
      house.reachable = false;
      await people.show(people.all.last);
      expect(people.now?.name, 'Sam');
      await expectLater(
        people.take(people.all.first),
        throwsA(isA<ApiFailure>()),
        reason: 'no answer is no yes',
      );
      expect(people.now?.name, 'Sam');

      final again = await start();
      expect(again.now?.name, 'Sam');
      await expectLater(
        again.take(again.all.first),
        throwsA(isA<ApiFailure>()),
      );
      house
        ..log.clear()
        ..reachable = true;
      expect(await again.take(again.all.first), TurnReply.asks);
      expect(house.log.take(2), ['Alex left', 'Alex asked']);
    },
  );

  test('a TV switched off in the middle of a switch has left Alex', () async {
    late TvPeople people;
    final stopped = Completer<void>();
    var off = false;
    people = await start(clear: () => off ? stopped.future : Future.value());
    await people.met();
    await pair(people, sam);
    alex.asks = true;
    await people.take(people.all.first);
    await people.show(people.all.first);
    await people.take(people.all.last);
    house.reachable = false;
    off = true;
    unawaited(people.show(people.all.last));
    await Future<void>.delayed(Duration.zero);

    final again = await start();
    expect(again.now?.name, 'Sam');
    house
      ..log.clear()
      ..reachable = true;
    expect(await again.take(again.all.first), TurnReply.asks);
    expect(house.log.take(2), ['Alex left', 'Alex asked']);
  });

  test('what is playing rests before the TV changes hands', () async {
    final people = await start();
    await people.met();
    await pair(people, sam);
    await people.take(people.all.first);
    final during = <String?>[];
    people.leaving = () async {
      during.add(people.now?.name);
      throw StateError('its place was not kept');
    };
    await people.show(people.all.first);
    expect(during, ['Sam']);
    expect(people.now?.name, 'Alex');
  });

  test('someone with a lock comes in only after their yes', () async {
    final people = await start();
    await people.met();
    await pair(people, sam);
    alex.asks = true;
    await people.take(people.all.first);
    await people.show(people.all.last);
    alex.resting = true;
    final row = people.all.first;
    expect(await people.take(row), TurnReply.asks);
    expect(people.all.first.asks, isTrue);
    alex.refused = true;
    expect(await people.take(row), TurnReply.refused);
    alex.said = true;
    expect(await people.take(row), TurnReply.open);
  });

  test('the same person twice keeps one row and one key', () async {
    final people = await start();
    await people.met();
    await pair(people, Member('a', 'Alex'));
    expect([for (final one in people.all) one.name], ['Alex']);
    expect(house.log, contains('Alex disconnected'));
    expect(
      vault.values.keys.where((key) => !key.endsWith('people')),
      hasLength(1),
    );
  });

  test('a person who took the TV away is gone with their covers', () async {
    final people = await start();
    await people.met();
    await pair(people, sam);
    sam.there = false;
    expect(await people.start(), TvStart.choose);
    expect([for (final one in people.all) one.name], ['Alex']);
    expect(cleared, contains('https://test.example.display.tv-s'));
    alex.there = false;
    expect(await people.take(people.all.single), TurnReply.gone);
    expect(await people.start(), TvStart.pair);
  });
}
