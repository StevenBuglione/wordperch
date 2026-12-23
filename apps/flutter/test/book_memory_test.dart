import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/reader/chats/memory.dart';

Json _line(String id, String text) => {
  'id': id,
  'text': text,
  'kind': 'view',
  'byReader': false,
  'createdAt': 1,
  'updatedAt': 1,
  'sources': <Object>[],
};

class _Server {
  List<Json> known = [
    _line('a', 'Likes the ferry.'),
    _line('b', 'Trusts Mara.'),
  ];
  int chats = 3, later = 2, laterKnown = 0, reads = 0;
  int? refuses;
  Completer<void>? holds;

  Future<http.Response> answer(http.Request request) async {
    if (request.method != 'GET') {
      await holds?.future;
      if (refuses case final status?) return http.Response('{}', status);
      final id = request.url.pathSegments.last;
      if (request.method == 'PATCH') {
        final text = (jsonDecode(request.body) as Json)['text'] as String;
        final line = {..._line(id, text), 'byReader': true};
        known = [for (final old in known) old['id'] == id ? line : old];
        return http.Response(jsonEncode(line), 200);
      }
      known = id == 'known'
          ? []
          : [
              for (final old in known)
                if (old['id'] != id) old,
            ];
      return http.Response('', 204);
    }
    reads++;
    if (refuses case final status?) return http.Response('{}', status);
    return http.Response(
      jsonEncode({
        'book': 'b',
        'title': 'The Lantern',
        'ai': true,
        'chats': <Object>[],
        'chatCount': chats,
        'laterChats': later,
        'archivedChats': 0,
        'known': known,
        'laterKnown': laterKnown,
        'notes': {'count': 0, 'newest': <Object>[]},
        'highlights': {'count': 0, 'newest': <Object>[]},
        'cardsDue': 0,
        'hasRecap': false,
        'hasQuiz': false,
      }),
      200,
    );
  }
}

void main() {
  late _Server server;
  late StreamController<Json> events;
  late BookMemory memory;
  List<String> words() => [
    for (final line in memory.of('b')!.known) line.words,
  ];

  setUp(() {
    server = _Server();
    events = StreamController.broadcast(sync: true);
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient(server.answer),
    );
    memory = BookMemory(Conversations(api, 'u'), events.stream);
    addTearDown(() async {
      memory.dispose();
      api.close();
      await events.close();
    });
  });

  test('counts come from the server, with the chats from further on', () async {
    await memory.load('b');
    expect(memory.of('b')!.chatCount, 5);
  });

  test('something the agent keeps shows without being asked for', () async {
    await memory.load('b');
    server.known = [_line('c', 'Doubts the map.'), ...server.known];
    events
      ..add({'type': 'space', 'book': 'other'})
      ..add({'type': 'space', 'book': 'b'});
    await Future<void>.delayed(const Duration(milliseconds: 220));
    expect(words().first, 'Doubts the map.');
    expect(server.reads, 2);
  });

  test(
    'a correction shows at once and an old answer never undoes it',
    () async {
      await memory.load('b');
      server.holds = Completer();
      final saving = memory.correct('b', 'a', 'Loves the ferry.');
      expect(words().first, 'Loves the ferry.');
      await memory.load('b');
      expect(words().first, 'Loves the ferry.');
      server.holds!.complete();
      await saving;
      await Future<void>.delayed(Duration.zero);
      expect(memory.of('b')!.known.first.byReader, isTrue);
    },
  );

  test('a line comes back when forgetting it fails', () async {
    await memory.load('b');
    server.refuses = 503;
    await expectLater(memory.forget('b', 'a'), throwsA(isA<ApiFailure>()));
    expect(words(), ['Likes the ferry.', 'Trusts Mara.']);
  });

  test('forgetting a line that is already gone is no failure', () async {
    await memory.load('b');
    server.refuses = 404;
    await memory.forget('b', 'a');
    expect(words(), ['Trusts Mara.']);
  });

  test('forgetting the book leaves nothing, now or further on', () async {
    server.laterKnown = 2;
    server.holds = Completer();
    await memory.load('b');
    final forgetting = memory.forgetAll('b');
    expect(words(), isEmpty);
    expect(memory.of('b')!.laterKnown, 0);
    server.holds!.complete();
    await forgetting;
    expect(server.known, isEmpty);
  });

  test('a failed read keeps what was there and says so', () async {
    await memory.load('b');
    server.refuses = 503;
    await memory.load('b');
    expect(words(), hasLength(2));
    expect(memory.problem('b'), isNotNull);
    server.refuses = null;
    await memory.load('b');
    expect(memory.problem('b'), isNull);
  });
}
