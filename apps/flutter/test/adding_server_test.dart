import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/adding/server.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/arrival.dart';
import 'package:wordperch_playground/domain/book_facts.dart';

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
    return ServerAdding(api);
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
