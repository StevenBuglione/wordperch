import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/data/task_feed.dart';
import 'package:wordperch_playground/reader/chat/chat_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

const _item = {
  'id': 'i',
  'text': 'Likes the ferry.',
  'kind': 'interest',
  'byReader': false,
  'createdAt': 1,
  'updatedAt': 1,
  'sources': [
    {'thread': 't', 'message': 'm', 'title': 'The ferry'},
  ],
};
const _space = {
  'book': 'b/1',
  'title': 'The Lantern',
  'ai': true,
  'chats': <Object>[],
  'chatCount': 0,
  'laterChats': 1,
  'archivedChats': 0,
  'known': [_item],
  'laterKnown': 0,
  'notes': {'count': 0, 'newest': <Object>[]},
  'highlights': {'count': 0, 'newest': <Object>[]},
  'cardsDue': 2,
  'hasRecap': true,
  'hasQuiz': false,
};

void main() {
  Api open(MockClientHandler answer) {
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient(answer),
    );
    addTearDown(api.close);
    return api;
  }

  test('A book page is read, corrected and forgotten', () async {
    final asked = <String>[];
    final chats = Conversations(
      open((request) async {
        asked.add('${request.method} ${request.url}');
        return switch (request.method) {
          'DELETE' => http.Response('', 204),
          'PATCH' => http.Response(
            jsonEncode({
              ..._item,
              ...jsonDecode(request.body) as Map,
              'byReader': true,
            }),
            200,
          ),
          _ when request.url.path.endsWith('/threads') => http.Response(
            '{"threads":[]}',
            200,
          ),
          _ => http.Response(jsonEncode(_space), 200),
        };
      }),
      'u',
    );
    final page = await chats.space('b/1');
    expect(page.known.single.sources.single.title, 'The ferry');
    expect((page.cardsDue, page.laterChats, page.hasRecap), (2, 1, true));
    final own = await chats.correct('i', 'Loves the ferry.');
    expect((own.text, own.byReader), ('Loves the ferry.', true));
    await chats.forget('i');
    await chats.forgetBook('b/1');
    expect(await chats.find('ferry', book: 'b'), isEmpty);
    expect(asked, [
      'GET https://reader.invalid/api/v2/me/ai/books/b%2F1/space',
      'PATCH https://reader.invalid/api/v2/me/ai/known/i',
      'DELETE https://reader.invalid/api/v2/me/ai/known/i',
      'DELETE https://reader.invalid/api/v2/me/ai/books/b%2F1/known',
      'GET https://reader.invalid/api/v2/me/ai/threads?q=ferry&book=b',
    ]);
  });

  test(
    'A changed book reaches whoever shows it, and nothing else does',
    () async {
      final feed = TaskFeed(
        Conversations(
          open(
            (request) async => http.Response(
              request.url.path.endsWith('events')
                  ? '{"type":"space","book":"b"}\n{"type":"ping"}\n'
                  : '{"running":[],"recent":[]}',
              200,
              headers: {'content-type': 'application/x-ndjson'},
            ),
          ),
          'u',
        ),
      );
      addTearDown(feed.dispose);
      final heard = feed.conversation.take(2).toList();
      feed.start();
      expect(await heard, [
        {'type': 'connected'},
        containsPair('book', 'b'),
      ]);
    },
  );

  test('An answer says it looked in other chats', () {
    Json used(String tool) => {
      'type': 'tool_call',
      'tool': tool,
      'state': 'done',
    };
    expect(
      lookedUp(const ReaderStrings('en'), {
        'parts': [used('list_chats'), used('read_chat'), used('remember')],
      }),
      'Looked in your other chats, kept something for next time',
    );
  });
}
