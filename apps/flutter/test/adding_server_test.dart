import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/adding/server.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' show AddedBook;
import 'package:wordperch_playground/domain/arrival.dart';
import 'package:wordperch_playground/domain/book_facts.dart';
import 'package:wordperch_playground/domain/record_search.dart';

typedef _Json = Map<String, Object?>;

_Json _item({String state = 'added', _Json more = const {}}) => {
  'id': 'a1',
  'key': 'wp-abcdefgh1234-0-0',
  'name': 'river-gate-3.epub',
  'bytes': 10,
  'received': 10,
  'state': state,
  'audience': 'private',
  'mayShare': true,
  'addedAt': 1798113600,
  ...more,
};

const _book = {
  'id': 'b1',
  'title': 'The Lantern Road',
  'authors': ['Mara Ellison'],
  'series': {'name': 'The River Gate', 'number': 1.5},
  'format': 'epub',
  'cover': true,
};

const _details = {
  'identifiers': [
    {
      'kind': 'isbn',
      'value': '9780000000002',
      'source': {'kind': 'file'},
    },
  ],
  'fields': [
    {
      'field': 'title',
      'value': 'The Lantern Road',
      'source': {'kind': 'person', 'you': true},
      'editable': true,
    },
    {
      'field': 'publisher',
      'value': null,
      'source': {'kind': 'person'},
      'editable': false,
    },
  ],
};

class _Server {
  _Server(this.answer);
  final Object? Function(http.Request request) answer;
  final asked = <String>[];
  late http.Request last;

  ServerAdding door() {
    final api = Api(
      Uri.parse('https://books.example'),
      client: MockClient((request) async {
        last = request;
        final where = request.url.path.substring('/api/v2/me/'.length);
        final from = request.url.hasQuery ? '?${request.url.query}' : '';
        asked.add('${request.method} $where$from');
        return switch (answer(request)) {
          null => http.Response('', 204),
          (final int status, final String code) => http.Response(
            jsonEncode({'code': code}),
            status,
          ),
          final reply => http.Response(jsonEncode(reply), 200),
        };
      }),
    );
    addTearDown(api.close);
    return ServerAdding(api, 'ada');
  }

  _Json get body => jsonDecode(last.body) as _Json;
}

void main() {
  test('the list brings limits, permission and books', () async {
    final server = _Server(
      (_) => {
        'limits': {
          'bytes': 100,
          'part': 7,
          'open': 3,
          'formats': ['epub'],
        },
        'mayAdd': true,
        'mayLookUp': true,
        'startsAs': 'private',
        'items': [
          _item(more: {'book': _book}),
          _item(
            state: 'failed',
            more: {'reason': 'no_space', 'retry': true, 'key': 'phone-7'},
          ),
        ],
      },
    );
    final shelf = await server.door().list();
    expect(server.asked, ['GET added-books']);
    expect(shelf.mayAdd, isTrue);
    expect(shelf.mayLookUp, isTrue);
    expect(shelf.limits.part, 7);
    expect(shelf.limits.refuses('a.pdf', 5), ArrivalProblem.unsupported);
    final [added, failed] = shelf.items;
    expect(added.readable, isTrue);
    expect(added.private, isTrue);
    expect(added.mayShare, isTrue);
    expect(added.book!.id, 'b1');
    expect(added.book!.author, 'Mara Ellison');
    expect(failed.problem, ArrivalProblem.noSpace);
    expect(failed.retry, isTrue);
  });

  test('a file is announced, then sent as plain bytes', () async {
    final server = _Server((_) => _item(state: 'uploading'));
    final door = server.door();
    final waiting = await door.announce('wp-abcdefgh1234-0-0', 'a.epub', 10);
    expect(waiting.stage, ArrivalStage.sending);
    expect(server.body, {
      'key': 'wp-abcdefgh1234-0-0',
      'name': 'a.epub',
      'bytes': 10,
    });
    await door.send('a1', 4, Uint8List.fromList([1, 2, 3]));
    expect(server.last.bodyBytes, [1, 2, 3]);
    expect(server.last.headers['content-type'], 'application/octet-stream');
    expect(server.asked, [
      'POST added-books',
      'PUT added-books/a1/file?from=4',
    ]);
  });

  test(
    'a book that may not be looked up says why only to its keeper',
    () async {
      for (final (wire, closed) in [
        (null, null),
        ('kept_from_ai', LookupClosed.keptFromAi),
        ('unavailable', LookupClosed.unsaid),
      ]) {
        final server = _Server(
          (_) => _item(more: {'book': _book, 'notLookedUp': ?wire}),
        );
        expect((await server.door().read('a1')).closed, closed);
      }
    },
  );

  test('sharing, taking back and removing', () async {
    final server = _Server(
      (request) => request.method == 'DELETE' ? null : _item(),
    );
    final door = server.door();
    await door.show('a1', everyone: true);
    expect(server.body, {'audience': 'everyone'});
    await door.show('a1', everyone: false);
    expect(server.body, {'audience': 'private'});
    await door.remove('a1');
    expect(server.asked.last, 'DELETE added-books/a1');
  });

  test('where a book landed is told, asked, answered and undone', () async {
    final server = _Server(
      (request) => request.method == 'GET'
          ? _item(
              more: {
                'book': _book,
                'question': {
                  'id': 'q5',
                  'about': 'author',
                  'subject': 'M. Ellison',
                  'candidates': [
                    {
                      'id': 'Mara Ellison',
                      'name': 'Mara Ellison',
                      'authors': <String>[],
                      'books': 2,
                      'cover': 'b7',
                      'why': ['name'],
                    },
                  ],
                },
              },
            )
          : _item(
              more: {
                'book': _book,
                'fitted': {
                  'changes': [
                    {
                      'kind': 'author',
                      'from': 'M. Ellison',
                      'to': 'Mara Ellison',
                    },
                    {
                      'kind': 'series',
                      'series': {'id': 's9', 'name': 'The River Gate'},
                      'number': 4.0,
                    },
                  ],
                  'missing': [3],
                  'double': <num>[],
                  'undo': true,
                },
              },
            ),
    );
    final door = server.door();
    final asked = await door.read('a1');
    expect(asked.asks, isTrue);
    expect(asked.subject, 'M. Ellison');
    expect(asked.question!.about, QuestionAbout.author);
    expect(asked.question!.choices.single.cover, 'b7');
    final told = await door.answer('a1', 'q5', candidate: 'Mara Ellison');
    expect(server.body, {'question': 'q5', 'candidate': 'Mara Ellison'});
    expect(told.fit!.undo, isTrue);
    expect(told.fit!.told!.kind, FitKind.series);
    expect(told.fit!.told!.id, 's9');
    expect(volume(told.fit!.told!.number!), '4');
    await door.answer('a1', 'q5', chosen: 'Jo Park');
    expect(server.body, {'question': 'q5', 'chosen': 'Jo Park'});
    await door.answer('a1', 'q5');
    expect(server.body, {'question': 'q5'});
    await door.undo('a1');
    expect(server.asked, [
      'GET added-books/a1',
      'PUT added-books/a1/answer',
      'PUT added-books/a1/answer',
      'PUT added-books/a1/answer',
      'POST added-books/a1/undo',
    ]);
  });

  test('a lookup says who did not answer, and older servers say nothing', () {
    BookLookup? lookup(Map<String, Object> more) => arrivalOf(
      AddedBook.fromJson(
        _item(
          more: {
            'book': _book,
            'lookup': {'identity': 'unknown', 'filling': false, ...more},
          },
        ),
      ),
    ).lookup;

    expect(lookup({}), const BookLookup(BookIdentity.unknown));
    expect(
      lookup({
        'silent': ['County Shelf'],
        'nobodyAnswered': true,
      }),
      const BookLookup(
        BookIdentity.unknown,
        silent: ['County Shelf'],
        unreached: true,
      ),
    );
  });

  test('a book being looked up says so and asks which one it is', () async {
    final server = _Server(
      (request) => request.url.path.endsWith('/search')
          ? {
              'question': 's1',
              'candidates': [
                {
                  'id': 'r1',
                  'name': 'Poems',
                  'authors': ['Wilfred Owen'],
                  'source': 'Made-up Library',
                  'published': '1920-12-01',
                  'why': ['name'],
                },
              ],
              'silent': ['County Shelf'],
            }
          : _item(
              more: {
                'book': _book,
                'lookup': {'identity': 'asking', 'filling': false},
                'question': {
                  'id': 'q1',
                  'about': 'record',
                  'subject': 'Poems',
                  'candidates': [
                    {
                      'id': 'r1',
                      'name': 'Poems',
                      'authors': ['W. B. Yeats'],
                      'source': 'Made-up Library',
                      'published': '1895',
                      'why': <String>[],
                    },
                  ],
                },
              },
            ),
    );
    final door = server.door();
    final item = await door.lookAgain('a1');
    expect(item.lookup, const BookLookup(BookIdentity.asking));
    expect(item.looking, isFalse);
    expect(item.question!.about, QuestionAbout.record);
    expect(item.question!.choices.single.source, 'Made-up Library');
    expect(item.question!.choices.single.year, '1895');
    await door.backToFile('a1');
    final found = await door.search('a1', RecordSearch.of('Poems', 'Owen')!);
    expect(server.body, {'title': 'Poems', 'author': 'Owen'});
    expect(found.question, 's1');
    expect(found.choices.single.year, '1920');
    expect(found.silent, ['County Shelf']);
    await door.search('a1', RecordSearch.of('0-306-40615-2', 'Owen')!);
    expect(server.body, {'isbn': '0306406152'});
    expect(server.asked, [
      'POST added-books/a1/lookup',
      'DELETE added-books/a1/lookup',
      'POST added-books/a1/search',
      'POST added-books/a1/search',
    ]);
  });

  test('a detail from a source has its name and its page', () async {
    Object? detail(String field, String link) => {
      'field': field,
      'value': 'A northern harbour',
      'editable': false,
      'source': {
        'kind': 'source',
        'id': 'made-up',
        'name': 'Made-up Library',
        'link': link,
      },
    };
    final server = _Server(
      (_) => {
        'identifiers': <Object?>[],
        'fields': [
          detail('Set in', 'https://books.example/1'),
          detail('Read next', 'javascript:alert(1)'),
        ],
      },
    );
    final facts = await server.door().facts('a1');
    expect(facts.found, isTrue);
    expect(facts.fields.first.source, 'Made-up Library');
    expect(facts.fields.last.link, isNull);
    expect(facts.pages, {
      'Made-up Library': Uri.parse('https://books.example/1'),
    });
  });

  test('a chapter that is too long has its own reason', () async {
    final server = _Server(
      (_) => _item(
        state: 'failed',
        more: {'reason': 'chapter_too_long', 'retry': false},
      ),
    );
    final item = await server.door().read('a1');
    expect(item.problem, ArrivalProblem.chapterTooLong);
    expect(item.retry, isFalse);
  });

  test('a refusal keeps its reason', () async {
    final server = _Server((_) => (409, 'book_joined'));
    await expectLater(
      server.door().show('a1', everyone: false),
      throwsA(
        isA<ApiFailure>()
            .having((failure) => failure.status, 'status', 409)
            .having((failure) => failure.code, 'code', 'book_joined'),
      ),
    );
  });

  test('details say whose they are and take a change', () async {
    final server = _Server((_) => _details);
    final door = server.door();
    final facts = await door.facts('a1');
    expect(facts.of('title')!.yours, isTrue);
    expect(facts.of('publisher')!.blank, isTrue);
    expect(facts.of('publisher')!.yours, isFalse);
    expect(facts.of('publisher')!.origin, FactOrigin.person);
    expect(facts.identifiers.single.words, '9780000000002');
    await door.write('a1', 'authors', ['Mara Ellison', 'Jo Park']);
    expect(server.body, {
      'value': ['Mara Ellison', 'Jo Park'],
    });
    await door.write('a1', 'publisher', null);
    expect(server.body, {'value': null});
    await door.restore('a1', 'title');
    expect(server.asked, [
      'GET added-books/a1/details',
      'PUT added-books/a1/details/authors',
      'PUT added-books/a1/details/publisher',
      'DELETE added-books/a1/details/title',
    ]);
  });
}
