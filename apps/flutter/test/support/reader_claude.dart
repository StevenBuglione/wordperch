import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart' show Json;

import 'reader_key.dart' show said;

const claudeCode = 'synthetic-claude-code-good';
const claudePage = 'https://claude.ai/oauth/authorize?synthetic=1';
const _flow = 'synthetic-claude-flow-01';

class ReaderClaude {
  ReaderClaude({this.connected = false, this.tellsProgress = true});
  bool connected;
  final bool tellsProgress;
  String handed = 'waiting';
  String? refusal;
  final asked = <String>[];
  final codes = <String>[];
  final pages = <String>[];

  void watchPages(WidgetTester tester) {
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      const MethodChannel('plugins.flutter.io/url_launcher'),
      (call) async {
        if (call.method == 'launch') {
          pages.add((call.arguments as Map)['url'] as String);
        }
        return true;
      },
    );
  }

  Json get _account => {
    'provider': 'claude',
    'label': 'Claude',
    'method': 'paste_code',
    'state': connected ? 'connected' : 'signed_out',
    'domain': 'claude.ai',
    'cost': 'Counts against your own Claude plan.',
    'dataHandling': 'Your question goes to Anthropic.',
    'tasks': ['explain', 'ask'],
  };

  int get _soon => DateTime.now().millisecondsSinceEpoch ~/ 1000 + 600;

  Json get _started => {
    'provider': 'claude',
    'flow': _flow,
    'domain': 'claude.ai',
    'authorizeUrl': claudePage,
    'expiresAt': _soon,
  };

  http.Response? _reply(http.BaseRequest request) {
    final path = request.url.path.split('/api/v2/').last;
    if (request.method != 'GET' && !path.endsWith('/progress')) {
      asked.add('${request.method} $path');
    }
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
        return said({
          'revision': 1,
          'bookPrivate': false,
          'settings': {'defaultModel': 'auto', 'openRouterFreeOnly': false},
          'models': <Json>[],
        });
      case 'POST me/ai/claude/sign-in':
        return said(_started);
      case 'POST me/ai/claude/handoff/redeem':
        expect(sent, {'reference': reference});
        if (refusal case final code?) return said({'code': code}, 403);
        return said(_started);
      case 'GET me/ai/claude/sign-in/$_flow':
        return said({'provider': 'claude', 'state': 'waiting'});
      case 'POST me/ai/claude/sign-in/$_flow':
        codes.add(sent['code'] as String);
        if (codes.last != claudeCode) {
          return said({'code': 'claude_sign_in_failed'}, 422);
        }
        connected = true;
        return said({'provider': 'claude', 'state': 'connected'});
      case 'DELETE me/ai/claude/sign-in/$_flow':
        return http.Response('', 204);
      case 'POST me/ai/claude/handoff':
        return said({'reference': reference, 'expiresAt': _soon});
      case 'POST me/ai/claude/handoff/progress':
        expect(sent, {'reference': reference});
        if (!tellsProgress) return said({'code': 'not_found'}, 404);
        return said({'provider': 'claude', 'state': handed});
      case 'DELETE me/ai/claude':
        connected = false;
        return said({'provider': 'claude', 'removed': true, 'access': 'open'});
    }
    return null;
  }

  static final reference = 'h' * 43;

  Map<String, Object> get replies => {
    for (final path in [
      'me/ai',
      'me/intelligence',
      'me/ai/claude',
      'me/ai/claude/sign-in',
      'me/ai/claude/sign-in/$_flow',
      'me/ai/claude/handoff',
      'me/ai/claude/handoff/redeem',
      'me/ai/claude/handoff/progress',
    ])
      path: _reply,
  };
}
