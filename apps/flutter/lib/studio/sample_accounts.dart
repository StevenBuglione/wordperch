import 'dart:convert';

import 'package:http/http.dart' as http;

const sampleAccounts = [
  {
    'provider': 'codex',
    'label': 'ChatGPT',
    'method': 'device_code',
    'state': 'signed_out',
    'domain': 'chatgpt.example.test',
    'harness': 'Codex',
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
    'harness': 'Claude Code',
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

http.Response sampleSignIn(String method, String path) {
  final provider = path.split('/')[2];
  final body = switch (method) {
    'POST' => {
      'provider': provider,
      'flow': 'sample-sign-in-flow-0001',
      'domain': '$provider.example.test',
      'authorizeUrl': 'https://$provider.example.test/device',
      'userCode': 'WREN-4821',
      'expiresAt':
          DateTime.now()
              .add(const Duration(minutes: 10))
              .millisecondsSinceEpoch ~/
          1000,
    },
    'GET' => {'provider': provider, 'state': 'waiting'},
    _ => <String, Object>{},
  };
  return http.Response.bytes(
    utf8.encode(jsonEncode(body)),
    200,
    headers: {'content-type': 'application/json'},
  );
}
