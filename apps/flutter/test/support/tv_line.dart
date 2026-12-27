import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';

class TvLine {
  TvLine({this.takes = const ['showing', 'handoff', 'card'], this.ai});
  final List<String>? takes;
  bool? ai, byUse;

  static const thread = '0a1b2c3d-0000-4000-8000-0000000000aa';

  final states = <Json>[];
  final _waiting = <Json>[];
  Completer<void>? _rings;
  bool _met = false;
  (bool?, bool?)? _said;
  int _count = 0;

  Json get state => states.last;

  void say(String action) {
    _waiting.add({'id': 'c-${++_count}', 'action': action});
    _ring();
  }

  void lend({required bool on, bool? byUse}) {
    ai = on;
    this.byUse = byUse;
    _ring();
  }

  void _ring() {
    _rings?.complete();
    _rings = null;
  }

  static http.Response _json(Object body, [int status = 200]) => http.Response(
    jsonEncode(body),
    status,
    headers: {'content-type': 'application/json'},
  );

  Future<http.Response> _commands(http.BaseRequest _) async {
    if (_waiting.isEmpty && _met && _said == (ai, byUse)) {
      await (_rings ??= Completer()).future.timeout(
        const Duration(seconds: 15),
        onTimeout: () {},
      );
    }
    _met = true;
    _said = (ai, byUse);
    final said = [..._waiting];
    _waiting.clear();
    return _json({
      'commands': said,
      'server': 'one',
      'takes': ?takes,
      'ai': ?ai,
      'aiByUse': ?byUse,
    });
  }

  http.Response _state(http.BaseRequest request) {
    states.add(jsonDecode((request as http.Request).body) as Json);
    return http.Response('', 204);
  }

  Map<String, Object> replies(Map<String, Object> talk) => {
    'GET display/commands': _commands,
    'PUT display/state': _state,
    'DELETE display/state': () => http.Response('', 204),
    'GET display/me/ai/threads/$thread': talk,
  };
}
