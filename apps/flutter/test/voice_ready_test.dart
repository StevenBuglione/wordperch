import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/voice_agents.dart';

void main() {
  Future<(VoiceDesk, List<String>)> desk(
    http.Response Function(String path) answer,
  ) async {
    final asked = <String>[];
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        final path = request.url.path.replaceFirst('/api/v2/', '');
        if (request.method == 'POST') asked.add(path);
        return answer(path);
      }),
    );
    addTearDown(api.close);
    final made = VoiceDesk(api, 'u', const VoiceAgents(agents: []));
    return (made, asked);
  }

  test('the server is told that a talk may start', () async {
    final (voices, asked) = await desk((_) => http.Response('', 204));
    await voices.standBy();
    expect(asked, ['me/voice/ready']);
  });

  test('a server that fails to get ready stops nothing', () async {
    final (refusing, _) = await desk((_) => http.Response('{}', 404));
    await expectLater(refusing.standBy(), completes);
    final (offline, _) = await desk(
      (_) => throw http.ClientException('offline'),
    );
    await expectLater(offline.standBy(), completes);
  });

  test('the account named is the one the chat uses', () async {
    final asked = <String>[];
    final api = Api(
      Uri.parse('https://reader.invalid'),
      client: MockClient((request) async {
        final chat = request.url.queryParameters['thread'];
        asked.add('${request.method} $chat');
        final agent = {
          ...voiceNamed('Home voice', id: 'home').toJson(),
          'answeredBy': chat == null ? 'Claude' : 'ChatGPT',
        };
        return http.Response(
          jsonEncode({
            'agents': [agent],
          }),
          200,
        );
      }),
    );
    addTearDown(api.close);
    final voices = VoiceDesk(api, 'u', const VoiceAgents(agents: []));
    await voices.refresh();
    expect(voices.offer.current!.answeredBy, 'Claude');
    await voices.continues('chat-1');
    expect(voices.offer.current!.answeredBy, 'ChatGPT');
    await voices.continues('chat-1');
    await voices.change(voices.offer.current!, allowed: true);
    expect(voices.offer.current!.answeredBy, 'ChatGPT');
    expect(asked, ['GET null', 'GET chat-1', 'PUT chat-1']);
  });

  test('a server too old to list its voices is never asked', () async {
    final (voices, asked) = await desk(
      (path) => path == 'me/voice'
          ? http.Response('{"available": false, "account": ""}', 200)
          : http.Response('{}', 404),
    );
    await voices.refresh();
    await voices.standBy();
    expect(asked, isEmpty);
  });
}
