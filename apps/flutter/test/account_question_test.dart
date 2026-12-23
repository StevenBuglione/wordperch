import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/ai_accounts.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/intelligence/connect_sheet.dart';
import 'package:wordperch_playground/reader/intelligence/sign_in_controller.dart';

class _Server {
  _Server({this.question = 'waiting'});
  final String? question;
  String state = 'signed_out';
  final sent = <Map<String, Object?>>[];

  Map<String, Object?> get row => {
    'provider': 'p0123',
    'label': 'Sample',
    'domain': 'accounts.example.com',
    'state': state,
    'method': 'paste_code',
    'question': question == null
        ? null
        : {
            'version': 'v1',
            'vendor': 'Example',
            'points': ['Example warns that programs make mistakes.'],
            'links': <Object>[],
            'label': 'Help improve Sample',
            'about': 'Lets Example keep what you say.',
            'reach': 'It applies everywhere.',
            'state': question,
          },
  };

  Future<http.Response> reply(http.Request request) async {
    final path = request.url.path.split('/api/v2/').last;
    final body = switch (path) {
      'me/ai' => {
        'signInHere': true,
        'connections': [row],
      },
      'me/ai/p0123/sign-in' => {
        'provider': 'p0123',
        'flow': 'sample-sign-in-flow-0001',
        'domain': 'accounts.example.com',
        'authorizeUrl': 'https://accounts.example.com/sign-in',
        'expiresAt': DateTime.now().millisecondsSinceEpoch ~/ 1000 + 600,
      },
      'me/ai/p0123/answer' => null,
      _ when request.method == 'POST' => {
        'provider': 'p0123',
        'state': state = 'connected',
      },
      _ => <String, Object?>{},
    };
    if (path.endsWith('/answer')) {
      sent.add(jsonDecode(request.body) as Map<String, Object?>);
    }
    return body == null
        ? http.Response('', 204)
        : http.Response(
            jsonEncode(body),
            200,
            headers: {'content-type': 'application/json'},
          );
  }

  Future<SignInController> signedIn() async {
    final api = Api(
      Uri.parse('https://books.example.com'),
      client: MockClient(reply),
    );
    final accounts = AiAccounts(api, 'r1');
    final account = (await accounts.read('p0123'))!;
    final flow = SignInController(accounts, account, 'phone', qrOnly: false);
    while (flow.step == ConnectionStep.starting) {
      await Future<void>.delayed(Duration.zero);
    }
    expect(flow.step, ConnectionStep.paste);
    await flow.submit('synthetic-code');
    return flow;
  }
}

void main() {
  test('a program’s question comes right after signing in', () async {
    final server = _Server();
    final flow = await server.signedIn();
    addTearDown(flow.dispose);
    expect(flow.step, ConnectionStep.question);
    expect(flow.linked, isTrue);
    expect(flow.account.question!.choice, isNull);
    await flow.accounts.answer(
      flow.account,
      flow.account.question!,
      choice: false,
    );
    expect(server.sent, [
      {'version': 'v1', 'choice': false},
    ]);
    flow.finish();
    expect(flow.step, ConnectionStep.connected);
  });

  test('nothing is asked without a question or once it is answered', () async {
    for (final state in [null, 'given', 'passed', 'elsewhere']) {
      final flow = await _Server(question: state).signedIn();
      addTearDown(flow.dispose);
      expect(flow.step, ConnectionStep.connected, reason: '$state');
    }
  });

  test('only something that looks like a code is pasted with one tap', () {
    expect(pastedCode('4/0AbCdEf-synthetic_code'), isTrue);
    for (final other in [
      null,
      '',
      'abc',
      'two words here',
      'https://accounts.example.com/sign-in',
      'x' * 1025,
    ]) {
      expect(pastedCode(other), isFalse, reason: '$other');
    }
  });
}
