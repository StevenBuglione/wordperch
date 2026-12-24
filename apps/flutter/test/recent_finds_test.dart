import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/recent_finds.dart';

import 'queue_fixture.dart';

void main() {
  const ada = 'http://sample.reader.ada', ben = 'http://sample.reader.ben';
  RecentFind find(String id, [FindKind kind = FindKind.book]) => RecentFind(
    kind,
    id,
    'Tide\n$id',
    [CoverRef(id: id, title: 'Tide $id', author: 'Mae Linden', drawn: true)],
  );

  Future<List<String>> seenBy(MemoryStore store, String reader) async {
    final finds = RecentFinds(store, reader);
    await finds.load();
    return [for (final one in finds.items) one.id];
  }

  test('the newest find comes first and a repeat moves up', () async {
    final store = MemoryStore();
    await rememberOwner(store, ada);
    final finds = RecentFinds(store, ada);
    for (final id in ['1', '2', '3', '1']) {
      await finds.add(find(id));
    }
    await finds.add(find('1', FindKind.author));
    expect(await seenBy(store, ada), ['1', '1', '3', '2']);
    final again = RecentFinds(store, ada);
    await again.load();
    expect(again.items.first.kind, FindKind.author);
    expect(again.items.first.name, 'Tide\n1');
    expect(again.items.first.covers.single.author, 'Mae Linden');
    expect(again.items.first.covers.single.drawn, isTrue);
  });

  test('only the last eight are kept', () async {
    final store = MemoryStore();
    await rememberOwner(store, ada);
    final finds = RecentFinds(store, ada);
    for (var i = 0; i < 12; i++) {
      await finds.add(find('$i'));
    }
    expect(await seenBy(store, ada), hasLength(RecentFinds.most));
  });

  test(
    'another reader never sees them, and signing out removes them',
    () async {
      final store = MemoryStore();
      await rememberOwner(store, ada);
      await RecentFinds(store, ada).add(find('1'));
      expect(await seenBy(store, ben), isEmpty);
      await rememberOwner(store, ben);
      expect(store.data['search.found'], isNull);
      await rememberOwner(store, ada);
      await RecentFinds(store, ada).add(find('1'));
      await rememberOwner(store, null);
      expect(store.data['search.found'], isNull);
    },
  );

  test('a damaged line is skipped', () async {
    final store = MemoryStore();
    await rememberOwner(store, ada);
    await RecentFinds(store, ada).add(find('1'));
    store.data['search.found'] = 'nonsense\n${store.data['search.found']}';
    expect(await seenBy(store, ada), ['1']);
  });
}
