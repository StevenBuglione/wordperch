import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/native_session.dart';
import 'package:wordperch_playground/studio/library.dart';
import 'package:wordperch_playground/studio/music/replies.dart';

class Shelf implements CookieVault {
  final values = <String, String>{};
  @override
  Future<String?> read(String origin) async => values[origin];
  @override
  Future<void> write(String origin, String? value) async =>
      value == null ? values.remove(origin) : values[origin] = value;
}

class Member {
  Member(
    this.id,
    this.name, {
    this.asks = false,
    this.library = 'standard',
    this.music,
    this.own,
    this.before,
  });
  final String id, name, library;
  bool asks, resting = false, said = false, refused = false, there = true;
  final SampleMusic? music;
  final Future<http.Response?> Function(http.Request request)? own;
  final void Function(StudioLibrary library)? before;
  late final http.Client books = _client();
  final seen = <String>[];
  Completer<void>? holds;
  int held = 0;

  http.Client _client() {
    late http.Client found;
    final studio = StudioLibrary(library, music: music);
    before?.call(studio);
    studio.open(tv: true, wrap: (inner) => found = inner);
    return found;
  }

  String get token => 'key-$id';
  Json get turn => {
    'id': 'tv-$id',
    'name': 'Living Room TV',
    'reader': name,
    'readerId': 'reader-$id',
    'askFirst': asks,
    'open': !resting,
    'refused': refused,
  };
}

class TvHousehold {
  TvHousehold(this.members);
  final List<Member> members;
  final log = <String>[];
  Member? pairs;
  bool reachable = true;

  static final server = Uri.parse('https://test.example');

  static String cookie(Member one) => jsonEncode([
    {
      'name': 'wordperch-display',
      'value': one.token,
      'path': '/',
      'secure': true,
      'expires': null,
      'domain': server.host,
    },
  ]);

  http.Client get client => MockClient(_answer);

  Member? _of(http.BaseRequest request) => members
      .where(
        (m) => m.there && request.headers['Cookie']?.contains(m.token) == true,
      )
      .firstOrNull;

  http.Response _json(Object value, {String? cookie}) => http.Response(
    jsonEncode(value),
    200,
    headers: {
      'content-type': 'application/json; charset=utf-8',
      'set-cookie': ?cookie,
    },
  );

  String _set(Member one) =>
      'wordperch-display=${one.token}; Path=/; Secure; HttpOnly';

  Future<http.Response> _answer(http.Request request) async {
    if (!reachable) throw http.ClientException('gone');
    final path = request.url.path.substring('/api/v2/'.length);
    final member = _of(request);
    final did = '${request.method} $path';
    if (path == 'display/turn') {
      if (member == null) return http.Response('{}', 401);
      return request.method == 'POST' ? _take(member) : _leave(member);
    }
    if (did == 'DELETE display' && member != null) {
      log.add('${member.name} disconnected');
      member.there = false;
      return http.Response('', 204);
    }
    if (path.startsWith('pairings')) return _pair(did);
    if (path == 'showcase') {
      return _json({'covers': <Object>[], 'name': 'Home Library'});
    }
    if (member == null || member.resting) return http.Response('{}', 401);
    member.seen.add(did);
    if (did == 'GET display') {
      return _json({
        'id': 'tv-${member.id}',
        'name': 'Living Room TV',
        'expiresAt': 4102444800,
      });
    }
    if (member.holds case final holds?) {
      member.held++;
      await holds.future;
    }
    if (await member.own?.call(request) case final own?) return own;
    final reply = await http.Response.fromStream(
      await member.books.send(_copy(request)),
    );
    if (reply.headers['content-type']?.contains('json') != true) return reply;
    final body = utf8
        .decode(reply.bodyBytes)
        .replaceAll('"title":"', '"title":"${member.name}: ')
        .replaceAll(
          RegExp('"readerName":"[^"]*"'),
          '"readerName":"${member.name}"',
        );
    return http.Response.bytes(
      utf8.encode(body),
      reply.statusCode,
      headers: {'content-type': 'application/json; charset=utf-8'},
    );
  }

  http.Request _copy(http.Request from) => http.Request(from.method, from.url)
    ..headers.addAll(from.headers)
    ..bodyBytes = from.bodyBytes;

  http.Response _take(Member one) {
    if (one.said) one.resting = one.said = false;
    log.add('${one.name} ${one.resting ? 'asked' : 'opened'}');
    final reply = _json(one.turn, cookie: _set(one));
    one.refused = false;
    return reply;
  }

  http.Response _leave(Member one) {
    log.add('${one.name} left');
    one.resting = one.asks;
    return http.Response('', 204);
  }

  http.Response _pair(String did) {
    if (did == 'POST pairings') {
      return _json({'id': 'p', 'code': 'ABCD2345', 'proof': 'q'});
    }
    if (!did.endsWith('exchange')) return http.Response('', 204);
    final next = pairs;
    if (next == null) return http.Response('{}', 409);
    pairs = null;
    if (!members.contains(next)) members.add(next);
    return _json({
      'id': 'tv-${next.id}',
      'name': 'Living Room TV',
      'expiresAt': 4102444800,
    }, cookie: _set(next));
  }
}
