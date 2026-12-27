import 'dart:convert';

import 'package:http/http.dart' as http;

const sampleAccounts = [
  {
    'provider': 'codex',
    'label': 'ChatGPT',
    'method': 'device_code',
    'state': 'signed_out',
    'domain': 'chatgpt.example.test',
    'cost': 'Your own ChatGPT plan, within its limits.',
    'dataHandling':
        'The passage you choose and your question. OpenAI handles them under your account’s settings.',
  },
  {
    'provider': 'claude',
    'label': 'Claude',
    'method': 'paste_code',
    'state': 'connected',
    'domain': 'claude.example.test',
    'cost': 'Your own Claude plan, within its limits.',
    'dataHandling':
        'The passage you choose and your question. Anthropic handles them under your account’s settings.',
  },
  {
    'provider': 'openrouter',
    'label': 'OpenRouter',
    'method': 'api_key',
    'state': 'signed_out',
    'domain': 'openrouter.example.test',
    'cost': 'Your own OpenRouter key, within the limits you set.',
    'dataHandling':
        'The passage you choose and your question go to OpenRouter and the model you pick.',
  },
];

class SampleAgreement {
  SampleAgreement({this.signedIn = false}) : given = signedIn;
  bool given;
  bool signedIn;
  bool? choice;

  List<Map<String, Object?>> get accounts => [
    ...sampleAccounts,
    {
      'provider': 'sample-antigravity',
      'label': 'Antigravity',
      'method': 'paste_code',
      'state': signedIn ? 'connected' : 'signed_out',
      'domain': 'google.example.test',
      'harness': 'wordperch-antigravity',
      'cost': 'Uses your own Google account and its limits.',
      'dataHandling':
          'Your conversation and the passages it needs go to Google.',
      'tasks': ['explain', 'ask'],
      'disclosure': {
        'version': 'sample',
        'adultsOnly': true,
        'points': [
          'Google stores your prompts and the answers. People at Google may review them, and Google states no retention period. To delete them, contact Google.',
          'Signing out in WordPerch removes only the sign-in on your server. To revoke access fully, remove Antigravity in your Google Account under Connections.',
          'Requests use your Antigravity (Gemini) quota, which you share with your own Antigravity use. One short explanation used about 1% of a weekly allowance in testing.',
          'WordPerch sends your conversation, the passages it needs and what WordPerch’s own tools look up in your books. It never sends a whole book.',
        ],
        'manage': 'https://google.example.test/connections',
        'agreed': given,
      },
      'question': {
        'version': 'sample',
        'vendor': 'Google',
        'points': [
          'Google warns that AI coding agents carry security risks, such as running code on their own or leaking data. WordPerch runs this one in a sandbox and allows only WordPerch’s own tools.',
        ],
        'links': [
          {
            'label': 'Terms of Service',
            'address': 'https://google.example.test/terms',
          },
          {
            'label': 'Privacy Policy',
            'address': 'https://google.example.test/privacy',
          },
        ],
        'label': 'Help improve Antigravity',
        'about': 'Lets Google collect and use what you say and the answers.',
        'reach':
            'Google saves this choice with your account, so it applies everywhere you use Antigravity.',
        'state': choice == null ? 'waiting' : 'given',
        'choice': ?choice,
      },
    },
  ];

  http.Response? signIn(String method, String path) {
    if (!path.startsWith('me/ai/sample-antigravity')) return null;
    if (method == 'DELETE' && path.split('/').length == 3) {
      signedIn = false;
      given = false;
      choice = null;
      return _reply({
        'provider': 'sample-antigravity',
        'removed': true,
        'access': 'open',
      });
    }
    if (method == 'POST' && path.split('/').length == 5) {
      signedIn = true;
      return _reply({'provider': 'sample-antigravity', 'state': 'connected'});
    }
    return null;
  }

  http.Response answer({required bool choice}) {
    this.choice = choice;
    return http.Response('', 204);
  }

  http.Response agree() {
    given = true;
    return http.Response('', 204);
  }
}

http.Response sampleSignIn(String method, String path) {
  final provider = path.split('/')[2];
  final body = switch (method) {
    'POST' => {
      'provider': provider,
      'flow': 'sample-sign-in-flow-0001',
      'domain': '$provider.example.test',
      'authorizeUrl': 'https://$provider.example.test/device',
      if (provider != 'sample-antigravity') 'userCode': 'WREN-4821',
      'expiresAt':
          DateTime.now()
              .add(const Duration(minutes: 10))
              .millisecondsSinceEpoch ~/
          1000,
    },
    'GET' => {'provider': provider, 'state': 'waiting'},
    _ => <String, Object>{},
  };
  return _reply(body);
}

http.Response _reply(Map<String, Object?> body) => http.Response.bytes(
  utf8.encode(jsonEncode(body)),
  200,
  headers: {'content-type': 'application/json'},
);
