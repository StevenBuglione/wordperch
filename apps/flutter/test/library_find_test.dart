import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/films.dart';
import 'package:wordperch_playground/data/offline/downloads.dart';
import 'package:wordperch_playground/data/offline/kept_item.dart';
import 'package:wordperch_playground/data/offline/saved_copy.dart';
import 'package:wordperch_playground/data/shelf_repository.dart';
import 'package:wordperch_playground/domain/search_words.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/search/library_find.dart';

typedef Asked = ({String query, String status, String? cursor});

class _Catalog extends Fake implements Catalog {
  final asked = <Asked>[];
  final held = <String, Completer<void>>{};
  final bare = <String>{};
  bool away = false;

  @override
  Future<ShelfPage> page({
    String? cursor,
    String? series,
    String? author,
    String? shelf,
    String? genre,
    String query = '',
    String status = 'all',
    String sort = 'added',
    int? wpm,
    bool letters = false,
    int? at,
  }) async {
    asked.add((query: query, status: status, cursor: cursor));
    await held[query]?.future;
    if (away) throw const ApiFailure(503, 'unavailable');
    return ShelfPage(
      wire.Shelf.fromJson({
        'books': [
          for (var i = 0; i < (bare.contains(status) ? 0 : 2); i++)
            {
              'id': '$query-${cursor ?? 'first'}-$i',
              'title': '$query $i',
              'library': 'Books',
            },
        ],
        'libraries': ['Books'],
        'total': bare.contains(status) ? 0 : 4,
        if (cursor == null) 'nextCursor': 'second',
      }),
    );
  }
}

class _Browse extends Fake implements Browse {
  @override
  Future<Matches> search(String query, {int? covers}) async => Matches(
    wire.SearchResults.fromJson({
      'query': query,
      'authors': [
        {'id': 'a', 'name': 'Author $query', 'books': 2},
      ],
      'series': [
        {'id': 's', 'name': 'Series $query', 'books': 2},
      ],
    }),
  );
}

class _Shelves extends Fake implements ShelfRepository {
  @override
  Future<List<Json>> lists({String? book}) async => const [];
}

class _Server extends Fake implements Api {
  @override
  bool get isDisplay => false;
  @override
  dynamic noSuchMethod(Invocation call) => call.memberName == #call
      ? Future.value(
          Reply(
            200,
            utf8.encode(
              jsonEncode({
                'mine': [
                  for (final name in ['Été au bord de la mer', 'Winter'])
                    {
                      'id': name,
                      'kind': 'collection',
                      'name': name,
                      'books': 2,
                    },
                ],
              }),
            ),
          ),
        )
      : super.noSuchMethod(call);
}

class _Downloads extends Fake implements Downloads {
  _Downloads(this.kept);
  final List<KeptItem> kept;
  @override
  Future<List<KeptItem>> items() async => kept;
}

class _Films extends Fake implements Films {
  final asked = <String>[];
  bool away = false;
  @override
  Future<List<VideoCard>> find(String asked) async {
    this.asked.add(asked);
    if (away) throw const ApiFailure(503, 'unavailable');
    return [
      VideoCard(
        work: 'one',
        kind: VideoKind.film,
        title: 'Film $asked',
        pictures: const [],
      ),
    ];
  }
}

class _Session extends Fake implements LibrarySession {
  @override
  final _Catalog catalog = _Catalog();
  @override
  final Browse browse = _Browse();
  @override
  final _Films films = _Films();
  @override
  final ShelfRepository shelves = _Shelves();
  @override
  final Api api = _Server();
  @override
  Downloads? downloads;
  @override
  bool offline = false;
}

SavedEntry _kept(
  String title,
  String author, {
  String? series,
  bool automatic = false,
}) => SavedEntry({
  'bookId': title,
  'editionId': title,
  'title': title,
  'author': author,
  'series': ?series,
  'savedAt': 1,
  'bytes': 1,
  'automatic': automatic,
});

List<String> _titles(LibraryFind find) => [
  for (final book in find.found!.books) book.title,
];

void main() {
  LibraryFind start(
    _Session session, [
    FindIn within = const FindIn.library(),
  ]) {
    final find = LibraryFind(session, within: within);
    addTearDown(find.dispose);
    return find;
  }

  testWidgets('it asks once, a moment after the last letter', (tester) async {
    final session = _Session(), find = start(session);
    for (final typed in ['t', 'ti', 'tid']) {
      find.type(typed);
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(session.catalog.asked, isEmpty);
    await tester.pump(LibraryFind.rests);
    await tester.pump();
    expect(session.catalog.asked.map((one) => one.query), ['tid']);
    expect(_titles(find), ['tid 0', 'tid 1']);
    expect(find.found!.authors.single.name, 'Author tid');
    expect(find.found!.series.single.name, 'Series tid');
    expect(find.found!.count, 4);
  });

  testWidgets('films come with the whole library and never hold it back', (
    tester,
  ) async {
    final session = _Session(), find = start(session);
    find.type('tid', now: true);
    await tester.pump();
    expect(find.found!.films.single.title, 'Film tid');
    session.films.away = true;
    find.type('tide', now: true);
    await tester.pump();
    expect(_titles(find), ['tide 0', 'tide 1']);
    expect(find.found!.films, isEmpty);
    session.films.asked.clear();
    find.look(const FindIn.shelf('finished'));
    await tester.pump();
    expect(session.films.asked, isEmpty);
    session.offline = true;
    find.look(const FindIn.library());
    await tester.pump();
    expect(session.films.asked, isEmpty);
  });

  testWidgets('among the films only films are found', (tester) async {
    final session = _Session();
    final find = start(session, const FindIn.films());
    find.type('tid', now: true);
    await tester.pump();
    expect(find.found!.films.single.title, 'Film tid');
    expect(find.found!.books, isEmpty);
    expect(session.catalog.asked, isEmpty);
    session.films.away = true;
    find.refresh();
    await tester.pump();
    expect(find.problem, isA<ApiFailure>());
  });

  testWidgets('an older answer never replaces a newer one', (tester) async {
    final session = _Session(), find = start(session);
    final slow = session.catalog.held['a'] = Completer<void>();
    find.type('a', now: true);
    await tester.pump();
    find.type('ab', now: true);
    await tester.pump();
    expect(find.found!.term, 'ab');
    slow.complete();
    await tester.pump();
    expect(find.found!.term, 'ab');
  });

  testWidgets('an answer after the field was cleared is dropped', (
    tester,
  ) async {
    final session = _Session(), find = start(session);
    final slow = session.catalog.held['a'] = Completer<void>();
    find.type('a', now: true);
    find.clear();
    slow.complete();
    await tester.pump();
    expect((find.searching, find.found), (false, null));
  });

  testWidgets('a shelf asks for its own books only', (tester) async {
    final session = _Session();
    final find = start(session, const FindIn.shelf('unread'))
      ..type('tide', now: true);
    await tester.pump();
    expect(session.catalog.asked.single.status, 'unread');
    expect(find.found!.authors, isEmpty);
    expect(find.found!.series, isEmpty);
    expect(find.found!.collections, isEmpty);
  });

  testWidgets('a filter without a match counts the whole library', (
    tester,
  ) async {
    final session = _Session()..catalog.bare.add('reading');
    final find = start(session, const FindIn.shelf('reading'))
      ..type('tide', now: true);
    await tester.pump();
    expect((find.found!.empty, find.found!.elsewhere), (true, 4));
    find.widen();
    await tester.pump();
    expect((find.within.whole, find.found!.books.length), (true, 2));
    find.clear();
    expect(find.within, const FindIn.shelf('reading'));
  });

  testWidgets('the whole library is not counted when the filter has a match', (
    tester,
  ) async {
    final session = _Session();
    start(session, const FindIn.shelf('reading')).type('tide', now: true);
    await tester.pump();
    expect(session.catalog.asked, hasLength(1));
  });

  testWidgets('more books follow until there are none', (tester) async {
    final session = _Session(), find = start(session)..type('t', now: true);
    await tester.pump();
    await find.more();
    expect(find.found!.books, hasLength(4));
    await find.more();
    expect(session.catalog.asked.map((one) => one.cursor), [null, 'second']);
  });

  testWidgets('collections are found by name, accents or not', (tester) async {
    final find = start(_Session())..type('ete mer', now: true);
    await tester.pump();
    expect(find.found!.collections.single.name, 'Été au bord de la mer');
  });

  testWidgets('without a connection the kept books are searched', (
    tester,
  ) async {
    final session = _Session()
      ..offline = true
      ..downloads = _Downloads([
        _kept('Harbour', 'Mae Linden', series: 'The Coast'),
        _kept('Anchor', 'Mae Linden'),
        _kept('Elsewhere', 'Owen Beck'),
        _kept('Passing by', 'Mae Linden', automatic: true),
      ]);
    final find = start(session)..type('linden', now: true);
    await tester.pump();
    expect(_titles(find), ['Anchor', 'Harbour']);
    expect(find.found!.kept, isTrue);
    expect(session.catalog.asked, isEmpty);
    find.type('coast', now: true);
    await tester.pump();
    expect(_titles(find), ['Harbour']);
  });

  testWidgets('a server that is gone leaves the kept books, or says so', (
    tester,
  ) async {
    final session = _Session()..catalog.away = true;
    final find = start(session)..type('harbour', now: true);
    await tester.pump();
    expect(
      find.problem,
      isA<ApiFailure>().having((it) => it.unavailable, 'unavailable', isTrue),
    );
    expect(humanError(find.problem!), startsWith('Can’t reach your server.'));
    session.downloads = _Downloads([_kept('Harbour', 'Mae Linden')]);
    find.refresh();
    await tester.pump();
    expect(find.problem, isNull);
    expect(_titles(find), ['Harbour']);
  });

  testWidgets('a collection without a connection finds its own kept books', (
    tester,
  ) async {
    final harbour = _kept('Harbour', 'Mae Linden');
    final session = _Session()
      ..catalog.away = true
      ..downloads = _Downloads([harbour, _kept('Anchor', 'Mae Linden')]);
    final find = start(
      session,
      FindIn.shelf('all', shelf: 'winter', shown: [harbour.book]),
    )..type('linden', now: true);
    await tester.pump();
    expect(_titles(find), ['Harbour']);
    expect(find.found!.kept, isTrue);
  });

  testWidgets('clearing returns to the same place in the list', (tester) async {
    final scroll = ScrollController(), session = _Session();
    addTearDown(scroll.dispose);
    final find = LibraryFind(session, list: scroll);
    addTearDown(find.dispose);
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: ListenableBuilder(
          listenable: find,
          builder: (context, _) => ListView(
            controller: scroll,
            children: [SizedBox(height: find.searching ? 700 : 9000)],
          ),
        ),
      ),
    );
    scroll.jumpTo(4200);
    find.type('t', now: true);
    await tester.pump();
    expect(scroll.offset, 0);
    find.type('ti', now: true);
    await tester.pump();
    find.clear();
    await tester.pump();
    await tester.pump();
    expect(scroll.offset, 4200);
  });

  test('every word has to start a word of the title, author or series', () {
    const names = ['Les Misérables', 'Victor Hugo', null];
    expect(wordsFind('mis hug', names), isTrue);
    expect(wordsFind('MISÉR', names), isTrue);
    expect(wordsFind('erables', names), isFalse);
    expect(wordsFind('mis dumas', names), isFalse);
    expect(wordsFind(' - ', names), isFalse);
  });
}
