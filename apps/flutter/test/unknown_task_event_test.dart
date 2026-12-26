import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/data/task_feed.dart';

void main() {
  test('an event this app has no word for is skipped', () async {
    var asked = 0;
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        if (!request.url.path.endsWith('/events')) {
          return http.Response('{"running":[],"recent":[]}', 200);
        }
        asked++;
        return http.Response(
          [
            {'type': 'space', 'book': 'before'},
            {'type': 'from a newer server', 'count': 3},
            {'type': 'space', 'book': 'after'},
          ].map((event) => '${jsonEncode(event)}\n').join(),
          200,
          headers: {'content-type': 'application/x-ndjson'},
        );
      }),
    );
    addTearDown(api.close);
    final feed = TaskFeed(Conversations(api, 'u'));
    addTearDown(feed.dispose);
    final heard = feed.conversation.take(3).toList();
    feed.start();
    expect((await heard).map((event) => event['book']), [
      null,
      'before',
      'after',
    ]);
    expect(asked, 1);
  });
}
