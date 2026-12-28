import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/recent_searches.dart';

import 'queue_fixture.dart';

void main() {
  const ada = 'http://sample.reader.ada', ben = 'http://sample.reader.ben';

  Future<List<String>> seenBy(MemoryStore store, String reader) async {
    final searches = RecentSearches(store, reader);
    await searches.load();
    return searches.items;
  }

  test(
    'the newest search comes first and a repeat is not listed twice',
    () async {
      final store = MemoryStore();
      await rememberOwner(store, ada);
      final searches = RecentSearches(store, ada);
      for (final term in ['tides', 'Mae', 'orchard', 'mae']) {
        await searches.add(term);
      }
      expect(searches.items, ['mae', 'orchard', 'tides']);
      expect(await seenBy(store, ada), ['mae', 'orchard', 'tides']);
    },
  );

  test('recent searches can be cleared', () async {
    final store = MemoryStore();
    await rememberOwner(store, ada);
    final searches = RecentSearches(store, ada);
    await searches.add('tides');
    await searches.clear();
    expect(searches.items, isEmpty);
    expect(await seenBy(store, ada), isEmpty);
    expect(store.data['search.recent'], isNull);
  });

  test('another reader never sees them', () async {
    final store = MemoryStore();
    await rememberOwner(store, ada);
    await RecentSearches(store, ada).add('tides');
    expect(await seenBy(store, ben), isEmpty);
    await rememberOwner(store, ben);
    expect(await seenBy(store, ben), isEmpty);
    expect(store.data['search.recent'], isNull);
  });

  testWidgets('a store that never answers holds nobody up', (tester) async {
    var ended = false;
    unawaited(
      rememberOwner(_SilentStore(), null).whenComplete(() => ended = true),
    );
    await tester.pump(const Duration(seconds: 5));
    expect(ended, isTrue);
  });

  test('signing out removes them from the device', () async {
    final store = MemoryStore();
    await rememberOwner(store, ada);
    await RecentSearches(store, ada).add('tides');
    await rememberOwner(store, null);
    expect(store.data['search.recent'], isNull);
    await rememberOwner(store, ada);
    expect(await seenBy(store, ada), isEmpty);
  });
}

class _SilentStore extends MemoryStore {
  @override
  Future<void> access(List<String> keys, Mutation change) =>
      Completer<void>().future;
}
