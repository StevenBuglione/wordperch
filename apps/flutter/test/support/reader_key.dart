import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart' show Json;

const goodKey = 'synthetic-openrouter-key-good';

http.Response said(Json body, [int status = 200]) => http.Response.bytes(
  utf8.encode(jsonEncode(body)),
  status,
  headers: {'content-type': 'application/json'},
);

class ReaderKey {
  ReaderKey({this.connected = false});
  bool connected;
  bool removes = true;
  final asked = <String>[];
  Json? consent;

  static const tasks = ['explain', 'ask', 'recap', 'quiz', 'xray', 'word'];

  Json get _account => {
    'provider': 'openrouter',
    'label': 'OpenRouter',
    'method': 'api_key',
    'state': connected ? 'connected' : 'signed_out',
    'domain': 'openrouter.ai',
    'cost': 'Your own OpenRouter key, within the limits you set.',
    'dataHandling': 'The passage you choose goes to OpenRouter.',
    'tasks': tasks,
  };

  Json get intelligence => {
    'revision': 1,
    'bookPrivate': false,
    'settings': {'defaultModel': 'auto', 'openRouterFreeOnly': false},
    'models': [
      if (connected)
        {
          'id': 'account:openrouter',
          'label': 'OpenRouter',
          'service': 'OpenRouter',
          'destination': 'openrouter',
          'billing': 'personal-credits',
          'status': 'ready',
          'tasks': tasks,
        },
    ],
  };

  http.Response? _reply(http.BaseRequest request) {
    final path = request.url.path.split('/api/v2/').last;
    if (request.method != 'GET') asked.add('${request.method} $path');
    final sent = request is http.Request && request.body.isNotEmpty
        ? jsonDecode(request.body) as Json
        : const <String, dynamic>{};
    switch ('${request.method} $path') {
      case 'GET me/ai':
        return said({
          'signInHere': true,
          'connections': [_account],
        });
      case 'GET me/intelligence':
        return said(intelligence);
      case 'POST me/ai/openrouter/sign-in':
        return said({
          'provider': 'openrouter',
          'flow': 'synthetic-key-flow-0001',
          'domain': 'openrouter.ai',
          'authorizeUrl': 'https://openrouter.ai/settings/keys',
          'expiresAt': DateTime.now().millisecondsSinceEpoch ~/ 1000 + 600,
        });
      case 'POST me/ai/openrouter/sign-in/synthetic-key-flow-0001':
        if (sent['code'] != goodKey) {
          return said({'code': 'openrouter_sign_in_failed'}, 422);
        }
        connected = true;
        return said({'provider': 'openrouter', 'state': 'connected'});
      case 'POST me/ai/openrouter/handoff':
        return said({
          'reference': 'h' * 43,
          'expiresAt': DateTime.now().millisecondsSinceEpoch ~/ 1000 + 600,
        });
      case 'POST me/ai/openrouter/handoff/progress':
        return said({
          'provider': 'openrouter',
          'state': connected ? 'connected' : 'waiting',
        });
      case 'GET me/ai/openrouter/consent':
        return said({
          'provider': 'openrouter',
          'label': 'OpenRouter',
          'recipients': ['OpenRouter'],
          'dataHandling': 'OpenRouter passes it on.',
          'cost': 'Paid from your OpenRouter credit.',
          'keysPage': 'https://openrouter.ai/settings/keys',
          'metered': true,
          'currency': 'USD',
          'defaults': {'perTask': 20000, 'daily': 200000},
          'consent': ?consent,
        });
      case 'PUT me/ai/openrouter/consent':
        consent = {
          'provider': 'openrouter',
          'revision': 1,
          'acceptedAt': 1798000000,
          'perTask': sent['perTask'],
          'daily': sent['daily'],
        };
        return said(consent!);
      case 'DELETE me/ai/openrouter':
        connected = !removes;
        return said({'provider': 'openrouter', 'removed': removes});
    }
    return null;
  }

  Map<String, Object> get replies => {
    for (final path in [
      'me/ai',
      'me/intelligence',
      'me/ai/openrouter',
      'me/ai/openrouter/sign-in',
      'me/ai/openrouter/sign-in/synthetic-key-flow-0001',
      'me/ai/openrouter/handoff',
      'me/ai/openrouter/handoff/progress',
      'me/ai/openrouter/consent',
    ])
      path: _reply,
  };
}
